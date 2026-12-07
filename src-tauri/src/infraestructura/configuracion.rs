use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::aplicacion::cartera::MAX_PRIORIZADOS_POR_DEFECTO;

/// Configuracion local del usuario almacenada fuera de Git en `~/.kleiber/configuracion.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfiguracionLocal {
    #[serde(default = "directorio_datos_por_defecto")]
    pub directorio_datos: String,
    #[serde(default = "max_priorizados_por_defecto")]
    pub max_proyectos_priorizados: usize,
}

fn directorio_datos_por_defecto() -> String {
    "~/.kleiber".to_string()
}

fn max_priorizados_por_defecto() -> usize {
    MAX_PRIORIZADOS_POR_DEFECTO
}

impl Default for ConfiguracionLocal {
    fn default() -> Self {
        Self {
            directorio_datos: directorio_datos_por_defecto(),
            max_proyectos_priorizados: max_priorizados_por_defecto(),
        }
    }
}

/// Expande el prefijo `~/` usando el directorio personal del sistema.
pub fn expandir_ruta(ruta: &str) -> PathBuf {
    if let Some(resto) = ruta.strip_prefix("~/") {
        if let Some(hogar) = dirs::home_dir() {
            return hogar.join(resto);
        }
    } else if ruta == "~" {
        if let Some(hogar) = dirs::home_dir() {
            return hogar;
        }
    }
    PathBuf::from(ruta)
}

impl ConfiguracionLocal {
    pub fn cargar_desde(ruta_fichero: &Path) -> Self {
        match fs::read_to_string(ruta_fichero) {
            Ok(contenido) => serde_json::from_str(&contenido).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn cargar_o_defecto() -> Self {
        let ruta = expandir_ruta("~/.kleiber/configuracion.json");
        Self::cargar_desde(&ruta)
    }

    pub fn ruta_base_datos(&self) -> PathBuf {
        expandir_ruta(&self.directorio_datos).join("kleiber.db")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn carga_valores_por_defecto_si_no_existe_el_fichero() {
        let cfg = ConfiguracionLocal::cargar_desde(Path::new("no-existe-kleiber.json"));
        assert_eq!(cfg.directorio_datos, "~/.kleiber");
        assert_eq!(cfg.max_proyectos_priorizados, 3);
        assert!(cfg.ruta_base_datos().ends_with("kleiber.db"));
    }

    #[test]
    fn carga_configuracion_personalizada_y_expande_rutas() {
        let dir = std::env::temp_dir().join("kleiber-test-cfg");
        let _ = fs::create_dir_all(&dir);
        let fichero = dir.join("configuracion.json");
        fs::write(
            &fichero,
            r#"{"directorioDatos":"~/.kleiber-prueba","maxProyectosPriorizados":2}"#,
        )
        .unwrap();

        let cfg = ConfiguracionLocal::cargar_desde(&fichero);
        assert_eq!(cfg.max_proyectos_priorizados, 2);
        assert!(expandir_ruta("~/ejemplo").ends_with("ejemplo"));
        assert_eq!(expandir_ruta("relativa/a"), PathBuf::from("relativa/a"));

        let _ = fs::remove_dir_all(&dir);
    }
}
