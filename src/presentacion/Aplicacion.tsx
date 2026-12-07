import { useCallback, useEffect, useState } from "react";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
import type {
  ComandoRegistrarProyecto,
  DatosNuevaTarea,
  DocumentoMemoria,
  EstadoKanban,
  FaseProyecto,
  FormatoImportacion,
  Proyecto,
  Tarea,
} from "../dominio/cartera";
import type {
  NivelComplejidad,
  RecomendacionModelo,
  ResumenSalud,
} from "../dominio/salud";
import { VistaCabina } from "./VistaCabina";
import { VistaCartera } from "./VistaCartera";
import { VistaKanban } from "./VistaKanban";

type VistaActiva = "cabina" | "kanban" | "cartera";

interface PropiedadesAplicacion {
  sistema: PuertoSistema;
}

export function Aplicacion({ sistema }: PropiedadesAplicacion) {
  const [vista, setVista] = useState<VistaActiva>("cabina");
  const [salud, setSalud] = useState<ResumenSalud | null>(null);
  const [proyectos, setProyectos] = useState<Proyecto[]>([]);
  const [tareas, setTareas] = useState<Tarea[]>([]);
  const [proyectoFiltro, setProyectoFiltro] = useState("");
  const [soloPriorizados, setSoloPriorizados] = useState(false);
  const [proyectoMemoriaId, setProyectoMemoriaId] = useState<string | null>(
    null,
  );
  const [memoria, setMemoria] = useState<DocumentoMemoria | null>(null);
  const [complejidad, setComplejidad] = useState<NivelComplejidad>("estandar");
  const [recomendacion, setRecomendacion] =
    useState<RecomendacionModelo | null>(null);
  const [aviso, setAviso] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const recargarCartera = useCallback(async () => {
    const [listaProyectos, listaTareas] = await Promise.all([
      sistema.listarProyectos(),
      sistema.listarTareas({
        proyecto_id: proyectoFiltro || null,
        estado: null,
        prioridad: null,
        solo_priorizados: soloPriorizados,
      }),
    ]);
    setProyectos(listaProyectos);
    setTareas(listaTareas);
  }, [proyectoFiltro, sistema, soloPriorizados]);

  useEffect(() => {
    let activo = true;
    sistema
      .obtenerSalud()
      .then((resumen) => {
        if (activo) setSalud(resumen);
      })
      .catch((err: unknown) => {
        if (activo) {
          setError(
            err instanceof Error
              ? err.message
              : "No se pudo consultar el estado de Kleiber",
          );
        }
      });
    return () => {
      activo = false;
    };
  }, [sistema]);

  useEffect(() => {
    let activo = true;
    recargarCartera().catch((err: unknown) => {
      if (activo) {
        setError(
          err instanceof Error ? err.message : "Error al cargar cartera",
        );
      }
    });
    return () => {
      activo = false;
    };
  }, [recargarCartera]);

  useEffect(() => {
    let activo = true;
    sistema
      .recomendarEnrutamiento(complejidad, {
        claude_disponible_pct: 70,
        antigravity_disponible_pct: 70,
      })
      .then((rec) => {
        if (activo) setRecomendacion(rec);
      })
      .catch((err: unknown) => {
        if (activo) {
          setError(
            err instanceof Error
              ? err.message
              : "Error al calcular el enrutamiento",
          );
        }
      });
    return () => {
      activo = false;
    };
  }, [complejidad, sistema]);

  async function ejecutarConControl(accion: () => Promise<void>) {
    try {
      setError(null);
      await accion();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : "Operación fallida");
    }
  }

  async function registrarProyecto(comando: ComandoRegistrarProyecto) {
    await ejecutarConControl(async () => {
      await sistema.registrarProyecto(comando);
      setAviso(`Proyecto «${comando.nombre}» registrado.`);
      await recargarCartera();
    });
  }

  async function cambiarFase(proyectoId: string, fase: FaseProyecto) {
    await ejecutarConControl(async () => {
      await sistema.cambiarFaseProyecto(proyectoId, fase);
      await recargarCartera();
    });
  }

  async function seleccionarProyectoMemoria(proyectoId: string) {
    await ejecutarConControl(async () => {
      setProyectoMemoriaId(proyectoId);
      const doc = await sistema.leerMemoria(proyectoId);
      setMemoria(doc);
    });
  }

  async function guardarMemoria(proyectoId: string, contenido: string) {
    await ejecutarConControl(async () => {
      const doc = await sistema.guardarMemoria(proyectoId, contenido);
      setMemoria(doc);
      setAviso("MEMORY.md guardado en disco.");
    });
  }

  async function exportarKanban(proyectoId: string) {
    await ejecutarConControl(async () => {
      const ruta = await sistema.exportarKanban(proyectoId);
      setAviso(`Kanban exportado en ${ruta}`);
    });
  }

  async function crearTarea(datos: DatosNuevaTarea) {
    await ejecutarConControl(async () => {
      await sistema.crearTarea(datos);
      setAviso(`Tarea «${datos.titulo}» creada.`);
      await recargarCartera();
    });
  }

  async function moverTarea(tareaId: string, estado: EstadoKanban) {
    await ejecutarConControl(async () => {
      await sistema.moverTarea(tareaId, estado);
      await recargarCartera();
    });
  }

  async function bloquearTarea(tareaId: string, motivo: string) {
    await ejecutarConControl(async () => {
      await sistema.bloquearTarea(tareaId, motivo);
      await recargarCartera();
    });
  }

  async function desbloquearTarea(tareaId: string) {
    await ejecutarConControl(async () => {
      await sistema.desbloquearTarea(tareaId);
      await recargarCartera();
    });
  }

  async function importarTareas(
    proyectoId: string,
    rutaFichero: string,
    formato: FormatoImportacion,
  ) {
    await ejecutarConControl(async () => {
      const res = await sistema.importarTareas(
        proyectoId,
        rutaFichero,
        formato,
      );
      setAviso(
        `Importación completada: ${res.importadas} nuevas, ${res.omitidas_duplicadas} duplicadas omitidas.`,
      );
      await recargarCartera();
    });
  }

  return (
    <div className="flex min-h-screen bg-stone-950 text-stone-100">
      <aside className="w-56 shrink-0 border-r border-stone-800 bg-stone-950/90 p-4">
        <div className="mb-6">
          <h1 className="text-xl font-semibold tracking-tight text-amber-50">
            {salud?.aplicacion ?? "Kleiber"}
          </h1>
          <p className="mt-0.5 text-xs text-stone-500">
            {salud ? `v${salud.version} · Open Source MIT` : "Orquestador"}
          </p>
        </div>

        <nav className="space-y-1">
          {(
            [
              ["cabina", "Cabina"],
              ["kanban", "Kanban unificado"],
              ["cartera", "Cartera y Memoria"],
            ] as const
          ).map(([id, etiqueta]) => (
            <button
              key={id}
              type="button"
              onClick={() => setVista(id)}
              className={`w-full rounded-xl px-3 py-2 text-left text-sm font-medium transition ${
                vista === id
                  ? "bg-amber-500/15 text-amber-200"
                  : "text-stone-400 hover:bg-stone-900 hover:text-stone-200"
              }`}
            >
              {etiqueta}
            </button>
          ))}
        </nav>
      </aside>

      <main className="flex-1 p-6">
        <div className="mx-auto max-w-6xl space-y-5">
          {error && (
            <div
              role="alert"
              className="rounded-xl border border-rose-500/40 bg-rose-950/50 p-3 text-sm text-rose-200"
            >
              {error}
            </div>
          )}
          {aviso && (
            <div
              role="status"
              className="rounded-xl border border-emerald-500/30 bg-emerald-950/40 p-3 text-sm text-emerald-200"
            >
              {aviso}
            </div>
          )}

          {vista === "cabina" && (
            <VistaCabina
              salud={salud}
              proyectos={proyectos}
              tareas={tareas}
              complejidad={complejidad}
              recomendacion={recomendacion}
              alCambiarComplejidad={setComplejidad}
              alDesbloquearTarea={desbloquearTarea}
              alAbrirKanban={() => setVista("kanban")}
            />
          )}

          {vista === "kanban" && (
            <VistaKanban
              proyectos={proyectos}
              tareas={tareas}
              proyectoFiltro={proyectoFiltro}
              soloPriorizados={soloPriorizados}
              alCambiarProyectoFiltro={setProyectoFiltro}
              alCambiarSoloPriorizados={setSoloPriorizados}
              alCrearTarea={crearTarea}
              alMoverTarea={moverTarea}
              alBloquearTarea={bloquearTarea}
              alDesbloquearTarea={desbloquearTarea}
              alImportarTareas={importarTareas}
            />
          )}

          {vista === "cartera" && (
            <VistaCartera
              proyectos={proyectos}
              proyectoSeleccionadoId={proyectoMemoriaId}
              memoria={memoria}
              alRegistrarProyecto={registrarProyecto}
              alCambiarFase={cambiarFase}
              alSeleccionarProyecto={seleccionarProyectoMemoria}
              alGuardarMemoria={guardarMemoria}
              alExportarKanban={exportarKanban}
            />
          )}
        </div>
      </main>
    </div>
  );
}
