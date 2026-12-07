export type ProveedorAgente = "claude_pro" | "antigravity";

export type NivelComplejidad = "ligera" | "estandar" | "profunda";

export type EsfuerzoModelo = "bajo" | "medio" | "alto";

export interface EstadoCuota {
  claude_disponible_pct: number;
  antigravity_disponible_pct: number;
}

export interface ResumenSalud {
  aplicacion: string;
  version: string;
  proveedores_soportados: ProveedorAgente[];
  modo_open_source: boolean;
}

export interface RecomendacionModelo {
  proveedor: ProveedorAgente;
  modelo: string;
  esfuerzo: EsfuerzoModelo;
  motivo: string;
}

export function etiquetaProveedor(proveedor: ProveedorAgente): string {
  switch (proveedor) {
    case "claude_pro":
      return "Claude Pro";
    case "antigravity":
      return "Google AI Pro (Antigravity)";
  }
}

export function etiquetaComplejidad(complejidad: NivelComplejidad): string {
  switch (complejidad) {
    case "ligera":
      return "Ligera";
    case "estandar":
      return "Estándar";
    case "profunda":
      return "Profunda";
  }
}

export function etiquetaEsfuerzo(esfuerzo: EsfuerzoModelo): string {
  switch (esfuerzo) {
    case "bajo":
      return "Esfuerzo bajo";
    case "medio":
      return "Esfuerzo medio";
    case "alto":
      return "Esfuerzo alto";
  }
}
