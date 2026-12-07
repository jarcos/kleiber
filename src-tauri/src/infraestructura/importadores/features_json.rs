use std::fs;

use serde::Deserialize;

use crate::aplicacion::puertos::ImportadorTareas;
use crate::dominio::enrutamiento::NivelComplejidad;
use crate::dominio::tarea::{DatosNuevaTarea, EstadoKanban, PrioridadTarea};
use crate::infraestructura::configuracion::expandir_ruta;

#[derive(Debug, Deserialize)]
struct ArchivoFeatures {
    tareas: Vec<TareaFeatureJson>,
}

#[derive(Debug, Deserialize)]
struct TareaFeatureJson {
    id: String,
    titulo: String,
    #[serde(default)]
    porque: Option<String>,
    #[serde(default)]
    detalle: Option<String>,
    #[serde(default)]
    check: Option<String>,
    #[serde(default)]
    depende_de: Vec<String>,
    #[serde(default)]
    hecha: bool,
    #[serde(default)]
    bloqueada_por: Option<String>,
    #[serde(default)]
    prioridad: Option<u8>,
}

/// Importador one-shot para archivos `FEATURES.json`.
pub struct ImportadorFeaturesJson;

impl ImportadorFeaturesJson {
    pub fn parsear(proyecto_id: &str, contenido: &str) -> Result<Vec<DatosNuevaTarea>, String> {
        let archivo: ArchivoFeatures = serde_json::from_str(contenido)
            .map_err(|e| format!("no se pudo parsear FEATURES.json: {e}"))?;

        let mut resultado = Vec::with_capacity(archivo.tareas.len());
        for t in archivo.tareas {
            let mut partes_desc = Vec::new();
            if let Some(p) = t.porque.filter(|s| !s.trim().is_empty()) {
                partes_desc.push(p);
            }
            if let Some(d) = t.detalle.filter(|s| !s.trim().is_empty()) {
                partes_desc.push(d);
            }
            let descripcion = partes_desc.join("\n\n");

            let estado = if t.hecha {
                EstadoKanban::Hecho
            } else if t
                .bloqueada_por
                .as_deref()
                .is_some_and(|b| !b.trim().is_empty())
            {
                EstadoKanban::EsperandoDecision
            } else {
                EstadoKanban::Pendiente
            };

            let prioridad = match t.prioridad {
                Some(1 | 2) => PrioridadTarea::Alta,
                Some(3 | 4) => PrioridadTarea::Media,
                Some(_) => PrioridadTarea::Baja,
                None => PrioridadTarea::Media,
            };

            let id_interno = format!("{proyecto_id}-{}", t.id.trim());
            resultado.push(DatosNuevaTarea {
                id: id_interno,
                proyecto_id: proyecto_id.to_string(),
                codigo_externo: Some(t.id),
                titulo: t.titulo,
                descripcion,
                estado,
                prioridad,
                complejidad: NivelComplejidad::Estandar,
                comando_verificacion: t.check,
                depende_de: t.depende_de,
                bloqueada_por: t.bloqueada_por,
            });
        }
        Ok(resultado)
    }
}

impl ImportadorTareas for ImportadorFeaturesJson {
    fn leer_desde_ruta(
        &self,
        proyecto_id: &str,
        ruta_fichero: &str,
    ) -> Result<Vec<DatosNuevaTarea>, String> {
        let ruta = expandir_ruta(ruta_fichero);
        let contenido = fs::read_to_string(&ruta)
            .map_err(|e| format!("no se pudo leer '{}': {e}", ruta.display()))?;
        Self::parsear(proyecto_id, &contenido)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parsea_features_json_con_estados_dependencias_y_prioridades() {
        let json = r#"{
            "tareas": [
                {
                    "id": "t1",
                    "titulo": "Primera tarea",
                    "porque": "Motivo",
                    "detalle": "Detalle tecnico",
                    "check": "sh .puerta",
                    "depende_de": [],
                    "hecha": true,
                    "prioridad": 1
                },
                {
                    "id": "t2",
                    "titulo": "Tarea bloqueada",
                    "depende_de": ["t1"],
                    "hecha": false,
                    "bloqueada_por": "Esperando decision",
                    "prioridad": 5
                }
            ]
        }"#;

        let tareas = ImportadorFeaturesJson::parsear("proy", json).unwrap();
        assert_eq!(tareas.len(), 2);
        assert_eq!(tareas[0].id, "proy-t1");
        assert_eq!(tareas[0].estado, EstadoKanban::Hecho);
        assert_eq!(tareas[0].prioridad, PrioridadTarea::Alta);
        assert!(tareas[0].descripcion.contains("Detalle tecnico"));

        assert_eq!(tareas[1].estado, EstadoKanban::EsperandoDecision);
        assert_eq!(tareas[1].prioridad, PrioridadTarea::Baja);
        assert_eq!(tareas[1].depende_de, vec!["t1"]);
    }

    #[test]
    fn lee_features_json_desde_disco() {
        let ruta = std::env::temp_dir().join("kleiber-features-test.json");
        fs::write(&ruta, r#"{"tareas":[{"id":"a1","titulo":"Desde disco"}]}"#).unwrap();
        let imp = ImportadorFeaturesJson;
        let tareas = imp.leer_desde_ruta("demo", ruta.to_str().unwrap()).unwrap();
        assert_eq!(tareas.len(), 1);
        assert_eq!(tareas[0].codigo_externo.as_deref(), Some("a1"));
        let _ = fs::remove_file(&ruta);
    }
}
