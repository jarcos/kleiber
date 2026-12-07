use serde::{Deserialize, Serialize};

use crate::aplicacion::puertos::RepositorioProyectos;
use crate::dominio::proyecto::{FaseProyecto, PoliticaPrioridad, Proyecto, TipoProyecto};

/// Limite predeterminado de proyectos priorizados simultaneos.
pub const MAX_PRIORIZADOS_POR_DEFECTO: usize = 3;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ComandoRegistrarProyecto {
    pub id: String,
    pub nombre: String,
    pub ruta_relativa: String,
    pub tipo: TipoProyecto,
    pub fase: FaseProyecto,
}

/// Lista todos los proyectos colocando los priorizados primero y luego por nombre.
pub fn listar_proyectos(repo: &dyn RepositorioProyectos) -> Result<Vec<Proyecto>, String> {
    let mut proyectos = repo.listar()?;
    proyectos.sort_by(|a, b| {
        b.es_priorizado()
            .cmp(&a.es_priorizado())
            .then_with(|| a.nombre().to_lowercase().cmp(&b.nombre().to_lowercase()))
    });
    Ok(proyectos)
}

/// Registra un nuevo proyecto validando invariantes y limite de priorizados.
pub fn registrar_proyecto(
    repo: &dyn RepositorioProyectos,
    comando: ComandoRegistrarProyecto,
    max_priorizados: usize,
) -> Result<Proyecto, String> {
    let proyecto = Proyecto::nuevo(
        comando.id,
        comando.nombre,
        comando.ruta_relativa,
        comando.tipo,
        comando.fase,
    )
    .map_err(|e| e.to_string())?;

    let mut cartera = repo.listar()?;
    cartera.retain(|p| p.id() != proyecto.id());
    cartera.push(proyecto.clone());

    PoliticaPrioridad::nueva(max_priorizados)
        .validar_cartera(&cartera)
        .map_err(|e| e.to_string())?;

    repo.guardar(&proyecto)?;
    Ok(proyecto)
}

/// Cambia la fase de un proyecto existente validando el tope de foco.
pub fn cambiar_fase_proyecto(
    repo: &dyn RepositorioProyectos,
    proyecto_id: &str,
    nueva_fase: FaseProyecto,
    max_priorizados: usize,
) -> Result<Proyecto, String> {
    let mut proyecto = repo
        .buscar_por_id(proyecto_id)?
        .ok_or_else(|| format!("no existe el proyecto '{proyecto_id}'"))?;

    proyecto.cambiar_fase(nueva_fase);

    let mut cartera = repo.listar()?;
    for item in &mut cartera {
        if item.id() == proyecto_id {
            *item = proyecto.clone();
        }
    }

    PoliticaPrioridad::nueva(max_priorizados)
        .validar_cartera(&cartera)
        .map_err(|e| e.to_string())?;

    repo.guardar(&proyecto)?;
    Ok(proyecto)
}

#[cfg(test)]
mod pruebas {
    use std::sync::Mutex;

    use super::*;

    struct RepoProyectosMemoria {
        items: Mutex<Vec<Proyecto>>,
    }

    impl RepoProyectosMemoria {
        fn vacio() -> Self {
            Self {
                items: Mutex::new(Vec::new()),
            }
        }
    }

    impl RepositorioProyectos for RepoProyectosMemoria {
        fn listar(&self) -> Result<Vec<Proyecto>, String> {
            Ok(self.items.lock().unwrap().clone())
        }

        fn buscar_por_id(&self, id: &str) -> Result<Option<Proyecto>, String> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id() == id)
                .cloned())
        }

        fn guardar(&self, proyecto: &Proyecto) -> Result<(), String> {
            let mut guard = self.items.lock().unwrap();
            guard.retain(|p| p.id() != proyecto.id());
            guard.push(proyecto.clone());
            Ok(())
        }
    }

    #[test]
    fn registra_proyectos_ordena_priorizados_primero_y_respeta_limite() {
        let repo = RepoProyectosMemoria::vacio();

        registrar_proyecto(
            &repo,
            ComandoRegistrarProyecto {
                id: "p1".into(),
                nombre: "Zeta".into(),
                ruta_relativa: "~/Proyectos/zeta".into(),
                tipo: TipoProyecto::RepositorioGit,
                fase: FaseProyecto::Cola,
            },
            2,
        )
        .unwrap();

        registrar_proyecto(
            &repo,
            ComandoRegistrarProyecto {
                id: "p2".into(),
                nombre: "Alfa".into(),
                ruta_relativa: "~/Documentos/estudios".into(),
                tipo: TipoProyecto::EspacioSinCodigo,
                fase: FaseProyecto::Priorizado,
            },
            2,
        )
        .unwrap();

        let lista = listar_proyectos(&repo).unwrap();
        assert_eq!(lista[0].id(), "p2");
        assert_eq!(lista[1].id(), "p1");

        cambiar_fase_proyecto(&repo, "p1", FaseProyecto::Priorizado, 2).unwrap();

        let exceso = registrar_proyecto(
            &repo,
            ComandoRegistrarProyecto {
                id: "p3".into(),
                nombre: "Beta".into(),
                ruta_relativa: "~/Proyectos/beta".into(),
                tipo: TipoProyecto::RepositorioGit,
                fase: FaseProyecto::Priorizado,
            },
            2,
        );
        assert!(exceso.is_err());

        let inexistente = cambiar_fase_proyecto(&repo, "no-existe", FaseProyecto::Cola, 2);
        assert!(inexistente.is_err());
    }
}
