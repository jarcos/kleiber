use std::fs;

use crate::aplicacion::puertos::ImportadorTareas;
use crate::dominio::enrutamiento::NivelComplejidad;
use crate::dominio::tarea::{DatosNuevaTarea, EstadoKanban, PrioridadTarea};
use crate::infraestructura::configuracion::expandir_ruta;

/// Importador one-shot para tableros Kanban en Markdown (encabezados + listas `- [ ]` / `- [x]`).
pub struct ImportadorKanbanMarkdown;

impl ImportadorKanbanMarkdown {
    pub fn parsear(proyecto_id: &str, contenido: &str) -> Vec<DatosNuevaTarea> {
        let mut estado_actual = EstadoKanban::Pendiente;
        let mut prioridad_actual = PrioridadTarea::Media;
        let mut tareas = Vec::new();
        let mut indice: usize = 0;

        for linea in contenido.lines() {
            let limpia = linea.trim();
            if limpia.starts_with("##") {
                let encabezado = limpia.trim_start_matches('#').trim().to_lowercase();
                if encabezado.contains("hecho") || encabezado.contains("done") {
                    estado_actual = EstadoKanban::Hecho;
                } else if encabezado.contains("backlog") || encabezado.contains("fase 2") {
                    estado_actual = EstadoKanban::Backlog;
                    prioridad_actual = PrioridadTarea::Baja;
                } else if encabezado.contains("en curso") || encabezado.contains("progress") {
                    estado_actual = EstadoKanban::EnCurso;
                } else if encabezado.contains("validaci") || encabezado.contains("verificaci") {
                    estado_actual = EstadoKanban::Verificacion;
                } else if encabezado.contains("esperando") || encabezado.contains("bloquead") {
                    estado_actual = EstadoKanban::EsperandoDecision;
                } else {
                    estado_actual = EstadoKanban::Pendiente;
                    prioridad_actual = if encabezado.contains("alta") {
                        PrioridadTarea::Alta
                    } else {
                        PrioridadTarea::Media
                    };
                }
                continue;
            }

            let (hecha, resto) = if let Some(r) = limpia.strip_prefix("- [x] ") {
                (true, r)
            } else if let Some(r) = limpia.strip_prefix("- [X] ") {
                (true, r)
            } else if let Some(r) = limpia.strip_prefix("- [ ] ") {
                (false, r)
            } else {
                continue;
            };

            let (titulo, descripcion) = extraer_titulo_y_descripcion(resto);
            if titulo.is_empty() {
                continue;
            }

            indice += 1;
            let estado = if hecha {
                EstadoKanban::Hecho
            } else {
                estado_actual
            };

            tareas.push(DatosNuevaTarea {
                id: format!("{proyecto_id}-md-{indice}"),
                proyecto_id: proyecto_id.to_string(),
                codigo_externo: Some(format!("md-{indice}")),
                titulo,
                descripcion,
                estado,
                prioridad: prioridad_actual,
                complejidad: NivelComplejidad::Estandar,
                comando_verificacion: None,
                depende_de: vec![],
                bloqueada_por: None,
            });
        }

        tareas
    }
}

fn extraer_titulo_y_descripcion(texto: &str) -> (String, String) {
    let limpio = texto.trim();
    if let Some(tras_inicio) = limpio.strip_prefix("**") {
        if let Some(fin) = tras_inicio.find("**") {
            let titulo = tras_inicio[..fin].trim().to_string();
            let desc = tras_inicio[fin + 2..]
                .trim()
                .trim_start_matches(':')
                .trim()
                .to_string();
            return (titulo, desc);
        }
    }
    (limpio.to_string(), String::new())
}

impl ImportadorTareas for ImportadorKanbanMarkdown {
    fn leer_desde_ruta(
        &self,
        proyecto_id: &str,
        ruta_fichero: &str,
    ) -> Result<Vec<DatosNuevaTarea>, String> {
        let ruta = expandir_ruta(ruta_fichero);
        let contenido = fs::read_to_string(&ruta)
            .map_err(|e| format!("no se pudo leer '{}': {e}", ruta.display()))?;
        Ok(Self::parsear(proyecto_id, &contenido))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn importa_columnas_y_casillas_desde_markdown() {
        let md = r#"
# Tablero Demo

## To-Do — Prioridad Alta
- [ ] **Crear proxy OAuth**: separar secreto del cliente

### Backlog v1.1
- [ ] **Soporte multiplataforma**

## Validacion
- [ ] **Probar en dispositivo real**

## Hecho
- [x] **Nucleo inicial**: publicado en main
"#;

        let tareas = ImportadorKanbanMarkdown::parsear("app", md);
        assert_eq!(tareas.len(), 4);
        assert_eq!(tareas[0].titulo, "Crear proxy OAuth");
        assert_eq!(tareas[0].descripcion, "separar secreto del cliente");
        assert_eq!(tareas[0].estado, EstadoKanban::Pendiente);
        assert_eq!(tareas[0].prioridad, PrioridadTarea::Alta);

        assert_eq!(tareas[1].estado, EstadoKanban::Backlog);
        assert_eq!(tareas[2].estado, EstadoKanban::Verificacion);
        assert_eq!(tareas[3].estado, EstadoKanban::Hecho);
    }

    #[test]
    fn lee_markdown_desde_disco() {
        let ruta = std::env::temp_dir().join("kleiber-tablero-test.md");
        fs::write(&ruta, "## Pendiente\n- [ ] Tarea simple\n").unwrap();
        let imp = ImportadorKanbanMarkdown;
        let tareas = imp.leer_desde_ruta("demo", ruta.to_str().unwrap()).unwrap();
        assert_eq!(tareas.len(), 1);
        assert_eq!(tareas[0].titulo, "Tarea simple");
        let _ = fs::remove_file(&ruta);
    }
}
