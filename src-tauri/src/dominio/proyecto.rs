use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Clasificacion del proyecto dentro de la cartera personal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoProyecto {
    RepositorioGit,
    EspacioSinCodigo,
}

/// Fase operativa del proyecto dentro de Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaseProyecto {
    Priorizado,
    Activo,
    Piloto,
    Reloj,
    Cola,
}

/// Errores de invariantes del dominio de proyectos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorProyecto {
    #[error("el nombre del proyecto no puede estar vacio")]
    NombreVacio,
    #[error("la ruta del proyecto no puede estar vacia")]
    RutaVacia,
    #[error("se ha superado el limite de proyectos priorizados ({maximo})")]
    LimitePriorizadosSuperado { maximo: usize },
}

/// Entidad principal que representa un proyecto gestionado por Kleiber.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proyecto {
    id: String,
    nombre: String,
    ruta_relativa: String,
    tipo: TipoProyecto,
    fase: FaseProyecto,
}

impl Proyecto {
    pub fn nuevo(
        id: impl Into<String>,
        nombre: impl Into<String>,
        ruta_relativa: impl Into<String>,
        tipo: TipoProyecto,
        fase: FaseProyecto,
    ) -> Result<Self, ErrorProyecto> {
        let nombre_limpio = nombre.into().trim().to_string();
        if nombre_limpio.is_empty() {
            return Err(ErrorProyecto::NombreVacio);
        }

        let ruta_limpia = ruta_relativa.into().trim().to_string();
        if ruta_limpia.is_empty() {
            return Err(ErrorProyecto::RutaVacia);
        }

        Ok(Self {
            id: id.into().trim().to_string(),
            nombre: nombre_limpio,
            ruta_relativa: ruta_limpia,
            tipo,
            fase,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn ruta_relativa(&self) -> &str {
        &self.ruta_relativa
    }

    pub fn tipo(&self) -> TipoProyecto {
        self.tipo
    }

    pub fn fase(&self) -> FaseProyecto {
        self.fase
    }

    pub fn es_priorizado(&self) -> bool {
        self.fase == FaseProyecto::Priorizado
    }

    pub fn cambiar_fase(&mut self, nueva_fase: FaseProyecto) {
        self.fase = nueva_fase;
    }
}

/// Servicio de dominio que garantiza el limite de foco simultaneo.
#[derive(Debug, Clone, Copy)]
pub struct PoliticaPrioridad {
    maximo_priorizados: usize,
}

impl PoliticaPrioridad {
    pub fn nueva(maximo_priorizados: usize) -> Self {
        Self { maximo_priorizados }
    }

    pub fn validar_cartera(&self, proyectos: &[Proyecto]) -> Result<(), ErrorProyecto> {
        let priorizados = proyectos.iter().filter(|p| p.es_priorizado()).count();
        if priorizados > self.maximo_priorizados {
            return Err(ErrorProyecto::LimitePriorizadosSuperado {
                maximo: self.maximo_priorizados,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rechaza_proyecto_con_nombre_vacio() {
        let resultado = Proyecto::nuevo(
            "p1",
            "   ",
            "~/Proyectos/demo",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Cola,
        );
        assert_eq!(resultado, Err(ErrorProyecto::NombreVacio));
    }

    #[test]
    fn rechaza_proyecto_con_ruta_vacia() {
        let resultado = Proyecto::nuevo(
            "p1",
            "Demo",
            "  ",
            TipoProyecto::EspacioSinCodigo,
            FaseProyecto::Activo,
        );
        assert_eq!(resultado, Err(ErrorProyecto::RutaVacia));
    }

    #[test]
    fn crea_proyecto_normalizando_campos_y_permite_cambiar_fase() {
        let mut proyecto = Proyecto::nuevo(
            " p1 ",
            "  Proyecto Demo  ",
            " ~/Proyectos/demo ",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Cola,
        )
        .expect("debe crear el proyecto valido");

        assert_eq!(proyecto.id(), "p1");
        assert_eq!(proyecto.nombre(), "Proyecto Demo");
        assert_eq!(proyecto.ruta_relativa(), "~/Proyectos/demo");
        assert_eq!(proyecto.tipo(), TipoProyecto::RepositorioGit);
        assert_eq!(proyecto.fase(), FaseProyecto::Cola);
        assert!(!proyecto.es_priorizado());

        proyecto.cambiar_fase(FaseProyecto::Priorizado);
        assert!(proyecto.es_priorizado());
    }

    #[test]
    fn politica_prioridad_acepta_hasta_el_maximo_y_rechaza_exceso() {
        let politica = PoliticaPrioridad::nueva(2);
        let p1 = Proyecto::nuevo(
            "p1",
            "Alfa",
            "~/Proyectos/alfa",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Priorizado,
        )
        .unwrap();
        let p2 = Proyecto::nuevo(
            "p2",
            "Beta",
            "~/Documentos/beta",
            TipoProyecto::EspacioSinCodigo,
            FaseProyecto::Priorizado,
        )
        .unwrap();
        let p3 = Proyecto::nuevo(
            "p3",
            "Gamma",
            "~/Proyectos/gamma",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Cola,
        )
        .unwrap();

        assert!(politica
            .validar_cartera(&[p1.clone(), p2.clone(), p3])
            .is_ok());

        let p4 = Proyecto::nuevo(
            "p4",
            "Delta",
            "~/Proyectos/delta",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Priorizado,
        )
        .unwrap();
        assert_eq!(
            politica.validar_cartera(&[p1, p2, p4]),
            Err(ErrorProyecto::LimitePriorizadosSuperado { maximo: 2 })
        );
    }
}
