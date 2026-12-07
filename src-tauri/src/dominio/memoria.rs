use serde::{Deserialize, Serialize};

use crate::dominio::proyecto::Proyecto;
use crate::dominio::tarea::{EstadoKanban, Tarea};

/// Limite orientativo de lineas para mantener MEMORY.md L0 ligero y ahorrar tokens.
pub const LIMITE_LINEAS_MEMORIA_L0: usize = 80;

/// Representacion pura del archivo MEMORY.md de un proyecto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentoMemoria {
    pub proyecto_id: String,
    pub contenido: String,
    pub total_lineas: usize,
    pub excede_recomendacion_l0: bool,
}

impl DocumentoMemoria {
    pub fn desde_contenido(proyecto_id: impl Into<String>, contenido: impl Into<String>) -> Self {
        let texto = contenido.into();
        let total_lineas = texto.lines().count();
        Self {
            proyecto_id: proyecto_id.into(),
            contenido: texto,
            total_lineas,
            excede_recomendacion_l0: total_lineas > LIMITE_LINEAS_MEMORIA_L0,
        }
    }

    pub fn plantilla_inicial(proyecto: &Proyecto) -> Self {
        let contenido = format!(
            "# MEMORY.md — {nombre}\n\n\
             > Memoria viva L0 gestionada por Kleiber. Manten este indice breve (<= {limite} lineas)\n\
             > para arrancar sesiones desde 0 con el minimo consumo de tokens.\n\n\
             ## Estado actual\n\n\
             - **Fase**: `{fase:?}`\n\
             - **Tipo**: `{tipo:?}`\n\n\
             ## Decisiones activas\n\n\
             - _(Sin decisiones registradas todavia)_\n\n\
             ## Ultimos hitos\n\n\
             - _(Se actualiza automaticamente al cerrar tareas en Kleiber)_\n",
            nombre = proyecto.nombre(),
            limite = LIMITE_LINEAS_MEMORIA_L0,
            fase = proyecto.fase(),
            tipo = proyecto.tipo(),
        );
        Self::desde_contenido(proyecto.id(), contenido)
    }
}

/// Genera un snapshot legible en Markdown (`kanban.md`) desde las tareas de SQLite.
pub fn renderizar_kanban_markdown(proyecto: &Proyecto, tareas: &[Tarea]) -> String {
    let columnas = [
        (EstadoKanban::EnCurso, "En curso"),
        (EstadoKanban::EsperandoDecision, "Esperando decision"),
        (EstadoKanban::Pendiente, "Por hacer (To-Do)"),
        (EstadoKanban::Verificacion, "Verificacion"),
        (EstadoKanban::Backlog, "Backlog"),
        (EstadoKanban::Hecho, "Hecho"),
    ];

    let mut salida = format!(
        "# Kanban — {nombre}\n\n\
         > Generado automaticamente por Kleiber desde SQLite (fuente unica de verdad).\n\n",
        nombre = proyecto.nombre()
    );

    for (estado, titulo_columna) in columnas {
        let de_columna: Vec<&Tarea> = tareas.iter().filter(|t| t.estado() == estado).collect();
        salida.push_str(&format!(
            "## {titulo_columna} ({cantidad})\n\n",
            cantidad = de_columna.len()
        ));

        if de_columna.is_empty() {
            salida.push_str("- _(Vacio)_\n\n");
            continue;
        }

        for tarea in de_columna {
            let marca = if tarea.esta_hecha() { "x" } else { " " };
            let prefijo = tarea
                .codigo_externo()
                .map(|c| format!("[`{c}`] "))
                .unwrap_or_default();
            let bloqueo = tarea
                .bloqueada_por()
                .map(|b| format!(" — **Bloqueada:** {b}"))
                .unwrap_or_default();
            salida.push_str(&format!(
                "- [{marca}] {prefijo}**{titulo}**{bloqueo}\n",
                titulo = tarea.titulo()
            ));
        }
        salida.push('\n');
    }

    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::dominio::enrutamiento::NivelComplejidad;
    use crate::dominio::proyecto::{FaseProyecto, TipoProyecto};
    use crate::dominio::tarea::{DatosNuevaTarea, PrioridadTarea};

    fn proyecto_demo() -> Proyecto {
        Proyecto::nuevo(
            "p1",
            "Proyecto Demo",
            "~/Proyectos/demo",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Priorizado,
        )
        .unwrap()
    }

    #[test]
    fn detecta_cuando_memoria_l0_excede_el_limite_recomendado() {
        let corta = DocumentoMemoria::plantilla_inicial(&proyecto_demo());
        assert!(!corta.excede_recomendacion_l0);
        assert!(corta.contenido.contains("Proyecto Demo"));

        let larga = DocumentoMemoria::desde_contenido("p1", "linea\n".repeat(90));
        assert!(larga.excede_recomendacion_l0);
        assert_eq!(larga.total_lineas, 90);
    }

    #[test]
    fn renderiza_kanban_markdown_con_columnas_bloqueos_y_hechas() {
        let proyecto = proyecto_demo();
        let t_pendiente = Tarea::nueva(DatosNuevaTarea {
            id: "t1".to_string(),
            proyecto_id: "p1".to_string(),
            codigo_externo: Some("k1".to_string()),
            titulo: "Escribir tests".to_string(),
            descripcion: String::new(),
            estado: EstadoKanban::Pendiente,
            prioridad: PrioridadTarea::Alta,
            complejidad: NivelComplejidad::Ligera,
            comando_verificacion: None,
            depende_de: vec![],
            bloqueada_por: None,
        })
        .unwrap();
        let t_bloqueada = Tarea::nueva(DatosNuevaTarea {
            id: "t2".to_string(),
            proyecto_id: "p1".to_string(),
            codigo_externo: None,
            titulo: "Elegir licencia".to_string(),
            descripcion: String::new(),
            estado: EstadoKanban::Pendiente,
            prioridad: PrioridadTarea::Media,
            complejidad: NivelComplejidad::Ligera,
            comando_verificacion: None,
            depende_de: vec![],
            bloqueada_por: Some("Pendiente de decision humana".to_string()),
        })
        .unwrap();
        let t_hecha = Tarea::nueva(DatosNuevaTarea {
            id: "t3".to_string(),
            proyecto_id: "p1".to_string(),
            codigo_externo: None,
            titulo: "Crear repositorio".to_string(),
            descripcion: String::new(),
            estado: EstadoKanban::Hecho,
            prioridad: PrioridadTarea::Alta,
            complejidad: NivelComplejidad::Ligera,
            comando_verificacion: None,
            depende_de: vec![],
            bloqueada_por: None,
        })
        .unwrap();

        let md = renderizar_kanban_markdown(&proyecto, &[t_pendiente, t_bloqueada, t_hecha]);
        assert!(md.contains("# Kanban — Proyecto Demo"));
        assert!(md.contains("- [ ] [`k1`] **Escribir tests**"));
        assert!(md.contains("**Bloqueada:** Pendiente de decision humana"));
        assert!(md.contains("- [x] **Crear repositorio**"));
    }
}
