use std::fs;

use crate::aplicacion::puertos::AlmacenMemoria;
use crate::infraestructura::configuracion::expandir_ruta;

/// Adaptador de sistema de ficheros para leer/escribir MEMORY.md y exportar kanban.md.
pub struct AlmacenMemoriaFs;

impl AlmacenMemoria for AlmacenMemoriaFs {
    fn leer_memoria(&self, ruta_proyecto: &str) -> Result<Option<String>, String> {
        let ruta = expandir_ruta(ruta_proyecto).join("MEMORY.md");
        if !ruta.exists() {
            return Ok(None);
        }
        fs::read_to_string(&ruta)
            .map(Some)
            .map_err(|e| format!("no se pudo leer '{}': {e}", ruta.display()))
    }

    fn guardar_memoria(&self, ruta_proyecto: &str, contenido: &str) -> Result<(), String> {
        let base = expandir_ruta(ruta_proyecto);
        fs::create_dir_all(&base)
            .map_err(|e| format!("no se pudo preparar '{}': {e}", base.display()))?;
        let ruta = base.join("MEMORY.md");
        fs::write(&ruta, contenido)
            .map_err(|e| format!("no se pudo guardar '{}': {e}", ruta.display()))
    }

    fn guardar_kanban_md(&self, ruta_proyecto: &str, contenido: &str) -> Result<String, String> {
        let base = expandir_ruta(ruta_proyecto);
        fs::create_dir_all(&base)
            .map_err(|e| format!("no se pudo preparar '{}': {e}", base.display()))?;
        let ruta = base.join("kanban.md");
        fs::write(&ruta, contenido)
            .map_err(|e| format!("no se pudo exportar '{}': {e}", ruta.display()))?;
        Ok(ruta.display().to_string())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_guarda_memoria_y_exporta_kanban_en_disco() {
        let dir = std::env::temp_dir().join("kleiber-memoria-fs-test");
        let _ = fs::remove_dir_all(&dir);
        let ruta = dir.to_str().unwrap();

        let almacen = AlmacenMemoriaFs;
        assert!(almacen.leer_memoria(ruta).unwrap().is_none());

        almacen
            .guardar_memoria(ruta, "# MEMORY.md\n- Decision 1\n")
            .unwrap();
        assert_eq!(
            almacen.leer_memoria(ruta).unwrap().as_deref(),
            Some("# MEMORY.md\n- Decision 1\n")
        );

        let exportado = almacen
            .guardar_kanban_md(ruta, "# Kanban\n- [ ] Probar\n")
            .unwrap();
        assert!(exportado.ends_with("kanban.md"));
        assert!(dir.join("kanban.md").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
