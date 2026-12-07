import { useState, type FormEvent } from "react";
import {
  etiquetaFase,
  etiquetaTipoProyecto,
  FASES_PROYECTO,
  type ComandoRegistrarProyecto,
  type DocumentoMemoria,
  type FaseProyecto,
  type Proyecto,
  type TipoProyecto,
} from "../dominio/cartera";

interface PropiedadesVistaCartera {
  proyectos: Proyecto[];
  proyectoSeleccionadoId: string | null;
  memoria: DocumentoMemoria | null;
  alRegistrarProyecto: (comando: ComandoRegistrarProyecto) => Promise<void>;
  alCambiarFase: (proyectoId: string, fase: FaseProyecto) => Promise<void>;
  alSeleccionarProyecto: (proyectoId: string) => Promise<void>;
  alGuardarMemoria: (proyectoId: string, contenido: string) => Promise<void>;
  alExportarKanban: (proyectoId: string) => Promise<void>;
}

export function VistaCartera({
  proyectos,
  proyectoSeleccionadoId,
  memoria,
  alRegistrarProyecto,
  alCambiarFase,
  alSeleccionarProyecto,
  alGuardarMemoria,
  alExportarKanban,
}: PropiedadesVistaCartera) {
  const [nombre, setNombre] = useState("");
  const [ruta, setRuta] = useState("");
  const [tipo, setTipo] = useState<TipoProyecto>("repositorio_git");
  const [fase, setFase] = useState<FaseProyecto>("cola");
  const [borradorMemoria, setBorradorMemoria] = useState<string | null>(null);

  const contenidoEditor = borradorMemoria ?? memoria?.contenido ?? "";

  async function manejarAlta(evento: FormEvent) {
    evento.preventDefault();
    if (!nombre.trim() || !ruta.trim()) return;
    const id = nombre
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-");
    await alRegistrarProyecto({
      id: `${id}-${Date.now()}`,
      nombre: nombre.trim(),
      ruta_relativa: ruta.trim(),
      tipo,
      fase,
    });
    setNombre("");
    setRuta("");
  }

  async function manejarSeleccion(id: string) {
    setBorradorMemoria(null);
    await alSeleccionarProyecto(id);
  }

  async function manejarGuardarMemoria() {
    if (!proyectoSeleccionadoId) return;
    await alGuardarMemoria(proyectoSeleccionadoId, contenidoEditor);
    setBorradorMemoria(null);
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <div className="space-y-4">
        <form
          onSubmit={manejarAlta}
          className="space-y-3 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Registrar proyecto (Git o espacio sin código)
          </h2>
          <div className="grid gap-2 sm:grid-cols-2">
            <input
              type="text"
              placeholder="Nombre del proyecto"
              value={nombre}
              onChange={(e) => setNombre(e.target.value)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
            />
            <input
              type="text"
              placeholder="~/Proyectos/mi-app"
              value={ruta}
              onChange={(e) => setRuta(e.target.value)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label="Tipo de proyecto"
              value={tipo}
              onChange={(e) => setTipo(e.target.value as TipoProyecto)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              <option value="repositorio_git">Repositorio Git</option>
              <option value="espacio_sin_codigo">Espacio sin código</option>
            </select>
            <select
              aria-label="Fase inicial"
              value={fase}
              onChange={(e) => setFase(e.target.value as FaseProyecto)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              {FASES_PROYECTO.map((f) => (
                <option key={f} value={f}>
                  {etiquetaFase(f)}
                </option>
              ))}
            </select>
            <button
              type="submit"
              className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400"
            >
              Añadir proyecto
            </button>
          </div>
        </form>

        <section className="space-y-2">
          {proyectos.map((proyecto) => {
            const seleccionado = proyecto.id === proyectoSeleccionadoId;
            return (
              <article
                key={proyecto.id}
                className={`flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-4 transition ${
                  seleccionado
                    ? "border-amber-500/60 bg-stone-900"
                    : "border-stone-800 bg-stone-900/50"
                }`}
              >
                <button
                  type="button"
                  onClick={() => manejarSeleccion(proyecto.id)}
                  className="text-left"
                >
                  <p className="text-sm font-medium text-stone-100">
                    {proyecto.nombre}
                  </p>
                  <p className="text-xs text-stone-500">
                    {etiquetaTipoProyecto(proyecto.tipo)} ·{" "}
                    {proyecto.ruta_relativa}
                  </p>
                </button>

                <select
                  aria-label={`Fase de ${proyecto.nombre}`}
                  value={proyecto.fase}
                  onChange={(e) =>
                    alCambiarFase(proyecto.id, e.target.value as FaseProyecto)
                  }
                  className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1 text-xs text-stone-200"
                >
                  {FASES_PROYECTO.map((f) => (
                    <option key={f} value={f}>
                      {etiquetaFase(f)}
                    </option>
                  ))}
                </select>
              </article>
            );
          })}
        </section>
      </div>

      <section className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
              Memoria compartida (MEMORY.md · L0)
            </h2>
            {memoria && (
              <p className="mt-0.5 text-xs text-stone-500">
                {memoria.total_lineas} líneas
                {memoria.excede_recomendacion_l0
                  ? " · excede recomendación L0 (<= 80)"
                  : " · tamaño óptimo"}
              </p>
            )}
          </div>
          {proyectoSeleccionadoId && (
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => alExportarKanban(proyectoSeleccionadoId)}
                className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-700"
              >
                Exportar kanban.md
              </button>
              <button
                type="button"
                onClick={manejarGuardarMemoria}
                className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400"
              >
                Guardar MEMORY.md
              </button>
            </div>
          )}
        </div>

        {proyectoSeleccionadoId ? (
          <textarea
            aria-label="Editor MEMORY.md"
            rows={16}
            value={contenidoEditor}
            onChange={(e) => setBorradorMemoria(e.target.value)}
            className="mt-3 w-full rounded-xl border border-stone-800 bg-stone-950 p-3 font-mono text-xs text-stone-200"
          />
        ) : (
          <p className="mt-4 text-sm text-stone-400">
            Selecciona un proyecto de tu cartera para ver o editar su archivo
            <code> MEMORY.md</code> compartido entre Claude y Antigravity.
          </p>
        )}
      </section>
    </div>
  );
}
