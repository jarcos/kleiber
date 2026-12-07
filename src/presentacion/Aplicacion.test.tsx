import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
import { Aplicacion } from "./Aplicacion";

function crearSistemaFalso(): PuertoSistema {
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
      motivo: `Recomendación para tarea ${complejidad}`,
    })),
  };
}

describe("Aplicacion Kleiber", () => {
  it("muestra el estado de salud y permite consultar el enrutador por complejidad", async () => {
    const sistema = crearSistemaFalso();
    const usuario = userEvent.setup();

    render(<Aplicacion sistema={sistema} />);

    expect(await screen.findByText(/v0\.1\.0 · Open Source MIT/)).toBeInTheDocument();
    expect(screen.getByText("Claude Pro")).toBeInTheDocument();
    expect(screen.getByText("Google AI Pro (Antigravity)")).toBeInTheDocument();
    expect(await screen.findByText("gemini-4-carbon-medium")).toBeInTheDocument();

    await usuario.click(screen.getByRole("button", { name: "Profunda" }));
    await waitFor(() => {
      expect(screen.getByText("opus")).toBeInTheDocument();
    });
  });

  it("muestra una alerta si falla la comunicacion con el nucleo", async () => {
    const sistema: PuertoSistema = {
      obtenerSalud: vi.fn().mockRejectedValue(new Error("Fallo de conexion")),
      recomendarEnrutamiento: vi
        .fn()
        .mockRejectedValue(new Error("Sin cuota disponible")),
    };

    render(<Aplicacion sistema={sistema} />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      /Fallo de conexion|Sin cuota disponible/,
    );
  });
});
