import { describe, expect, it } from "vitest";
import {
  etiquetaComplejidad,
  etiquetaEsfuerzo,
  etiquetaProveedor,
} from "./salud";

describe("etiquetas de dominio de Kleiber", () => {
  it("traduce los proveedores soportados a nombres legibles en espanol", () => {
    expect(etiquetaProveedor("claude_pro")).toBe("Claude Pro");
    expect(etiquetaProveedor("antigravity")).toBe("Google AI Pro (Antigravity)");
  });

  it("traduce todos los niveles de complejidad", () => {
    expect(etiquetaComplejidad("ligera")).toBe("Ligera");
    expect(etiquetaComplejidad("estandar")).toBe("Estándar");
    expect(etiquetaComplejidad("profunda")).toBe("Profunda");
  });

  it("traduce todos los niveles de esfuerzo", () => {
    expect(etiquetaEsfuerzo("bajo")).toBe("Esfuerzo bajo");
    expect(etiquetaEsfuerzo("medio")).toBe("Esfuerzo medio");
    expect(etiquetaEsfuerzo("alto")).toBe("Esfuerzo alto");
  });
});
