import { describe, expect, it } from "vitest";
import {
  agruparPorColumna,
  calcularResumenCabina,
  etiquetaFase,
  etiquetaPrioridad,
  etiquetaTipoProyecto,
  type Proyecto,
  type Tarea,
} from "./cartera";

describe("dominio cartera y Kanban (TypeScript)", () => {
  it("traduce fases, tipos de proyecto y prioridades al espanol", () => {
    expect(etiquetaFase("priorizado")).toBe("Priorizado");
    expect(etiquetaFase("activo")).toBe("Activo");
    expect(etiquetaFase("piloto")).toBe("Piloto");
    expect(etiquetaFase("reloj")).toBe("Reloj");
    expect(etiquetaFase("cola")).toBe("Cola");

    expect(etiquetaTipoProyecto("repositorio_git")).toBe("Repositorio Git");
    expect(etiquetaTipoProyecto("espacio_sin_codigo")).toBe(
      "Espacio sin código",
    );

    expect(etiquetaPrioridad("alta")).toBe("Alta");
    expect(etiquetaPrioridad("media")).toBe("Media");
    expect(etiquetaPrioridad("baja")).toBe("Baja");
  });

  it("agrupa tareas por columna y calcula metricas de cabina", () => {
    const proyectos: Proyecto[] = [
      {
        id: "p1",
        nombre: "Alfa",
        ruta_relativa: "~/Proyectos/alfa",
        tipo: "repositorio_git",
        fase: "priorizado",
      },
      {
        id: "p2",
        nombre: "Estudios",
        ruta_relativa: "~/Documentos/estudios",
        tipo: "espacio_sin_codigo",
        fase: "cola",
      },
    ];

    const tareas: Tarea[] = [
      {
        id: "t1",
        proyecto_id: "p1",
        codigo_externo: "a1",
        titulo: "Pendiente",
        descripcion: "",
        estado: "pendiente",
        prioridad: "alta",
        complejidad: "ligera",
        comando_verificacion: null,
        depende_de: [],
        bloqueada_por: null,
      },
      {
        id: "t2",
        proyecto_id: "p1",
        codigo_externo: null,
        titulo: "En curso",
        descripcion: "",
        estado: "en_curso",
        prioridad: "media",
        complejidad: "estandar",
        comando_verificacion: null,
        depende_de: [],
        bloqueada_por: null,
      },
      {
        id: "t3",
        proyecto_id: "p2",
        codigo_externo: null,
        titulo: "Decision",
        descripcion: "",
        estado: "esperando_decision",
        prioridad: "alta",
        complejidad: "profunda",
        comando_verificacion: null,
        depende_de: [],
        bloqueada_por: "Elegir enfoque",
      },
      {
        id: "t4",
        proyecto_id: "p1",
        codigo_externo: null,
        titulo: "Terminada",
        descripcion: "",
        estado: "hecho",
        prioridad: "baja",
        complejidad: "ligera",
        comando_verificacion: null,
        depende_de: [],
        bloqueada_por: null,
      },
    ];

    const columnas = agruparPorColumna(tareas);
    expect(columnas.pendiente).toHaveLength(1);
    expect(columnas.en_curso).toHaveLength(1);
    expect(columnas.esperando_decision).toHaveLength(1);
    expect(columnas.hecho).toHaveLength(1);
    expect(columnas.backlog).toHaveLength(0);

    expect(calcularResumenCabina(proyectos, tareas)).toEqual({
      proyectosPriorizados: 1,
      totalProyectos: 2,
      pendientes: 1,
      enCurso: 1,
      bloqueadas: 1,
      hechas: 1,
    });
  });
});
