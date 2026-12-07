import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
import type { Proyecto, Tarea } from "../dominio/cartera";
import { Aplicacion } from "./Aplicacion";

function crearSistemaEnMemoria(): PuertoSistema {
  const proyectos: Proyecto[] = [
    {
      id: "p1",
      nombre: "Proyecto Alfa",
      ruta_relativa: "~/Proyectos/alfa",
      tipo: "repositorio_git",
      fase: "priorizado",
    },
  ];
  const tareas: Tarea[] = [
    {
      id: "t1",
      proyecto_id: "p1",
      codigo_externo: "a1",
      titulo: "Definir contrato",
      descripcion: "",
      estado: "esperando_decision",
      prioridad: "alta",
      complejidad: "estandar",
      comando_verificacion: null,
      depende_de: [],
      bloqueada_por: "Confirmar esquema",
    },
  ];
  const memorias = new Map<string, string>([
    ["p1", "# MEMORY.md — Proyecto Alfa\n- Listo"],
  ]);

  return {
    obtenerSalud: vi.fn().mockResolvedValue({
      aplicacion: "Kleiber",
      version: "0.1.0",
      proveedores_soportados: ["claude_pro", "antigravity"],
      modo_open_source: true,
    }),
    recomendarEnrutamiento: vi.fn().mockImplementation(async (complejidad) => ({
      proveedor: complejidad === "profunda" ? "claude_pro" : "antigravity",
      modelo:
        complejidad === "profunda"
          ? "opus"
          : complejidad === "ligera"
            ? "gemini-4-hydrogen-low"
            : "gemini-4-carbon-medium",
      esfuerzo:
        complejidad === "profunda"
          ? "alto"
          : complejidad === "ligera"
            ? "bajo"
            : "medio",
      motivo: `Recomendación ${complejidad}`,
    })),
    listarProyectos: vi.fn().mockImplementation(async () => [...proyectos]),
    registrarProyecto: vi.fn().mockImplementation(async (cmd) => {
      proyectos.push(cmd);
      return cmd;
    }),
    cambiarFaseProyecto: vi.fn().mockImplementation(async (id, fase) => {
      const p = proyectos.find((item) => item.id === id)!;
      p.fase = fase;
      return { ...p };
    }),
    listarTareas: vi.fn().mockImplementation(async (filtro) => {
      return tareas.filter((t) => {
        if (filtro.proyecto_id && t.proyecto_id !== filtro.proyecto_id) {
          return false;
        }
        return true;
      });
    }),
    crearTarea: vi.fn().mockImplementation(async (datos) => {
      tareas.push(datos);
      return datos;
    }),
    moverTarea: vi.fn().mockImplementation(async (id, estado) => {
      const t = tareas.find((item) => item.id === id)!;
      t.estado = estado;
      return { ...t };
    }),
    bloquearTarea: vi.fn().mockImplementation(async (id, motivo) => {
      const t = tareas.find((item) => item.id === id)!;
      t.bloqueada_por = motivo;
      t.estado = "esperando_decision";
      return { ...t };
    }),
    desbloquearTarea: vi.fn().mockImplementation(async (id) => {
      const t = tareas.find((item) => item.id === id)!;
      t.bloqueada_por = null;
      t.estado = "pendiente";
      return { ...t };
    }),
    importarTareas: vi.fn().mockResolvedValue({
      importadas: 2,
      omitidas_duplicadas: 1,
    }),
    leerMemoria: vi.fn().mockImplementation(async (id) => {
      const contenido = memorias.get(id) ?? "# MEMORY.md";
      return {
        proyecto_id: id,
        contenido,
        total_lineas: contenido.split("\n").length,
        excede_recomendacion_l0: false,
      };
    }),
    guardarMemoria: vi.fn().mockImplementation(async (id, contenido) => {
      memorias.set(id, contenido);
      return {
        proyecto_id: id,
        contenido,
        total_lineas: contenido.split("\n").length,
        excede_recomendacion_l0: false,
      };
    }),
    exportarKanban: vi.fn().mockResolvedValue("~/Proyectos/alfa/kanban.md"),
  };
}

describe("Aplicacion Kleiber (Fase 1)", () => {
  it("muestra la Cabina, permite desbloquear decisiones y cambiar complejidad", async () => {
    const sistema = crearSistemaEnMemoria();
    const usuario = userEvent.setup();

    render(<Aplicacion sistema={sistema} />);

    expect(
      await screen.findByText(/v0\.1\.0 · Open Source MIT/),
    ).toBeInTheDocument();
    expect(await screen.findByText("Confirmar esquema")).toBeInTheDocument();

    await usuario.click(screen.getByRole("button", { name: "Desbloquear" }));
    await waitFor(() => {
      expect(
        screen.getByText(/No hay decisiones humanas bloqueando tareas/),
      ).toBeInTheDocument();
    });

    await usuario.click(screen.getByRole("button", { name: "Profunda" }));
    expect(await screen.findByText("opus")).toBeInTheDocument();

    await usuario.click(screen.getByRole("button", { name: /Ver tablero/ }));
    expect(screen.getByLabelText("Filtrar por proyecto")).toBeInTheDocument();
  });

  it("permite operar el Kanban unificado: filtrar, crear, mover, bloquear, desbloquear e importar", async () => {
    const sistema = crearSistemaEnMemoria();
    const usuario = userEvent.setup();

    render(<Aplicacion sistema={sistema} />);
    await screen.findByText("Proyecto Alfa");

    await usuario.click(
      screen.getByRole("button", { name: "Kanban unificado" }),
    );

    await usuario.selectOptions(
      screen.getByLabelText("Filtrar por proyecto"),
      "p1",
    );
    await usuario.click(screen.getByLabelText("Solo proyectos priorizados"));

    await usuario.selectOptions(
      screen.getByLabelText("Proyecto de nueva tarea"),
      "p1",
    );
    await usuario.selectOptions(screen.getByLabelText("Prioridad"), "alta");
    await usuario.selectOptions(
      screen.getByLabelText("Complejidad"),
      "profunda",
    );
    await usuario.type(
      screen.getByPlaceholderText("Título de la tarea..."),
      "Escribir pruebas",
    );
    await usuario.click(screen.getByRole("button", { name: "Añadir" }));
    expect(await screen.findByText("Escribir pruebas")).toBeInTheDocument();

    await usuario.selectOptions(
      screen.getByLabelText("Estado de Escribir pruebas"),
      "en_curso",
    );
    expect(sistema.moverTarea).toHaveBeenCalled();

    await usuario.click(screen.getByRole("button", { name: "Bloquear" }));
    expect(sistema.bloquearTarea).toHaveBeenCalled();

    const botonesDesbloquear = await screen.findAllByRole("button", {
      name: "Desbloquear",
    });
    await usuario.click(botonesDesbloquear[0]!);
    expect(sistema.desbloquearTarea).toHaveBeenCalled();

    await usuario.selectOptions(
      screen.getByLabelText("Formato de importación"),
      "kanban_markdown",
    );
    await usuario.type(
      screen.getByPlaceholderText("~/Proyectos/demo/FEATURES.json"),
      "~/Proyectos/alfa/TABLERO_TAREAS.md",
    );
    await usuario.click(screen.getByRole("button", { name: "Importar" }));
    expect(
      await screen.findByText(/2 nuevas, 1 duplicadas omitidas/),
    ).toBeInTheDocument();
  });

  it("permite gestionar Cartera, editar MEMORY.md y exportar kanban.md", async () => {
    const sistema = crearSistemaEnMemoria();
    const usuario = userEvent.setup();

    render(<Aplicacion sistema={sistema} />);
    await screen.findByText("Proyecto Alfa");

    await usuario.click(
      screen.getByRole("button", { name: "Cartera y Memoria" }),
    );

    await usuario.type(
      screen.getByPlaceholderText("Nombre del proyecto"),
      "Estudios",
    );
    await usuario.type(
      screen.getByPlaceholderText("~/Proyectos/mi-app"),
      "~/Documentos/estudios",
    );
    await usuario.selectOptions(
      screen.getByLabelText("Tipo de proyecto"),
      "espacio_sin_codigo",
    );
    await usuario.click(
      screen.getByRole("button", { name: "Añadir proyecto" }),
    );
    expect(await screen.findByText("Estudios")).toBeInTheDocument();

    await usuario.selectOptions(
      screen.getByLabelText("Fase de Proyecto Alfa"),
      "activo",
    );
    expect(sistema.cambiarFaseProyecto).toHaveBeenCalledWith("p1", "activo");

    await usuario.click(screen.getByText("Proyecto Alfa"));
    const editor = await screen.findByLabelText("Editor MEMORY.md");
    await usuario.type(editor, "\n- Nueva decisión");
    await usuario.click(
      screen.getByRole("button", { name: "Guardar MEMORY.md" }),
    );
    expect(await screen.findByText(/MEMORY\.md guardado/)).toBeInTheDocument();

    await usuario.click(
      screen.getByRole("button", { name: "Exportar kanban.md" }),
    );
    expect(await screen.findByText(/Kanban exportado/)).toBeInTheDocument();
  });

  it("muestra una alerta si falla la comunicacion con el nucleo", async () => {
    const sistema = crearSistemaEnMemoria();
    sistema.obtenerSalud = vi
      .fn()
      .mockRejectedValue(new Error("Fallo de conexion"));

    render(<Aplicacion sistema={sistema} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Fallo de conexion",
    );
  });
});
