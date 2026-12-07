import type { NivelComplejidad } from "./salud";

export type TipoProyecto = "repositorio_git" | "espacio_sin_codigo";

export type FaseProyecto =
  | "priorizado"
  | "activo"
  | "piloto"
  | "reloj"
  | "cola";

export interface Proyecto {
  id: string;
  nombre: string;
  ruta_relativa: string;
  tipo: TipoProyecto;
  fase: FaseProyecto;
}

export interface ComandoRegistrarProyecto {
  id: string;
  nombre: string;
  ruta_relativa: string;
  tipo: TipoProyecto;
  fase: FaseProyecto;
}

export type EstadoKanban =
  | "backlog"
  | "pendiente"
  | "en_curso"
  | "esperando_decision"
  | "verificacion"
  | "hecho";

export type PrioridadTarea = "alta" | "media" | "baja";

export interface Tarea {
  id: string;
  proyecto_id: string;
  codigo_externo: string | null;
  titulo: string;
  descripcion: string;
  estado: EstadoKanban;
  prioridad: PrioridadTarea;
  complejidad: NivelComplejidad;
  comando_verificacion: string | null;
  depende_de: string[];
  bloqueada_por: string | null;
}

export interface DatosNuevaTarea {
  id: string;
  proyecto_id: string;
  codigo_externo: string | null;
  titulo: string;
  descripcion: string;
  estado: EstadoKanban;
  prioridad: PrioridadTarea;
  complejidad: NivelComplejidad;
  comando_verificacion: string | null;
  depende_de: string[];
  bloqueada_por: string | null;
}

export interface FiltroKanban {
  proyecto_id: string | null;
  estado: EstadoKanban | null;
  prioridad: PrioridadTarea | null;
  solo_priorizados: boolean;
}

export type FormatoImportacion = "features_json" | "kanban_markdown";

export interface ResumenImportacion {
  importadas: number;
  omitidas_duplicadas: number;
}

export interface DocumentoMemoria {
  proyecto_id: string;
  contenido: string;
  total_lineas: number;
  excede_recomendacion_l0: boolean;
}

export interface DefinicionColumna {
  estado: EstadoKanban;
  titulo: string;
}

export const COLUMNAS_KANBAN: DefinicionColumna[] = [
  { estado: "backlog", titulo: "Backlog" },
  { estado: "pendiente", titulo: "Por hacer" },
  { estado: "en_curso", titulo: "En curso" },
  { estado: "esperando_decision", titulo: "Esperando decisión" },
  { estado: "verificacion", titulo: "Verificación" },
  { estado: "hecho", titulo: "Hecho" },
];

export const FASES_PROYECTO: FaseProyecto[] = [
  "priorizado",
  "activo",
  "piloto",
  "reloj",
  "cola",
];

export function etiquetaFase(fase: FaseProyecto): string {
  switch (fase) {
    case "priorizado":
      return "Priorizado";
    case "activo":
      return "Activo";
    case "piloto":
      return "Piloto";
    case "reloj":
      return "Reloj";
    case "cola":
      return "Cola";
  }
}

export function etiquetaTipoProyecto(tipo: TipoProyecto): string {
  switch (tipo) {
    case "repositorio_git":
      return "Repositorio Git";
    case "espacio_sin_codigo":
      return "Espacio sin código";
  }
}

export function etiquetaPrioridad(prioridad: PrioridadTarea): string {
  switch (prioridad) {
    case "alta":
      return "Alta";
    case "media":
      return "Media";
    case "baja":
      return "Baja";
  }
}

export function agruparPorColumna(
  tareas: Tarea[],
): Record<EstadoKanban, Tarea[]> {
  const mapa: Record<EstadoKanban, Tarea[]> = {
    backlog: [],
    pendiente: [],
    en_curso: [],
    esperando_decision: [],
    verificacion: [],
    hecho: [],
  };
  for (const tarea of tareas) {
    mapa[tarea.estado].push(tarea);
  }
  return mapa;
}

export interface ResumenCabina {
  proyectosPriorizados: number;
  totalProyectos: number;
  pendientes: number;
  enCurso: number;
  bloqueadas: number;
  hechas: number;
}

export function calcularResumenCabina(
  proyectos: Proyecto[],
  tareas: Tarea[],
): ResumenCabina {
  let proyectosPriorizados = 0;
  for (const proyecto of proyectos) {
    if (proyecto.fase === "priorizado") {
      proyectosPriorizados += 1;
    }
  }

  let pendientes = 0;
  let enCurso = 0;
  let bloqueadas = 0;
  let hechas = 0;
  for (const tarea of tareas) {
    if (tarea.estado === "pendiente") pendientes += 1;
    if (tarea.estado === "en_curso") enCurso += 1;
    if (tarea.estado === "esperando_decision") bloqueadas += 1;
    if (tarea.estado === "hecho") hechas += 1;
  }

  return {
    proyectosPriorizados,
    totalProyectos: proyectos.length,
    pendientes,
    enCurso,
    bloqueadas,
    hechas,
  };
}
