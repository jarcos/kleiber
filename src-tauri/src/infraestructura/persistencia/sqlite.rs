use std::fs;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::aplicacion::puertos::{RepositorioProyectos, RepositorioTareas};
use crate::dominio::enrutamiento::NivelComplejidad;
use crate::dominio::proyecto::{FaseProyecto, Proyecto, TipoProyecto};
use crate::dominio::tarea::{DatosNuevaTarea, EstadoKanban, PrioridadTarea, Tarea};

/// Adaptador SQLite (fuente unica de verdad para proyectos y tareas del Kanban).
pub struct RepositorioSqlite {
    conexion: Mutex<Connection>,
}

struct FilaProyectoCruda {
    id: String,
    nombre: String,
    ruta: String,
    tipo: String,
    fase: String,
}

struct FilaTareaCruda {
    id: String,
    proyecto_id: String,
    codigo_externo: Option<String>,
    titulo: String,
    descripcion: String,
    estado: String,
    prioridad: String,
    complejidad: String,
    comando_verificacion: Option<String>,
    depende_json: String,
    bloqueada_por: Option<String>,
}

impl RepositorioSqlite {
    pub fn abrir_en_archivo(ruta: &Path) -> Result<Self, String> {
        if let Some(padre) = ruta.parent() {
            fs::create_dir_all(padre).map_err(|e| format!("no se pudo crear directorio: {e}"))?;
        }
        let conexion =
            Connection::open(ruta).map_err(|e| format!("no se pudo abrir SQLite: {e}"))?;
        Self::inicializar(conexion)
    }

    pub fn en_memoria() -> Result<Self, String> {
        let conexion = Connection::open_in_memory()
            .map_err(|e| format!("no se pudo abrir SQLite en memoria: {e}"))?;
        Self::inicializar(conexion)
    }

    fn inicializar(conexion: Connection) -> Result<Self, String> {
        conexion
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 PRAGMA journal_mode = WAL;

                 CREATE TABLE IF NOT EXISTS proyectos (
                     id TEXT PRIMARY KEY,
                     nombre TEXT NOT NULL,
                     ruta_relativa TEXT NOT NULL,
                     tipo TEXT NOT NULL,
                     fase TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS tareas (
                     id TEXT PRIMARY KEY,
                     proyecto_id TEXT NOT NULL,
                     codigo_externo TEXT,
                     titulo TEXT NOT NULL,
                     descripcion TEXT NOT NULL,
                     estado TEXT NOT NULL,
                     prioridad TEXT NOT NULL,
                     complejidad TEXT NOT NULL,
                     comando_verificacion TEXT,
                     depende_de_json TEXT NOT NULL,
                     bloqueada_por TEXT,
                     FOREIGN KEY(proyecto_id) REFERENCES proyectos(id) ON DELETE CASCADE
                 );",
            )
            .map_err(|e| format!("error al migrar esquema SQLite: {e}"))?;

        Ok(Self {
            conexion: Mutex::new(conexion),
        })
    }

    fn serializar_enum<T: serde::Serialize>(valor: &T) -> Result<String, String> {
        serde_json::to_string(valor)
            .map(|s| s.trim_matches('"').to_string())
            .map_err(|e| e.to_string())
    }

    fn deserializar_enum<T: serde::de::DeserializeOwned>(texto: &str) -> Result<T, String> {
        serde_json::from_str(&format!("\"{texto}\"")).map_err(|e| e.to_string())
    }

    fn leer_fila_proyecto(fila: &Row<'_>) -> rusqlite::Result<FilaProyectoCruda> {
        Ok(FilaProyectoCruda {
            id: fila.get(0)?,
            nombre: fila.get(1)?,
            ruta: fila.get(2)?,
            tipo: fila.get(3)?,
            fase: fila.get(4)?,
        })
    }

    fn convertir_proyecto(cruda: FilaProyectoCruda) -> Result<Proyecto, String> {
        let tipo: TipoProyecto = Self::deserializar_enum(&cruda.tipo)?;
        let fase: FaseProyecto = Self::deserializar_enum(&cruda.fase)?;
        Proyecto::nuevo(cruda.id, cruda.nombre, cruda.ruta, tipo, fase).map_err(|e| e.to_string())
    }

    fn leer_fila_tarea(fila: &Row<'_>) -> rusqlite::Result<FilaTareaCruda> {
        Ok(FilaTareaCruda {
            id: fila.get(0)?,
            proyecto_id: fila.get(1)?,
            codigo_externo: fila.get(2)?,
            titulo: fila.get(3)?,
            descripcion: fila.get(4)?,
            estado: fila.get(5)?,
            prioridad: fila.get(6)?,
            complejidad: fila.get(7)?,
            comando_verificacion: fila.get(8)?,
            depende_json: fila.get(9)?,
            bloqueada_por: fila.get(10)?,
        })
    }

    fn convertir_tarea(cruda: FilaTareaCruda) -> Result<Tarea, String> {
        let estado: EstadoKanban = Self::deserializar_enum(&cruda.estado)?;
        let prioridad: PrioridadTarea = Self::deserializar_enum(&cruda.prioridad)?;
        let complejidad: NivelComplejidad = Self::deserializar_enum(&cruda.complejidad)?;
        let depende_de: Vec<String> =
            serde_json::from_str(&cruda.depende_json).map_err(|e| e.to_string())?;

        Tarea::nueva(DatosNuevaTarea {
            id: cruda.id,
            proyecto_id: cruda.proyecto_id,
            codigo_externo: cruda.codigo_externo,
            titulo: cruda.titulo,
            descripcion: cruda.descripcion,
            estado,
            prioridad,
            complejidad,
            comando_verificacion: cruda.comando_verificacion,
            depende_de,
            bloqueada_por: cruda.bloqueada_por,
        })
        .map_err(|e| e.to_string())
    }
}

impl RepositorioProyectos for RepositorioSqlite {
    fn listar(&self) -> Result<Vec<Proyecto>, String> {
        let conn = self.conexion.lock().unwrap();
        let crudos: Vec<FilaProyectoCruda> = conn
            .prepare("SELECT id, nombre, ruta_relativa, tipo, fase FROM proyectos")
            .and_then(|mut s| s.query_map([], Self::leer_fila_proyecto)?.collect())
            .map_err(|e| e.to_string())?;
        crudos.into_iter().map(Self::convertir_proyecto).collect()
    }

    fn buscar_por_id(&self, id: &str) -> Result<Option<Proyecto>, String> {
        let conn = self.conexion.lock().unwrap();
        let crudo = conn
            .prepare("SELECT id, nombre, ruta_relativa, tipo, fase FROM proyectos WHERE id = ?1")
            .and_then(|mut s| s.query_row([id], Self::leer_fila_proyecto).optional())
            .map_err(|e| e.to_string())?;
        crudo.map(Self::convertir_proyecto).transpose()
    }

    fn guardar(&self, proyecto: &Proyecto) -> Result<(), String> {
        let conn = self.conexion.lock().unwrap();
        let tipo = Self::serializar_enum(&proyecto.tipo())?;
        let fase = Self::serializar_enum(&proyecto.fase())?;
        conn.execute(
            "INSERT INTO proyectos (id, nombre, ruta_relativa, tipo, fase)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
               nombre = excluded.nombre,
               ruta_relativa = excluded.ruta_relativa,
               tipo = excluded.tipo,
               fase = excluded.fase",
            params![
                proyecto.id(),
                proyecto.nombre(),
                proyecto.ruta_relativa(),
                tipo,
                fase
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

const SELECT_TAREAS: &str = "SELECT id, proyecto_id, codigo_externo, titulo, descripcion, estado,
            prioridad, complejidad, comando_verificacion, depende_de_json, bloqueada_por
     FROM tareas";

impl RepositorioTareas for RepositorioSqlite {
    fn listar_todas(&self) -> Result<Vec<Tarea>, String> {
        let conn = self.conexion.lock().unwrap();
        let crudos: Vec<FilaTareaCruda> = conn
            .prepare(SELECT_TAREAS)
            .and_then(|mut s| s.query_map([], Self::leer_fila_tarea)?.collect())
            .map_err(|e| e.to_string())?;
        crudos.into_iter().map(Self::convertir_tarea).collect()
    }

    fn listar_por_proyecto(&self, proyecto_id: &str) -> Result<Vec<Tarea>, String> {
        let conn = self.conexion.lock().unwrap();
        let consulta = format!("{SELECT_TAREAS} WHERE proyecto_id = ?1");
        let crudos: Vec<FilaTareaCruda> = conn
            .prepare(&consulta)
            .and_then(|mut s| s.query_map([proyecto_id], Self::leer_fila_tarea)?.collect())
            .map_err(|e| e.to_string())?;
        crudos.into_iter().map(Self::convertir_tarea).collect()
    }

    fn buscar_por_id(&self, id: &str) -> Result<Option<Tarea>, String> {
        let conn = self.conexion.lock().unwrap();
        let consulta = format!("{SELECT_TAREAS} WHERE id = ?1");
        let crudo = conn
            .prepare(&consulta)
            .and_then(|mut s| s.query_row([id], Self::leer_fila_tarea).optional())
            .map_err(|e| e.to_string())?;
        crudo.map(Self::convertir_tarea).transpose()
    }

    fn guardar(&self, tarea: &Tarea) -> Result<(), String> {
        let conn = self.conexion.lock().unwrap();
        let estado = Self::serializar_enum(&tarea.estado())?;
        let prioridad = Self::serializar_enum(&tarea.prioridad())?;
        let complejidad = Self::serializar_enum(&tarea.complejidad())?;
        let depende_json = serde_json::to_string(tarea.depende_de()).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO tareas (
                 id, proyecto_id, codigo_externo, titulo, descripcion, estado,
                 prioridad, complejidad, comando_verificacion, depende_de_json, bloqueada_por
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
                 proyecto_id = excluded.proyecto_id,
                 codigo_externo = excluded.codigo_externo,
                 titulo = excluded.titulo,
                 descripcion = excluded.descripcion,
                 estado = excluded.estado,
                 prioridad = excluded.prioridad,
                 complejidad = excluded.complejidad,
                 comando_verificacion = excluded.comando_verificacion,
                 depende_de_json = excluded.depende_de_json,
                 bloqueada_por = excluded.bloqueada_por",
            params![
                tarea.id(),
                tarea.proyecto_id(),
                tarea.codigo_externo(),
                tarea.titulo(),
                tarea.descripcion(),
                estado,
                prioridad,
                complejidad,
                tarea.comando_verificacion(),
                depende_json,
                tarea.bloqueada_por(),
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn persiste_y_recupera_proyectos_y_tareas_en_sqlite() {
        let repo = RepositorioSqlite::en_memoria().unwrap();
        let proyecto = Proyecto::nuevo(
            "proy-demo",
            "Demo SQLite",
            "~/Proyectos/demo",
            TipoProyecto::RepositorioGit,
            FaseProyecto::Priorizado,
        )
        .unwrap();

        RepositorioProyectos::guardar(&repo, &proyecto).unwrap();
        assert_eq!(RepositorioProyectos::listar(&repo).unwrap().len(), 1);
        assert_eq!(
            RepositorioProyectos::buscar_por_id(&repo, "proy-demo")
                .unwrap()
                .unwrap()
                .nombre(),
            "Demo SQLite"
        );
        assert!(RepositorioProyectos::buscar_por_id(&repo, "inexistente")
            .unwrap()
            .is_none());

        let tarea = Tarea::nueva(DatosNuevaTarea {
            id: "t1".into(),
            proyecto_id: "proy-demo".into(),
            codigo_externo: Some("k10".into()),
            titulo: "Probar persistencia".into(),
            descripcion: "Guardar en SQLite".into(),
            estado: EstadoKanban::Pendiente,
            prioridad: PrioridadTarea::Alta,
            complejidad: NivelComplejidad::Estandar,
            comando_verificacion: Some("sh .puerta".into()),
            depende_de: vec!["k9".into()],
            bloqueada_por: None,
        })
        .unwrap();

        RepositorioTareas::guardar(&repo, &tarea).unwrap();
        assert_eq!(RepositorioTareas::listar_todas(&repo).unwrap().len(), 1);
        assert_eq!(
            RepositorioTareas::listar_por_proyecto(&repo, "proy-demo")
                .unwrap()
                .len(),
            1
        );
        let recuperada = RepositorioTareas::buscar_por_id(&repo, "t1")
            .unwrap()
            .unwrap();
        assert_eq!(recuperada.codigo_externo(), Some("k10"));
        assert_eq!(recuperada.depende_de(), &["k9"]);
        assert!(RepositorioTareas::buscar_por_id(&repo, "otra")
            .unwrap()
            .is_none());
    }

    #[test]
    fn abre_base_de_datos_en_archivo_temporal() {
        let ruta = std::env::temp_dir()
            .join("kleiber-sqlite-test")
            .join("prueba.db");
        let _ = fs::remove_file(&ruta);
        let repo = RepositorioSqlite::abrir_en_archivo(&ruta).unwrap();
        assert!(RepositorioProyectos::listar(&repo).unwrap().is_empty());
        let _ = fs::remove_dir_all(ruta.parent().unwrap());
    }
}
