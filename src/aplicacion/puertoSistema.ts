import type {
  EstadoCuota,
  NivelComplejidad,
  RecomendacionModelo,
  ResumenSalud,
} from "../dominio/salud";

/**
 * Puerto estrecho de aplicacion para consultar el nucleo Rust desde la interfaz.
 */
export interface PuertoSistema {
  obtenerSalud(): Promise<ResumenSalud>;
  recomendarEnrutamiento(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
  ): Promise<RecomendacionModelo>;
}
