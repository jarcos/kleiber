use crate::dominio::enrutamiento::{ProveedorAgente, RecomendacionModelo};
use crate::dominio::proyecto::Proyecto;
use crate::dominio::tarea::{DatosNuevaTarea, Tarea};

/// Puerto estrecho de persistencia para la cartera de proyectos.
pub trait RepositorioProyectos: Send + Sync {
    fn listar(&self) -> Result<Vec<Proyecto>, String>;
    fn buscar_por_id(&self, id: &str) -> Result<Option<Proyecto>, String>;
    fn guardar(&self, proyecto: &Proyecto) -> Result<(), String>;
}

/// Puerto estrecho de persistencia para las tareas del Kanban unificado.
pub trait RepositorioTareas: Send + Sync {
    fn listar_todas(&self) -> Result<Vec<Tarea>, String>;
    fn listar_por_proyecto(&self, proyecto_id: &str) -> Result<Vec<Tarea>, String>;
    fn buscar_por_id(&self, id: &str) -> Result<Option<Tarea>, String>;
    fn guardar(&self, tarea: &Tarea) -> Result<(), String>;
}

/// Puerto estrecho para leer/escribir MEMORY.md y exportar kanban.md en disco.
pub trait AlmacenMemoria: Send + Sync {
    fn leer_memoria(&self, ruta_proyecto: &str) -> Result<Option<String>, String>;
    fn guardar_memoria(&self, ruta_proyecto: &str, contenido: &str) -> Result<(), String>;
    fn guardar_kanban_md(&self, ruta_proyecto: &str, contenido: &str) -> Result<String, String>;
}

/// Puerto estrecho para importadores one-shot (FEATURES.json, tableros Markdown, etc.).
pub trait ImportadorTareas: Send + Sync {
    fn leer_desde_ruta(
        &self,
        proyecto_id: &str,
        ruta_fichero: &str,
    ) -> Result<Vec<DatosNuevaTarea>, String>;
}

/// Solicitud de ejecucion de una sesion desde cero (compatible con CLI y futuro ACP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudSesion {
    pub ruta_trabajo: String,
    pub recomendacion: RecomendacionModelo,
    pub paquete_contexto_md: String,
    pub mcps_permitidos: Vec<String>,
}

/// Puerto estrecho para ejecutar agentes externos (Claude CLI, Antigravity CLI o futuro ACP).
pub trait EjecutorAgente: Send + Sync {
    fn proveedor(&self) -> ProveedorAgente;
    fn lanzar_sesion(&self, solicitud: &SolicitudSesion) -> Result<String, String>;
}
