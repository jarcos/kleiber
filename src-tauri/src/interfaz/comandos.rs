use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::aplicacion::cartera::{
    cambiar_fase_proyecto, listar_proyectos, registrar_proyecto, ComandoRegistrarProyecto,
};
use crate::aplicacion::estado_sistema::{
    obtener_resumen_salud, recomendar_modelo_para_tarea, ResumenSalud,
};
use crate::aplicacion::kanban::{
    bloquear_tarea, crear_tarea, desbloquear_tarea, exportar_kanban_proyecto,
    guardar_memoria_proyecto, importar_tareas_desde_fuente, leer_memoria_proyecto, listar_tareas,
    mover_tarea, FiltroKanban, ResumenImportacion,
};
use crate::aplicacion::puertos::{AlmacenMemoria, ImportadorTareas};
use crate::dominio::enrutamiento::{EstadoCuota, NivelComplejidad, RecomendacionModelo};
use crate::dominio::memoria::DocumentoMemoria;
use crate::dominio::proyecto::{FaseProyecto, Proyecto};
use crate::dominio::tarea::{DatosNuevaTarea, EstadoKanban, Tarea};
use crate::infraestructura::configuracion::ConfiguracionLocal;
use crate::infraestructura::importadores::features_json::ImportadorFeaturesJson;
use crate::infraestructura::importadores::kanban_md::ImportadorKanbanMarkdown;
use crate::infraestructura::memoria::almacen_fs::AlmacenMemoriaFs;
use crate::infraestructura::persistencia::sqlite::RepositorioSqlite;

/// Formato de archivo soportado por los importadores one-shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoImportacion {
    FeaturesJson,
    KanbanMarkdown,
}

/// Estado compartido gestionado por Tauri (raiz de composicion).
pub struct EstadoAplicacion {
    pub sqlite: Arc<RepositorioSqlite>,
    pub memoria: Arc<dyn AlmacenMemoria>,
    pub max_priorizados: usize,
}

impl EstadoAplicacion {
    pub fn desde_configuracion(cfg: &ConfiguracionLocal) -> Result<Self, String> {
        let sqlite = Arc::new(RepositorioSqlite::abrir_en_archivo(&cfg.ruta_base_datos())?);
        Ok(Self {
            sqlite,
            memoria: Arc::new(AlmacenMemoriaFs),
            max_priorizados: cfg.max_proyectos_priorizados,
        })
    }

    #[cfg(test)]
    pub fn en_memoria() -> Self {
        Self {
            sqlite: Arc::new(RepositorioSqlite::en_memoria().unwrap()),
            memoria: Arc::new(AlmacenMemoriaFs),
            max_priorizados: 3,
        }
    }
}

#[tauri::command]
pub fn obtener_salud() -> ResumenSalud {
    obtener_resumen_salud()
}

#[tauri::command]
pub fn recomendar_enrutamiento(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
) -> Result<RecomendacionModelo, String> {
    recomendar_modelo_para_tarea(complejidad, cuota).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_listar_proyectos(estado: State<'_, EstadoAplicacion>) -> Result<Vec<Proyecto>, String> {
    listar_proyectos(estado.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_registrar_proyecto(
    estado: State<'_, EstadoAplicacion>,
    comando: ComandoRegistrarProyecto,
) -> Result<Proyecto, String> {
    registrar_proyecto(estado.sqlite.as_ref(), comando, estado.max_priorizados)
}

#[tauri::command]
pub fn cmd_cambiar_fase_proyecto(
    estado: State<'_, EstadoAplicacion>,
    proyecto_id: String,
    nueva_fase: FaseProyecto,
) -> Result<Proyecto, String> {
    cambiar_fase_proyecto(
        estado.sqlite.as_ref(),
        &proyecto_id,
        nueva_fase,
        estado.max_priorizados,
    )
}

#[tauri::command]
pub fn cmd_listar_tareas(
    estado: State<'_, EstadoAplicacion>,
    filtro: FiltroKanban,
) -> Result<Vec<Tarea>, String> {
    listar_tareas(estado.sqlite.as_ref(), estado.sqlite.as_ref(), &filtro)
}

#[tauri::command]
pub fn cmd_crear_tarea(
    estado: State<'_, EstadoAplicacion>,
    datos: DatosNuevaTarea,
) -> Result<Tarea, String> {
    crear_tarea(estado.sqlite.as_ref(), estado.sqlite.as_ref(), datos)
}

#[tauri::command]
pub fn cmd_mover_tarea(
    estado: State<'_, EstadoAplicacion>,
    tarea_id: String,
    nuevo_estado: EstadoKanban,
) -> Result<Tarea, String> {
    mover_tarea(estado.sqlite.as_ref(), &tarea_id, nuevo_estado)
}

#[tauri::command]
pub fn cmd_bloquear_tarea(
    estado: State<'_, EstadoAplicacion>,
    tarea_id: String,
    motivo: String,
) -> Result<Tarea, String> {
    bloquear_tarea(estado.sqlite.as_ref(), &tarea_id, &motivo)
}

#[tauri::command]
pub fn cmd_desbloquear_tarea(
    estado: State<'_, EstadoAplicacion>,
    tarea_id: String,
) -> Result<Tarea, String> {
    desbloquear_tarea(estado.sqlite.as_ref(), &tarea_id)
}

#[tauri::command]
pub fn cmd_importar_tareas(
    estado: State<'_, EstadoAplicacion>,
    proyecto_id: String,
    ruta_fichero: String,
    formato: FormatoImportacion,
) -> Result<ResumenImportacion, String> {
    ejecutar_importacion(&estado, &proyecto_id, &ruta_fichero, formato)
}

pub fn ejecutar_importacion(
    estado: &EstadoAplicacion,
    proyecto_id: &str,
    ruta_fichero: &str,
    formato: FormatoImportacion,
) -> Result<ResumenImportacion, String> {
    let importador: Box<dyn ImportadorTareas> = match formato {
        FormatoImportacion::FeaturesJson => Box::new(ImportadorFeaturesJson),
        FormatoImportacion::KanbanMarkdown => Box::new(ImportadorKanbanMarkdown),
    };
    importar_tareas_desde_fuente(
        estado.sqlite.as_ref(),
        estado.sqlite.as_ref(),
        importador.as_ref(),
        proyecto_id,
        ruta_fichero,
    )
}

#[tauri::command]
pub fn cmd_leer_memoria(
    estado: State<'_, EstadoAplicacion>,
    proyecto_id: String,
) -> Result<DocumentoMemoria, String> {
    leer_memoria_proyecto(
        estado.sqlite.as_ref(),
        estado.memoria.as_ref(),
        &proyecto_id,
    )
}

#[tauri::command]
pub fn cmd_guardar_memoria(
    estado: State<'_, EstadoAplicacion>,
    proyecto_id: String,
    contenido: String,
) -> Result<DocumentoMemoria, String> {
    guardar_memoria_proyecto(
        estado.sqlite.as_ref(),
        estado.memoria.as_ref(),
        &proyecto_id,
        &contenido,
    )
}

#[tauri::command]
pub fn cmd_exportar_kanban(
    estado: State<'_, EstadoAplicacion>,
    proyecto_id: String,
) -> Result<String, String> {
    exportar_kanban_proyecto(
        estado.sqlite.as_ref(),
        estado.sqlite.as_ref(),
        estado.memoria.as_ref(),
        &proyecto_id,
    )
}

#[cfg(test)]
mod pruebas {
    use std::fs;

    use super::*;
    use crate::dominio::enrutamiento::ProveedorAgente;
    use crate::dominio::proyecto::TipoProyecto;

    #[test]
    fn comando_salud_devuelve_kleiber() {
        let salud = obtener_salud();
        assert_eq!(salud.aplicacion, "Kleiber");
    }

    #[test]
    fn comando_enrutamiento_propaga_recomendacion_y_error() {
        let ok = recomendar_enrutamiento(
            NivelComplejidad::Ligera,
            EstadoCuota {
                claude_disponible_pct: 50,
                antigravity_disponible_pct: 50,
            },
        )
        .unwrap();
        assert_eq!(ok.proveedor, ProveedorAgente::Antigravity);

        let err = recomendar_enrutamiento(
            NivelComplejidad::Ligera,
            EstadoCuota {
                claude_disponible_pct: 0,
                antigravity_disponible_pct: 0,
            },
        );
        assert!(err.is_err());
    }

    #[test]
    fn flujo_integrado_de_estado_aplicacion_e_importadores() {
        let dir = std::env::temp_dir().join("kleiber-cmd-integracion");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let estado = EstadoAplicacion::en_memoria();
        registrar_proyecto(
            estado.sqlite.as_ref(),
            ComandoRegistrarProyecto {
                id: "p-int".into(),
                nombre: "Integracion".into(),
                ruta_relativa: dir.to_str().unwrap().to_string(),
                tipo: TipoProyecto::RepositorioGit,
                fase: FaseProyecto::Priorizado,
            },
            estado.max_priorizados,
        )
        .unwrap();

        let json_path = dir.join("FEATURES.json");
        fs::write(
            &json_path,
            r#"{"tareas":[{"id":"f1","titulo":"Desde json"}]}"#,
        )
        .unwrap();
        let res_json = ejecutar_importacion(
            &estado,
            "p-int",
            json_path.to_str().unwrap(),
            FormatoImportacion::FeaturesJson,
        )
        .unwrap();
        assert_eq!(res_json.importadas, 1);

        let md_path = dir.join("TABLERO.md");
        fs::write(&md_path, "## Pendiente\n- [ ] Desde markdown\n").unwrap();
        let res_md = ejecutar_importacion(
            &estado,
            "p-int",
            md_path.to_str().unwrap(),
            FormatoImportacion::KanbanMarkdown,
        )
        .unwrap();
        assert_eq!(res_md.importadas, 1);

        let cfg = ConfiguracionLocal {
            directorio_datos: dir.join("datos").to_str().unwrap().to_string(),
            max_proyectos_priorizados: 2,
        };
        let estado_archivo = EstadoAplicacion::desde_configuracion(&cfg).unwrap();
        assert_eq!(estado_archivo.max_priorizados, 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
