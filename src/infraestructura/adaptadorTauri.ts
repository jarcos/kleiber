import { invoke } from "@tauri-apps/api/core";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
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

  listarProyectos(): Promise<Proyecto[]> {
    return this.invocar<Proyecto[]>("cmd_listar_proyectos");
  }

  registrarProyecto(comando: ComandoRegistrarProyecto): Promise<Proyecto> {
    return this.invocar<Proyecto>("cmd_registrar_proyecto", { comando });
  }

  cambiarFaseProyecto(
    proyectoId: string,
    nuevaFase: FaseProyecto,
  ): Promise<Proyecto> {
    return this.invocar<Proyecto>("cmd_cambiar_fase_proyecto", {
      proyectoId,
      nuevaFase,
    });
  }

  listarTareas(filtro: FiltroKanban): Promise<Tarea[]> {
    return this.invocar<Tarea[]>("cmd_listar_tareas", { filtro });
  }

  crearTarea(datos: DatosNuevaTarea): Promise<Tarea> {
    return this.invocar<Tarea>("cmd_crear_tarea", { datos });
  }

  moverTarea(tareaId: string, nuevoEstado: EstadoKanban): Promise<Tarea> {
    return this.invocar<Tarea>("cmd_mover_tarea", { tareaId, nuevoEstado });
  }

  bloquearTarea(tareaId: string, motivo: string): Promise<Tarea> {
    return this.invocar<Tarea>("cmd_bloquear_tarea", { tareaId, motivo });
  }

  desbloquearTarea(tareaId: string): Promise<Tarea> {
    return this.invocar<Tarea>("cmd_desbloquear_tarea", { tareaId });
  }

  importarTareas(
    proyectoId: string,
    rutaFichero: string,
    formato: FormatoImportacion,
  ): Promise<ResumenImportacion> {
    return this.invocar<ResumenImportacion>("cmd_importar_tareas", {
      proyectoId,
      rutaFichero,
      formato,
    });
  }

  leerMemoria(proyectoId: string): Promise<DocumentoMemoria> {
    return this.invocar<DocumentoMemoria>("cmd_leer_memoria", { proyectoId });
  }

  guardarMemoria(
    proyectoId: string,
    contenido: string,
  ): Promise<DocumentoMemoria> {
    return this.invocar<DocumentoMemoria>("cmd_guardar_memoria", {
      proyectoId,
      contenido,
    });
  }

  exportarKanban(proyectoId: string): Promise<string> {
    return this.invocar<string>("cmd_exportar_kanban", { proyectoId });
  }
}
