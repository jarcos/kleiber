use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::dominio::enrutamiento::NivelComplejidad;

/// Columnas canonicas del Kanban unificado de Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoKanban {
    Backlog,
    Pendiente,
    EnCurso,
    EsperandoDecision,
    Verificacion,
    Hecho,
}

/// Prioridad relativa de una tarea dentro del tablero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrioridadTarea {
    Alta,
    Media,
    Baja,
}

/// Errores de invariantes del dominio de tareas Kanban.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorTarea {
    #[error("el identificador de la tarea no puede estar vacio")]
    IdVacio,
    #[error("el proyecto asociado no puede estar vacio")]
    ProyectoVacio,
    #[error("el titulo de la tarea no puede estar vacio")]
    TituloVacio,
    #[error("el motivo de bloqueo no puede estar vacio")]
    MotivoBloqueoVacio,
    #[error("la tarea '{id}' no puede depender de si misma")]
    AutoDependencia { id: String },
    #[error("la tarea '{id}' tiene dependencias pendientes: {pendientes:?}")]
    DependenciasSinCerrar { id: String, pendientes: Vec<String> },
}

/// Entidad que representa una tarjeta del Kanban unificado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tarea {
    id: String,
    proyecto_id: String,
    codigo_externo: Option<String>,
    titulo: String,
    descripcion: String,
    estado: EstadoKanban,
    prioridad: PrioridadTarea,
    complejidad: NivelComplejidad,
    comando_verificacion: Option<String>,
    depende_de: Vec<String>,
    bloqueada_por: Option<String>,
}

/// Datos necesarios para construir una tarea nueva validando invariantes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosNuevaTarea {
    pub id: String,
    pub proyecto_id: String,
    pub codigo_externo: Option<String>,
    pub titulo: String,
    pub descripcion: String,
    pub estado: EstadoKanban,
    pub prioridad: PrioridadTarea,
    pub complejidad: NivelComplejidad,
    pub comando_verificacion: Option<String>,
    pub depende_de: Vec<String>,
    pub bloqueada_por: Option<String>,
}

impl Tarea {
    pub fn nueva(datos: DatosNuevaTarea) -> Result<Self, ErrorTarea> {
        let id = datos.id.trim().to_string();
        if id.is_empty() {
            return Err(ErrorTarea::IdVacio);
        }

        let proyecto_id = datos.proyecto_id.trim().to_string();
        if proyecto_id.is_empty() {
            return Err(ErrorTarea::ProyectoVacio);
        }

        let titulo = datos.titulo.trim().to_string();
        if titulo.is_empty() {
            return Err(ErrorTarea::TituloVacio);
        }

        let depende_de: Vec<String> = datos
            .depende_de
            .into_iter()
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty())
            .collect();

        if depende_de.iter().any(|dep| dep == &id) {
            return Err(ErrorTarea::AutoDependencia { id });
        }

        let bloqueada_por = datos
            .bloqueada_por
            .map(|b| b.trim().to_string())
            .filter(|b| !b.is_empty());

        let estado = if bloqueada_por.is_some() && datos.estado != EstadoKanban::Hecho {
            EstadoKanban::EsperandoDecision
        } else {
            datos.estado
        };

        Ok(Self {
            id,
            proyecto_id,
            codigo_externo: datos
                .codigo_externo
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty()),
            titulo,
            descripcion: datos.descripcion.trim().to_string(),
            estado,
            prioridad: datos.prioridad,
            complejidad: datos.complejidad,
            comando_verificacion: datos
                .comando_verificacion
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty()),
            depende_de,
            bloqueada_por,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn proyecto_id(&self) -> &str {
        &self.proyecto_id
    }

    pub fn codigo_externo(&self) -> Option<&str> {
        self.codigo_externo.as_deref()
    }

    pub fn titulo(&self) -> &str {
        &self.titulo
    }

    pub fn descripcion(&self) -> &str {
        &self.descripcion
    }

    pub fn estado(&self) -> EstadoKanban {
        self.estado
    }

    pub fn prioridad(&self) -> PrioridadTarea {
        self.prioridad
    }

    pub fn complejidad(&self) -> NivelComplejidad {
        self.complejidad
    }

    pub fn comando_verificacion(&self) -> Option<&str> {
        self.comando_verificacion.as_deref()
    }

    pub fn depende_de(&self) -> &[String] {
        &self.depende_de
    }

    pub fn bloqueada_por(&self) -> Option<&str> {
        self.bloqueada_por.as_deref()
    }

    pub fn esta_hecha(&self) -> bool {
        self.estado == EstadoKanban::Hecho
    }

    pub fn esta_bloqueada(&self) -> bool {
        self.bloqueada_por.is_some()
    }

    pub fn mover_a(
        &mut self,
        nuevo_estado: EstadoKanban,
        ids_hechas: &HashSet<String>,
    ) -> Result<(), ErrorTarea> {
        if matches!(
            nuevo_estado,
            EstadoKanban::EnCurso | EstadoKanban::Verificacion | EstadoKanban::Hecho
        ) {
            let pendientes: Vec<String> = self
                .depende_de
                .iter()
                .filter(|dep| !ids_hechas.contains(dep.as_str()))
                .cloned()
                .collect();
            if !pendientes.is_empty() {
                return Err(ErrorTarea::DependenciasSinCerrar {
                    id: self.id.clone(),
                    pendientes,
                });
            }
        }
        self.estado = nuevo_estado;
        if nuevo_estado == EstadoKanban::Hecho {
            self.bloqueada_por = None;
        }
        Ok(())
    }

    pub fn bloquear(&mut self, motivo: impl Into<String>) -> Result<(), ErrorTarea> {
        let limpio = motivo.into().trim().to_string();
        if limpio.is_empty() {
            return Err(ErrorTarea::MotivoBloqueoVacio);
        }
        self.bloqueada_por = Some(limpio);
        self.estado = EstadoKanban::EsperandoDecision;
        Ok(())
    }

    pub fn desbloquear(&mut self) {
        self.bloqueada_por = None;
        if self.estado == EstadoKanban::EsperandoDecision {
            self.estado = EstadoKanban::Pendiente;
        }
    }

    /// Determina si la tarea puede arrancarse ahora mismo (pendiente, sin bloqueo y dependencias cerradas).
    pub fn es_elegible(&self, ids_hechas: &HashSet<String>) -> bool {
        self.estado == EstadoKanban::Pendiente
            && !self.esta_bloqueada()
            && self
                .depende_de
                .iter()
                .all(|dep| ids_hechas.contains(dep.as_str()))
    }
}

/// Servicio de dominio para seleccionar tareas elegibles respetando dependencias y prioridad.
pub struct SelectorTareasElegibles;

impl SelectorTareasElegibles {
    pub fn filtrar_elegibles(tareas: &[Tarea]) -> Vec<&Tarea> {
        let hechas: HashSet<String> = tareas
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

        let mut elegibles: Vec<&Tarea> = tareas.iter().filter(|t| t.es_elegible(&hechas)).collect();
        elegibles.sort_by_key(|t| t.prioridad());
        elegibles
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn datos_base(id: &str, titulo: &str) -> DatosNuevaTarea {
        DatosNuevaTarea {
            id: id.to_string(),
            proyecto_id: "proy-1".to_string(),
            codigo_externo: None,
            titulo: titulo.to_string(),
            descripcion: "Descripcion de prueba".to_string(),
            estado: EstadoKanban::Pendiente,
            prioridad: PrioridadTarea::Media,
            complejidad: NivelComplejidad::Estandar,
            comando_verificacion: Some("sh .puerta".to_string()),
            depende_de: vec![],
            bloqueada_por: None,
        }
    }

    #[test]
    fn valida_invariantes_basicos_al_crear_tarea() {
        assert_eq!(
            Tarea::nueva(datos_base("  ", "Valida")),
            Err(ErrorTarea::IdVacio)
        );

        let mut sin_proy = datos_base("t1", "Valida");
        sin_proy.proyecto_id = " ".to_string();
        assert_eq!(Tarea::nueva(sin_proy), Err(ErrorTarea::ProyectoVacio));

        assert_eq!(
            Tarea::nueva(datos_base("t1", "   ")),
            Err(ErrorTarea::TituloVacio)
        );

        let mut autodep = datos_base("t1", "Ciclo");
        autodep.depende_de = vec!["t1".to_string()];
        assert_eq!(
            Tarea::nueva(autodep),
            Err(ErrorTarea::AutoDependencia {
                id: "t1".to_string()
            })
        );
    }

    #[test]
    fn tarea_creada_con_bloqueo_entra_en_esperando_decision_y_puede_desbloquearse() {
        let mut datos = datos_base("t1", "Decidir arquitectura");
        datos.bloqueada_por = Some("Falta elegir proveedor de correo".to_string());

        let mut tarea = Tarea::nueva(datos).unwrap();
        assert_eq!(tarea.estado(), EstadoKanban::EsperandoDecision);
        assert!(tarea.esta_bloqueada());
        assert_eq!(
            tarea.bloqueada_por(),
            Some("Falta elegir proveedor de correo")
        );

        tarea.desbloquear();
        assert!(!tarea.esta_bloqueada());
        assert_eq!(tarea.estado(), EstadoKanban::Pendiente);

        assert_eq!(tarea.bloquear("  "), Err(ErrorTarea::MotivoBloqueoVacio));
        tarea.bloquear("Esperando revision").unwrap();
        assert_eq!(tarea.estado(), EstadoKanban::EsperandoDecision);
    }

    #[test]
    fn impide_avanzar_si_faltan_dependencias_cerradas_y_permite_cuando_se_cierran() {
        let mut datos = datos_base("t2", "Implementar endpoint");
        datos.depende_de = vec!["t1".to_string()];
        let mut tarea = Tarea::nueva(datos).unwrap();

        let vacias = HashSet::new();
        assert_eq!(
            tarea.mover_a(EstadoKanban::EnCurso, &vacias),
            Err(ErrorTarea::DependenciasSinCerrar {
                id: "t2".to_string(),
                pendientes: vec!["t1".to_string()]
            })
        );

        let hechas = HashSet::from(["t1".to_string()]);
        tarea.mover_a(EstadoKanban::EnCurso, &hechas).unwrap();
        assert_eq!(tarea.estado(), EstadoKanban::EnCurso);

        tarea.mover_a(EstadoKanban::Hecho, &hechas).unwrap();
        assert!(tarea.esta_hecha());
        assert!(!tarea.esta_bloqueada());
    }

    #[test]
    fn selector_ordena_elegibles_por_prioridad_y_respeta_codigo_externo() {
        let mut t1 = datos_base("uuid-1", "Base hecha");
        t1.codigo_externo = Some("k1".to_string());
        t1.estado = EstadoKanban::Hecho;

        let mut t2 = datos_base("uuid-2", "Baja prioridad lista");
        t2.prioridad = PrioridadTarea::Baja;
        t2.depende_de = vec!["k1".to_string()];

        let mut t3 = datos_base("uuid-3", "Alta prioridad lista");
        t3.prioridad = PrioridadTarea::Alta;

        let mut t4 = datos_base("uuid-4", "Bloqueada por dependencia");
        t4.prioridad = PrioridadTarea::Alta;
        t4.depende_de = vec!["k99".to_string()];

        let lista = vec![
            Tarea::nueva(t1).unwrap(),
            Tarea::nueva(t2).unwrap(),
            Tarea::nueva(t3).unwrap(),
            Tarea::nueva(t4).unwrap(),
        ];

        let elegibles = SelectorTareasElegibles::filtrar_elegibles(&lista);
        let ids: Vec<&str> = elegibles.iter().map(|t| t.id()).collect();
        assert_eq!(ids, vec!["uuid-3", "uuid-2"]);
    }
}
