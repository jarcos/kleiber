import { describe, expect, it, vi } from "vitest";
import { AdaptadorSistemaTauri } from "./adaptadorTauri";
import type { RecomendacionModelo, ResumenSalud } from "../dominio/salud";

describe("AdaptadorSistemaTauri", () => {
  it("invoca obtener_salud y recomendar_enrutamiento mediante IPC", async () => {
    const saludEsperada: ResumenSalud = {
      aplicacion: "Kleiber",
      version: "0.1.0",
      proveedores_soportados: ["claude_pro", "antigravity"],
      modo_open_source: true,
    };
    const recomendacionEsperada: RecomendacionModelo = {
      proveedor: "antigravity",
      modelo: "gemini-4-hydrogen-low",
      esfuerzo: "bajo",
      motivo: "Tarea ligera",
    };
    const invocar = vi
      .fn()
      .mockResolvedValueOnce(saludEsperada)
      .mockResolvedValueOnce(recomendacionEsperada);
    const adaptador = new AdaptadorSistemaTauri(invocar);

    expect(await adaptador.obtenerSalud()).toEqual(saludEsperada);
    expect(
      await adaptador.recomendarEnrutamiento("ligera", {
        claude_disponible_pct: 50,
        antigravity_disponible_pct: 80,
      }),
    ).toEqual(recomendacionEsperada);
  });

  it("invoca todos los comandos de cartera, Kanban y memoria", async () => {
    const invocar = vi.fn().mockResolvedValue({});
    const adaptador = new AdaptadorSistemaTauri(invocar);

    await adaptador.listarProyectos();
    await adaptador.registrarProyecto({
      id: "p1",
      nombre: "Demo",
      ruta_relativa: "~/Proyectos/demo",
      tipo: "repositorio_git",
      fase: "priorizado",
    });
    await adaptador.cambiarFaseProyecto("p1", "cola");
    await adaptador.listarTareas({
      proyecto_id: null,
      estado: null,
      prioridad: null,
      solo_priorizados: false,
    });
    await adaptador.crearTarea({
      id: "t1",
      proyecto_id: "p1",
      codigo_externo: null,
      titulo: "Probar",
      descripcion: "",
      estado: "pendiente",
      prioridad: "alta",
      complejidad: "ligera",
      comando_verificacion: null,
      depende_de: [],
      bloqueada_por: null,
    });
    await adaptador.moverTarea("t1", "en_curso");
    await adaptador.bloquearTarea("t1", "Decision");
    await adaptador.desbloquearTarea("t1");
    await adaptador.importarTareas("p1", "~/f.json", "features_json");
    await adaptador.leerMemoria("p1");
    await adaptador.guardarMemoria("p1", "# MEMORY");
    await adaptador.exportarKanban("p1");

    const comandos = invocar.mock.calls.map((c) => c[0]);
    expect(comandos).toEqual([
      "cmd_listar_proyectos",
      "cmd_registrar_proyecto",
      "cmd_cambiar_fase_proyecto",
      "cmd_listar_tareas",
      "cmd_crear_tarea",
      "cmd_mover_tarea",
      "cmd_bloquear_tarea",
      "cmd_desbloquear_tarea",
      "cmd_importar_tareas",
      "cmd_leer_memoria",
      "cmd_guardar_memoria",
      "cmd_exportar_kanban",
    ]);
  });
});
