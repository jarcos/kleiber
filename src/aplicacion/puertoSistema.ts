import type {
  ComandoRegistrarProyecto,
  DatosNuevaTarea,
  DocumentoMemoria,
  EstadoKanban,
  FaseProyecto,
  FiltroKanban,
  FormatoImportacion,
  Proyecto,
  ResumenImportacion,
  Tarea,
} from "../dominio/cartera";
import type {
  EstadoCuota,
  NivelComplejidad,
  RecomendacionModelo,
  ResumenSalud,
} from "../dominio/salud";

/**
 * Puerto estrecho de aplicacion para comunicarse con el nucleo Rust de Kleiber.
 */
export interface PuertoSistema {
  obtenerSalud(): Promise<ResumenSalud>;
  recomendarEnrutamiento(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
  ): Promise<RecomendacionModelo>;
  listarProyectos(): Promise<Proyecto[]>;
  registrarProyecto(comando: ComandoRegistrarProyecto): Promise<Proyecto>;
  cambiarFaseProyecto(
    proyectoId: string,
    nuevaFase: FaseProyecto,
  ): Promise<Proyecto>;
  listarTareas(filtro: FiltroKanban): Promise<Tarea[]>;
  crearTarea(datos: DatosNuevaTarea): Promise<Tarea>;
  moverTarea(tareaId: string, nuevoEstado: EstadoKanban): Promise<Tarea>;
  bloquearTarea(tareaId: string, motivo: string): Promise<Tarea>;
  desbloquearTarea(tareaId: string): Promise<Tarea>;
  importarTareas(
    proyectoId: string,
    rutaFichero: string,
    formato: FormatoImportacion,
  ): Promise<ResumenImportacion>;
  leerMemoria(proyectoId: string): Promise<DocumentoMemoria>;
  guardarMemoria(
    proyectoId: string,
    contenido: string,
  ): Promise<DocumentoMemoria>;
  exportarKanban(proyectoId: string): Promise<string>;
}
