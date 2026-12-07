import { useState, type FormEvent } from "react";
import {
  agruparPorColumna,
  COLUMNAS_KANBAN,
  etiquetaPrioridad,
  type DatosNuevaTarea,
  type EstadoKanban,
  type FormatoImportacion,
  type PrioridadTarea,
  type Proyecto,
  type Tarea,
} from "../dominio/cartera";
import type { NivelComplejidad } from "../dominio/salud";

interface PropiedadesVistaKanban {
  proyectos: Proyecto[];
  tareas: Tarea[];
  proyectoFiltro: string;
  soloPriorizados: boolean;
  alCambiarProyectoFiltro: (proyectoId: string) => void;
  alCambiarSoloPriorizados: (activo: boolean) => void;
  alCrearTarea: (datos: DatosNuevaTarea) => Promise<void>;
  alMoverTarea: (tareaId: string, estado: EstadoKanban) => Promise<void>;
  alBloquearTarea: (tareaId: string, motivo: string) => Promise<void>;
  alDesbloquearTarea: (tareaId: string) => Promise<void>;
  alImportarTareas: (
    proyectoId: string,
    rutaFichero: string,
    formato: FormatoImportacion,
  ) => Promise<void>;
}

export function VistaKanban({
  proyectos,
  tareas,
  proyectoFiltro,
  soloPriorizados,
  alCambiarProyectoFiltro,
  alCambiarSoloPriorizados,
  alCrearTarea,
  alMoverTarea,
  alBloquearTarea,
  alDesbloquearTarea,
  alImportarTareas,
}: PropiedadesVistaKanban) {
  const [titulo, setTitulo] = useState("");
  const [proyectoIdNueva, setProyectoIdNueva] = useState(
    proyectos[0]?.id ?? "",
  );
  const [prioridad, setPrioridad] = useState<PrioridadTarea>("media");
  const [complejidad, setComplejidad] = useState<NivelComplejidad>("estandar");
  const [rutaImportar, setRutaImportar] = useState("");
  const [formatoImportar, setFormatoImportar] =
    useState<FormatoImportacion>("features_json");

  const proyectoActivo = proyectoIdNueva || proyectos[0]?.id || "";
  const columnas = agruparPorColumna(tareas);
  const nombresProyecto = new Map(proyectos.map((p) => [p.id, p.nombre]));

  async function manejarCrear(evento: FormEvent) {
    evento.preventDefault();
    if (!titulo.trim() || !proyectoActivo) return;
    await alCrearTarea({
      id: `t-${Date.now()}`,
      proyecto_id: proyectoActivo,
      codigo_externo: null,
      titulo: titulo.trim(),
      descripcion: "",
      estado: "pendiente",
      prioridad,
      complejidad,
      comando_verificacion: null,
      depende_de: [],
      bloqueada_por: null,
    });
    setTitulo("");
  }

  async function manejarImportar(evento: FormEvent) {
    evento.preventDefault();
    if (!rutaImportar.trim() || !proyectoActivo) return;
    await alImportarTareas(proyectoActivo, rutaImportar.trim(), formatoImportar);
    setRutaImportar("");
  }

  return (
    <div className="space-y-5">
      <section className="flex flex-wrap items-center gap-3 rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
        <label className="flex items-center gap-2 text-xs text-stone-300">
          <span>Proyecto:</span>
          <select
            aria-label="Filtrar por proyecto"
            value={proyectoFiltro}
            onChange={(e) => alCambiarProyectoFiltro(e.target.value)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="">Todos los proyectos</option>
            {proyectos.map((p) => (
              <option key={p.id} value={p.id}>
                {p.nombre}
              </option>
            ))}
          </select>
        </label>

        <label className="flex items-center gap-2 text-xs text-stone-300">
          <input
            type="checkbox"
            checked={soloPriorizados}
            onChange={(e) => alCambiarSoloPriorizados(e.target.checked)}
            className="rounded border-stone-700 bg-stone-950 accent-amber-500"
          />
          Solo proyectos priorizados
        </label>
      </section>

      <section className="grid gap-4 lg:grid-cols-2">
        <form
          onSubmit={manejarCrear}
          className="flex flex-wrap items-end gap-2 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <div className="min-w-48 flex-1">
            <label className="block text-xs text-stone-400">
              Nueva tarea
              <input
                type="text"
                placeholder="Título de la tarea..."
                value={titulo}
                onChange={(e) => setTitulo(e.target.value)}
                className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
              />
            </label>
          </div>
          <select
            aria-label="Proyecto de nueva tarea"
            value={proyectoActivo}
            onChange={(e) => setProyectoIdNueva(e.target.value)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            {proyectos.map((p) => (
              <option key={p.id} value={p.id}>
                {p.nombre}
              </option>
            ))}
          </select>
          <select
            aria-label="Prioridad"
            value={prioridad}
            onChange={(e) => setPrioridad(e.target.value as PrioridadTarea)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="alta">Alta</option>
            <option value="media">Media</option>
            <option value="baja">Baja</option>
          </select>
          <select
            aria-label="Complejidad"
            value={complejidad}
            onChange={(e) => setComplejidad(e.target.value as NivelComplejidad)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="ligera">Ligera</option>
            <option value="estandar">Estándar</option>
            <option value="profunda">Profunda</option>
          </select>
          <button
            type="submit"
            disabled={!proyectoActivo}
            className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400 disabled:opacity-40"
          >
            Añadir
          </button>
        </form>

        <form
          onSubmit={manejarImportar}
          className="flex flex-wrap items-end gap-2 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <div className="min-w-44 flex-1">
            <label className="block text-xs text-stone-400">
              Importar one-shot (ruta de fichero)
              <input
                type="text"
                placeholder="~/Proyectos/demo/FEATURES.json"
                value={rutaImportar}
                onChange={(e) => setRutaImportar(e.target.value)}
                className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
              />
            </label>
          </div>
          <select
            aria-label="Formato de importación"
            value={formatoImportar}
            onChange={(e) =>
              setFormatoImportar(e.target.value as FormatoImportacion)
            }
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="features_json">FEATURES.json</option>
            <option value="kanban_markdown">Tablero Markdown</option>
          </select>
          <button
            type="submit"
            disabled={!proyectoActivo}
            className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs font-medium text-stone-100 hover:bg-stone-700 disabled:opacity-40"
          >
            Importar
          </button>
        </form>
      </section>

      <section className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
        {COLUMNAS_KANBAN.map((col) => {
          const lista = columnas[col.estado];
          return (
            <div
              key={col.estado}
              className="flex flex-col rounded-2xl border border-stone-800 bg-stone-900/50 p-3"
            >
              <header className="mb-3 flex items-center justify-between px-1">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-stone-300">
                  {col.titulo}
                </h3>
                <span className="rounded-full bg-stone-800 px-2 py-0.5 text-xs text-stone-400">
                  {lista.length}
                </span>
              </header>

              <div className="space-y-2">
                {lista.map((tarea) => (
                  <article
                    key={tarea.id}
                    className="rounded-xl border border-stone-800 bg-stone-950/80 p-3 text-xs"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <p className="font-medium text-stone-100">
                        {tarea.codigo_externo && (
                          <span className="mr-1.5 rounded bg-stone-800 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                            {tarea.codigo_externo}
                          </span>
                        )}
                        {tarea.titulo}
                      </p>
                      <span className="shrink-0 text-[10px] text-stone-400">
                        {etiquetaPrioridad(tarea.prioridad)}
                      </span>
                    </div>

                    <p className="mt-1 text-[11px] text-stone-500">
                      {nombresProyecto.get(tarea.proyecto_id) ??
                        tarea.proyecto_id}
                    </p>

                    {tarea.bloqueada_por && (
                      <p className="mt-2 rounded bg-rose-950/60 px-2 py-1 text-[11px] text-rose-200">
                        {tarea.bloqueada_por}
                      </p>
                    )}

                    <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                      <select
                        aria-label={`Estado de ${tarea.titulo}`}
                        value={tarea.estado}
                        onChange={(e) =>
                          alMoverTarea(
                            tarea.id,
                            e.target.value as EstadoKanban,
                          )
                        }
                        className="rounded border border-stone-700 bg-stone-900 px-1.5 py-0.5 text-[11px] text-stone-200"
                      >
                        {COLUMNAS_KANBAN.map((c) => (
                          <option key={c.estado} value={c.estado}>
                            {c.titulo}
                          </option>
                        ))}
                      </select>

                      {tarea.bloqueada_por ? (
                        <button
                          type="button"
                          onClick={() => alDesbloquearTarea(tarea.id)}
                          className="rounded bg-emerald-900/60 px-2 py-0.5 text-[11px] text-emerald-200 hover:bg-emerald-800/70"
                        >
                          Desbloquear
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() =>
                            alBloquearTarea(
                              tarea.id,
                              "Requiere decisión humana",
                            )
                          }
                          className="rounded bg-stone-800 px-2 py-0.5 text-[11px] text-stone-300 hover:bg-stone-700"
                        >
                          Bloquear
                        </button>
                      )}
                    </div>
                  </article>
                ))}
              </div>
            </div>
          );
        })}
      </section>
    </div>
  );
}
