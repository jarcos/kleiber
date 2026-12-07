import { describe, expect, it, vi } from "vitest";
import { AdaptadorSistemaTauri } from "./adaptadorTauri";
import type { RecomendacionModelo, ResumenSalud } from "../dominio/salud";

describe("AdaptadorSistemaTauri", () => {
  it("invoca obtener_salud mediante IPC", async () => {
    const saludEsperada: ResumenSalud = {
      aplicacion: "Kleiber",
      version: "0.1.0",
      proveedores_soportados: ["claude_pro", "antigravity"],
      modo_open_source: true,
    };
    const invocar = vi.fn().mockResolvedValue(saludEsperada);
    const adaptador = new AdaptadorSistemaTauri(invocar);

    const resultado = await adaptador.obtenerSalud();

    expect(invocar).toHaveBeenCalledWith("obtener_salud");
    expect(resultado).toEqual(saludEsperada);
  });

  it("invoca recomendar_enrutamiento pasando complejidad y cuota", async () => {
    const recomendacionEsperada: RecomendacionModelo = {
      proveedor: "antigravity",
      modelo: "gemini-4-hydrogen-low",
      esfuerzo: "bajo",
      motivo: "Tarea ligera",
    };
    const invocar = vi.fn().mockResolvedValue(recomendacionEsperada);
    const adaptador = new AdaptadorSistemaTauri(invocar);

    const resultado = await adaptador.recomendarEnrutamiento("ligera", {
      claude_disponible_pct: 50,
      antigravity_disponible_pct: 80,
    });

    expect(invocar).toHaveBeenCalledWith("recomendar_enrutamiento", {
      complejidad: "ligera",
      cuota: {
        claude_disponible_pct: 50,
        antigravity_disponible_pct: 80,
      },
    });
    expect(resultado).toEqual(recomendacionEsperada);
  });
});
