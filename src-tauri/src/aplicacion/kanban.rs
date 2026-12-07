use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::aplicacion::puertos::{
    AlmacenMemoria, ImportadorTareas, RepositorioProyectos, RepositorioTareas,
};
use crate::dominio::memoria::{renderizar_kanban_markdown, DocumentoMemoria};
use crate::dominio::tarea::{DatosNuevaTarea, EstadoKanban, PrioridadTarea, Tarea};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FiltroKanban {
    pub proyecto_id: Option<String>,
    pub estado: Option<EstadoKanban>,
    pub prioridad: Option<PrioridadTarea>,
    pub solo_priorizados: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenImportacion {
    pub importadas: usize,
    pub omitidas_duplicadas: usize,
}

pub fn listar_tareas(
    repo_proyectos: &dyn RepositorioProyectos,
    repo_tareas: &dyn RepositorioTareas,
    filtro: &FiltroKanban,
) -> Result<Vec<Tarea>, String> {
    let ids_priorizados: HashSet<String> = if filtro.solo_priorizados {
        repo_proyectos
            .listar()?
            .into_iter()
            .filter(|p| p.es_priorizado())
            .map(|p| p.id().to_string())
            .collect()
    } else {
        HashSet::new()
    };

    let mut tareas = match &filtro.proyecto_id {
        Some(proy_id) => repo_tareas.listar_por_proyecto(proy_id)?,
        None => repo_tareas.listar_todas()?,
    };

    tareas.retain(|t| {
        if filtro.solo_priorizados && !ids_priorizados.contains(t.proyecto_id()) {
            return false;
        }
        if let Some(estado) = filtro.estado {
            if t.estado() != estado {
                return false;
            }
        }
        if let Some(prioridad) = filtro.prioridad {
            if t.prioridad() != prioridad {
                return false;
            }
        }
        true
    });

    tareas.sort_by_key(|t| t.prioridad());
    Ok(tareas)
}

pub fn crear_tarea(
    repo_proyectos: &dyn RepositorioProyectos,
    repo_tareas: &dyn RepositorioTareas,
    datos: DatosNuevaTarea,
) -> Result<Tarea, String> {
    if repo_proyectos.buscar_por_id(&datos.proyecto_id)?.is_none() {
        return Err(format!("no existe el proyecto '{}'", datos.proyecto_id));
    }
    let tarea = Tarea::nueva(datos).map_err(|e| e.to_string())?;
    repo_tareas.guardar(&tarea)?;
    Ok(tarea)
}

pub fn mover_tarea(
    repo_tareas: &dyn RepositorioTareas,
    tarea_id: &str,
    nuevo_estado: EstadoKanban,
) -> Result<Tarea, String> {
    let mut tarea = repo_tareas
        .buscar_por_id(tarea_id)?
        .ok_or_else(|| format!("no existe la tarea '{tarea_id}'"))?;

    let del_proyecto = repo_tareas.listar_por_proyecto(tarea.proyecto_id())?;
    let hechas: HashSet<String> = del_proyecto
        .iter()
        .filter(|t| t.esta_hecha())
        .flat_map(|t| {
            let mut claves = vec![t.id().to_string()];
            if let Some(cod) = t.codigo_externo() {
                claves.push(cod.to_string());
            }
            claves
        })
        .collect();

    tarea
        .mover_a(nuevo_estado, &hechas)
        .map_err(|e| e.to_string())?;
    repo_tareas.guardar(&tarea)?;
    Ok(tarea)
}

pub fn bloquear_tarea(
    repo_tareas: &dyn RepositorioTareas,
    tarea_id: &str,
    motivo: &str,
) -> Result<Tarea, String> {
    let mut tarea = repo_tareas
        .buscar_por_id(tarea_id)?
        .ok_or_else(|| format!("no existe la tarea '{tarea_id}'"))?;
    tarea.bloquear(motivo).map_err(|e| e.to_string())?;
    repo_tareas.guardar(&tarea)?;
    Ok(tarea)
}

pub fn desbloquear_tarea(
    repo_tareas: &dyn RepositorioTareas,
    tarea_id: &str,
) -> Result<Tarea, String> {
    let mut tarea = repo_tareas
        .buscar_por_id(tarea_id)?
        .ok_or_else(|| format!("no existe la tarea '{tarea_id}'"))?;
    tarea.desbloquear();
    repo_tareas.guardar(&tarea)?;
    Ok(tarea)
}

/// Importacion one-shot idempotente: no duplica tareas ya importadas por id o codigo externo.
pub fn importar_tareas_desde_fuente(
    repo_proyectos: &dyn RepositorioProyectos,
    repo_tareas: &dyn RepositorioTareas,
    importador: &dyn ImportadorTareas,
    proyecto_id: &str,
    ruta_fichero: &str,
) -> Result<ResumenImportacion, String> {
    if repo_proyectos.buscar_por_id(proyecto_id)?.is_none() {
        return Err(format!("no existe el proyecto '{proyecto_id}'"));
    }

    let existentes = repo_tareas.listar_por_proyecto(proyecto_id)?;
    let mut claves_existentes: HashSet<String> = existentes
        .iter()
        .flat_map(|t| {
            let mut c = vec![t.id().to_string(), t.titulo().to_lowercase()];
            if let Some(cod) = t.codigo_externo() {
                c.push(cod.to_string());
            }
            c
        })
        .collect();

    let candidatas = importador.leer_desde_ruta(proyecto_id, ruta_fichero)?;
    let mut importadas = 0;
    let mut omitidas_duplicadas = 0;

    for datos in candidatas {
        let clave_externa = datos.codigo_externo.clone();
        let clave_titulo = datos.titulo.trim().to_lowercase();
        let es_duplicada = claves_existentes.contains(&datos.id)
            || clave_externa
                .as_ref()
                .is_some_and(|cod| claves_existentes.contains(cod))
            || claves_existentes.contains(&clave_titulo);

        if es_duplicada {
            omitidas_duplicadas += 1;
            continue;
        }

        let tarea = Tarea::nueva(datos).map_err(|e| e.to_string())?;
        repo_tareas.guardar(&tarea)?;
        claves_existentes.insert(tarea.id().to_string());
        claves_existentes.insert(clave_titulo);
        if let Some(cod) = tarea.codigo_externo() {
            claves_existentes.insert(cod.to_string());
        }
        importadas += 1;
    }

    Ok(ResumenImportacion {
        importadas,
        omitidas_duplicadas,
    })
}

pub fn leer_memoria_proyecto(
    repo_proyectos: &dyn RepositorioProyectos,
    almacen: &dyn AlmacenMemoria,
    proyecto_id: &str,
) -> Result<DocumentoMemoria, String> {
    let proyecto = repo_proyectos
        .buscar_por_id(proyecto_id)?
        .ok_or_else(|| format!("no existe el proyecto '{proyecto_id}'"))?;

    match almacen.leer_memoria(proyecto.ruta_relativa())? {
        Some(contenido) => Ok(DocumentoMemoria::desde_contenido(proyecto.id(), contenido)),
        None => Ok(DocumentoMemoria::plantilla_inicial(&proyecto)),
    }
}

pub fn guardar_memoria_proyecto(
    repo_proyectos: &dyn RepositorioProyectos,
    almacen: &dyn AlmacenMemoria,
    proyecto_id: &str,
    contenido: &str,
) -> Result<DocumentoMemoria, String> {
    let proyecto = repo_proyectos
        .buscar_por_id(proyecto_id)?
        .ok_or_else(|| format!("no existe el proyecto '{proyecto_id}'"))?;

    almacen.guardar_memoria(proyecto.ruta_relativa(), contenido)?;
    Ok(DocumentoMemoria::desde_contenido(proyecto.id(), contenido))
}

pub fn exportar_kanban_proyecto(
    repo_proyectos: &dyn RepositorioProyectos,
    repo_tareas: &dyn RepositorioTareas,
    almacen: &dyn AlmacenMemoria,
    proyecto_id: &str,
) -> Result<String, String> {
    let proyecto = repo_proyectos
        .buscar_por_id(proyecto_id)?
        .ok_or_else(|| format!("no existe el proyecto '{proyecto_id}'"))?;
    let tareas = repo_tareas.listar_por_proyecto(proyecto_id)?;
    let markdown = renderizar_kanban_markdown(&proyecto, &tareas);
    almacen.guardar_kanban_md(proyecto.ruta_relativa(), &markdown)
}

#[cfg(test)]
mod pruebas {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::dominio::enrutamiento::NivelComplejidad;
    use crate::dominio::proyecto::{FaseProyecto, Proyecto, TipoProyecto};

    struct RepoProyectosFalso(Mutex<Vec<Proyecto>>);
    impl RepositorioProyectos for RepoProyectosFalso {
        fn listar(&self) -> Result<Vec<Proyecto>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn buscar_por_id(&self, id: &str) -> Result<Option<Proyecto>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id() == id)
                .cloned())
        }
        fn guardar(&self, proyecto: &Proyecto) -> Result<(), String> {
            self.0.lock().unwrap().push(proyecto.clone());
            Ok(())
        }
    }

    struct RepoTareasFalso(Mutex<Vec<Tarea>>);
    impl RepositorioTareas for RepoTareasFalso {
        fn listar_todas(&self) -> Result<Vec<Tarea>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn listar_por_proyecto(&self, proyecto_id: &str) -> Result<Vec<Tarea>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.proyecto_id() == proyecto_id)
                .cloned()
                .collect())
        }
        fn buscar_por_id(&self, id: &str) -> Result<Option<Tarea>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.id() == id)
                .cloned())
        }
        fn guardar(&self, tarea: &Tarea) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|t| t.id() != tarea.id());
            guard.push(tarea.clone());
            Ok(())
        }
    }

    struct AlmacenMemoriaFalso {
        memorias: Mutex<HashMap<String, String>>,
        kanbans: Mutex<HashMap<String, String>>,
    }
    impl AlmacenMemoria for AlmacenMemoriaFalso {
        fn leer_memoria(&self, ruta_proyecto: &str) -> Result<Option<String>, String> {
            Ok(self.memorias.lock().unwrap().get(ruta_proyecto).cloned())
        }
        fn guardar_memoria(&self, ruta_proyecto: &str, contenido: &str) -> Result<(), String> {
            self.memorias
                .lock()
                .unwrap()
                .insert(ruta_proyecto.to_string(), contenido.to_string());
            Ok(())
        }
        fn guardar_kanban_md(
            &self,
            ruta_proyecto: &str,
            contenido: &str,
        ) -> Result<String, String> {
            self.kanbans
                .lock()
                .unwrap()
                .insert(ruta_proyecto.to_string(), contenido.to_string());
            Ok(format!("{ruta_proyecto}/kanban.md"))
        }
    }

    struct ImportadorFalso(Vec<DatosNuevaTarea>);
    impl ImportadorTareas for ImportadorFalso {
        fn leer_desde_ruta(
            &self,
            _proyecto_id: &str,
            _ruta_fichero: &str,
        ) -> Result<Vec<DatosNuevaTarea>, String> {
            Ok(self.0.clone())
        }
    }

    fn proyectos_ejemplo() -> RepoProyectosFalso {
        let p1 = Proyecto::nuevo(
            "p1",
            "Prioritario",
            "~/Proyectos/uno",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Priorizado,
        )
        .unwrap();
        let p2 = Proyecto::nuevo(
            "p2",
            "Secundario",
            "~/Proyectos/dos",
            TipoProyecto::EspacioSinCodigo,
            FaseProyecto::Cola,
        )
        .unwrap();
        RepoProyectosFalso(Mutex::new(vec![p1, p2]))
    }

    #[test]
    fn ciclo_completo_de_tareas_filtros_bloqueo_y_dependencias() {
        let repo_p = proyectos_ejemplo();
        let repo_t = RepoTareasFalso(Mutex::new(vec![]));

        let t1 = crear_tarea(
            &repo_p,
            &repo_t,
            DatosNuevaTarea {
                id: "t1".into(),
                proyecto_id: "p1".into(),
                codigo_externo: Some("k1".into()),
                titulo: "Base".into(),
                descripcion: String::new(),
                estado: EstadoKanban::Pendiente,
                prioridad: PrioridadTarea::Alta,
                complejidad: NivelComplejidad::Ligera,
                comando_verificacion: None,
                depende_de: vec![],
                bloqueada_por: None,
            },
        )
        .unwrap();

        let _t2 = crear_tarea(
            &repo_p,
            &repo_t,
            DatosNuevaTarea {
                id: "t2".into(),
                proyecto_id: "p1".into(),
                codigo_externo: None,
                titulo: "Dependiente".into(),
                descripcion: String::new(),
                estado: EstadoKanban::Pendiente,
                prioridad: PrioridadTarea::Media,
                complejidad: NivelComplejidad::Estandar,
                comando_verificacion: None,
                depende_de: vec!["k1".into()],
                bloqueada_por: None,
            },
        )
        .unwrap();

        let _t3 = crear_tarea(
            &repo_p,
            &repo_t,
            DatosNuevaTarea {
                id: "t3".into(),
                proyecto_id: "p2".into(),
                codigo_externo: None,
                titulo: "Secundaria".into(),
                descripcion: String::new(),
                estado: EstadoKanban::Backlog,
                prioridad: PrioridadTarea::Baja,
                complejidad: NivelComplejidad::Ligera,
                comando_verificacion: None,
                depende_de: vec![],
                bloqueada_por: None,
            },
        )
        .unwrap();

        assert!(mover_tarea(&repo_t, "t2", EstadoKanban::EnCurso).is_err());

        mover_tarea(&repo_t, t1.id(), EstadoKanban::Hecho).unwrap();
        let t2_en_curso = mover_tarea(&repo_t, "t2", EstadoKanban::EnCurso).unwrap();
        assert_eq!(t2_en_curso.estado(), EstadoKanban::EnCurso);

        let bloqueada = bloquear_tarea(&repo_t, "t2", "Esperando confirmacion").unwrap();
        assert_eq!(bloqueada.estado(), EstadoKanban::EsperandoDecision);
        let libre = desbloquear_tarea(&repo_t, "t2").unwrap();
        assert_eq!(libre.estado(), EstadoKanban::Pendiente);

        let solo_prio = listar_tareas(
            &repo_p,
            &repo_t,
            &FiltroKanban {
                solo_priorizados: true,
                estado: Some(EstadoKanban::Pendiente),
                prioridad: Some(PrioridadTarea::Media),
                proyecto_id: None,
            },
        )
        .unwrap();
        assert_eq!(solo_prio.len(), 1);
        assert_eq!(solo_prio[0].id(), "t2");
    }

    #[test]
    fn importacion_es_idempotente_y_gestiona_memoria_y_exportacion_kanban() {
        let repo_p = proyectos_ejemplo();
        let repo_t = RepoTareasFalso(Mutex::new(vec![]));
        let almacen = AlmacenMemoriaFalso {
            memorias: Mutex::new(HashMap::new()),
            kanbans: Mutex::new(HashMap::new()),
        };

        let importador = ImportadorFalso(vec![DatosNuevaTarea {
            id: "imp-1".into(),
            proyecto_id: "p1".into(),
            codigo_externo: Some("ext-1".into()),
            titulo: "Migrar tablero".into(),
            descripcion: "Detalle".into(),
            estado: EstadoKanban::Pendiente,
            prioridad: PrioridadTarea::Alta,
            complejidad: NivelComplejidad::Estandar,
            comando_verificacion: None,
            depende_de: vec![],
            bloqueada_por: None,
        }]);

        let r1 =
            importar_tareas_desde_fuente(&repo_p, &repo_t, &importador, "p1", "f.json").unwrap();
        assert_eq!(
            r1,
            ResumenImportacion {
                importadas: 1,
                omitidas_duplicadas: 0
            }
        );

        let r2 =
            importar_tareas_desde_fuente(&repo_p, &repo_t, &importador, "p1", "f.json").unwrap();
        assert_eq!(
            r2,
            ResumenImportacion {
                importadas: 0,
                omitidas_duplicadas: 1
            }
        );

        let mem_inicial = leer_memoria_proyecto(&repo_p, &almacen, "p1").unwrap();
        assert!(mem_inicial.contenido.contains("# MEMORY.md — Prioritario"));

        guardar_memoria_proyecto(&repo_p, &almacen, "p1", "# MEMORY.md\n- Estado actualizado")
            .unwrap();
        let mem_leida = leer_memoria_proyecto(&repo_p, &almacen, "p1").unwrap();
        assert!(mem_leida.contenido.contains("Estado actualizado"));

        let ruta_kanban = exportar_kanban_proyecto(&repo_p, &repo_t, &almacen, "p1").unwrap();
        assert_eq!(ruta_kanban, "~/Proyectos/uno/kanban.md");
        assert!(almacen
            .kanbans
            .lock()
            .unwrap()
            .get("~/Proyectos/uno")
            .unwrap()
            .contains("Migrar tablero"));

        // Verifica ramas de error por proyecto o tarea inexistente
        assert!(crear_tarea(
            &repo_p,
            &repo_t,
            DatosNuevaTarea {
                id: "x".into(),
                proyecto_id: "no-existe".into(),
                codigo_externo: None,
                titulo: "X".into(),
                descripcion: String::new(),
                estado: EstadoKanban::Pendiente,
                prioridad: PrioridadTarea::Baja,
                complejidad: NivelComplejidad::Ligera,
                comando_verificacion: None,
                depende_de: vec![],
                bloqueada_por: None,
            }
        )
        .is_err());
        assert!(mover_tarea(&repo_t, "no-existe", EstadoKanban::Hecho).is_err());
        assert!(bloquear_tarea(&repo_t, "no-existe", "motivo").is_err());
        assert!(desbloquear_tarea(&repo_t, "no-existe").is_err());
        assert!(
            importar_tareas_desde_fuente(&repo_p, &repo_t, &importador, "no-existe", "f.json")
                .is_err()
        );
        assert!(leer_memoria_proyecto(&repo_p, &almacen, "no-existe").is_err());
        assert!(guardar_memoria_proyecto(&repo_p, &almacen, "no-existe", "").is_err());
        assert!(exportar_kanban_proyecto(&repo_p, &repo_t, &almacen, "no-existe").is_err());

        let filtradas_proy = listar_tareas(
            &repo_p,
            &repo_t,
            &FiltroKanban {
                proyecto_id: Some("p1".into()),
                estado: None,
                prioridad: None,
                solo_priorizados: false,
            },
        )
        .unwrap();
        assert_eq!(filtradas_proy.len(), 1);
    }
}
