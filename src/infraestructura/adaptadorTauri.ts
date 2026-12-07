import { invoke } from "@tauri-apps/api/core";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
import type {
  EstadoCuota,
  NivelComplejidad,
  RecomendacionModelo,
  ResumenSalud,
} from "../dominio/salud";

export type InvocadorIpc = <T>(
  comando: string,
  argumentos?: Record<string, unknown>,
) => Promise<T>;

export class AdaptadorSistemaTauri implements PuertoSistema {
  private readonly invocar: InvocadorIpc;

  constructor(invocar: InvocadorIpc = invoke) {
    this.invocar = invocar;
  }

  obtenerSalud(): Promise<ResumenSalud> {
    return this.invocar<ResumenSalud>("obtener_salud");
  }

  recomendarEnrutamiento(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
  ): Promise<RecomendacionModelo> {
    return this.invocar<RecomendacionModelo>("recomendar_enrutamiento", {
      complejidad,
      cuota,
    });
  }
}
