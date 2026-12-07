use crate::dominio::enrutamiento::{ProveedorAgente, RecomendacionModelo};
use crate::dominio::proyecto::Proyecto;

/// Puerto de persistencia de la cartera de proyectos.
pub trait RepositorioProyectos: Send + Sync {
    fn listar(&self) -> Result<Vec<Proyecto>, String>;
    fn guardar(&self, proyecto: &Proyecto) -> Result<(), String>;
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
