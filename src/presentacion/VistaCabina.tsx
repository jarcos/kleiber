import {
  calcularResumenCabina,
  etiquetaFase,
  type Proyecto,
  type Tarea,
} from "../dominio/cartera";
import {
  etiquetaComplejidad,
  etiquetaEsfuerzo,
  etiquetaProveedor,
  type NivelComplejidad,
  type RecomendacionModelo,
  type ResumenSalud,
} from "../dominio/salud";

const COMPLEJIDADES: NivelComplejidad[] = ["ligera", "estandar", "profunda"];

interface PropiedadesVistaCabina {
  salud: ResumenSalud | null;
  proyectos: Proyecto[];
  tareas: Tarea[];
  complejidad: NivelComplejidad;
  recomendacion: RecomendacionModelo | null;
  alCambiarComplejidad: (nivel: NivelComplejidad) => void;
  alDesbloquearTarea: (tareaId: string) => void;
  alAbrirKanban: () => void;
}

export function VistaCabina({
  salud,
  proyectos,
  tareas,
  complejidad,
  recomendacion,
  alCambiarComplejidad,
  alDesbloquearTarea,
  alAbrirKanban,
}: PropiedadesVistaCabina) {
  const resumen = calcularResumenCabina(proyectos, tareas);
  const priorizados = proyectos.filter((p) => p.fase === "priorizado");
  const bloqueadas = tareas.filter((t) => t.estado === "esperando_decision");

  return (
    <div className="space-y-6">
      <section className="grid gap-3 sm:grid-cols-4">
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Foco priorizado</p>
          <p className="mt-1 text-2xl font-semibold text-amber-300">
            {resumen.proyectosPriorizados} / {resumen.totalProyectos}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Por hacer</p>
          <p className="mt-1 text-2xl font-semibold text-stone-100">
            {resumen.pendientes}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Esperando decisión</p>
          <p className="mt-1 text-2xl font-semibold text-rose-300">
            {resumen.bloqueadas}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Completadas</p>
          <p className="mt-1 text-2xl font-semibold text-emerald-300">
            {resumen.hechas}
          </p>
        </div>
      </section>

      <section className="grid gap-4 lg:grid-cols-2">
        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
              Decisiones pendientes
            </h2>
            <button
              type="button"
              onClick={alAbrirKanban}
              className="text-xs text-amber-300 hover:text-amber-200"
            >
              Ver tablero →
            </button>
          </div>
          {bloqueadas.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              No hay decisiones humanas bloqueando tareas ahora mismo.
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {bloqueadas.map((tarea) => (
                <li
                  key={tarea.id}
                  className="flex items-start justify-between gap-3 rounded-xl border border-rose-500/30 bg-rose-950/30 p-3"
                >
                  <div>
                    <p className="text-sm font-medium text-stone-100">
                      {tarea.titulo}
                    </p>
                    <p className="mt-0.5 text-xs text-rose-200">
                      {tarea.bloqueada_por}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => alDesbloquearTarea(tarea.id)}
                    className="shrink-0 rounded-lg bg-stone-800 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-700"
                  >
                    Desbloquear
                  </button>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Proyectos en foco ({priorizados.length})
          </h2>
          {priorizados.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              Marca entre 1 y 3 proyectos como Priorizado en la pestaña Cartera.
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {priorizados.map((proyecto) => (
                <li
                  key={proyecto.id}
                  className="flex items-center justify-between rounded-xl border border-stone-800 bg-stone-950/60 px-3 py-2.5"
                >
                  <div>
                    <p className="text-sm font-medium text-amber-100">
                      {proyecto.nombre}
                    </p>
                    <p className="text-xs text-stone-500">
                      {proyecto.ruta_relativa}
                    </p>
                  </div>
                  <span className="rounded-full bg-amber-500/15 px-2.5 py-0.5 text-xs text-amber-300">
                    {etiquetaFase(proyecto.fase)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </article>
      </section>

      <section className="grid gap-4 sm:grid-cols-2">
        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Suscripciones integradas
          </h2>
          <ul className="mt-3 space-y-2">
            {(salud?.proveedores_soportados ?? []).map((proveedor) => (
              <li
                key={proveedor}
                className="flex items-center gap-2 text-sm text-stone-200"
              >
                <span className="h-2 w-2 rounded-full bg-emerald-400" />
                {etiquetaProveedor(proveedor)}
              </li>
            ))}
          </ul>
        </article>

        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Enrutador inteligente de modelos
          </h2>
          <div className="mt-3 flex gap-2">
            {COMPLEJIDADES.map((nivel) => {
              const seleccionado = nivel === complejidad;
              return (
                <button
                  key={nivel}
                  type="button"
                  onClick={() => alCambiarComplejidad(nivel)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    seleccionado
                      ? "bg-amber-500 text-stone-950"
                      : "bg-stone-800 text-stone-300 hover:bg-stone-700"
                  }`}
                >
                  {etiquetaComplejidad(nivel)}
                </button>
              );
            })}
          </div>
          {recomendacion && (
            <div className="mt-4 rounded-xl border border-stone-800 bg-stone-950/70 p-3 text-sm">
              <p className="font-medium text-amber-200">
                {etiquetaProveedor(recomendacion.proveedor)} ·{" "}
                <code>{recomendacion.modelo}</code>
              </p>
              <p className="mt-1 text-xs text-stone-400">
                {etiquetaEsfuerzo(recomendacion.esfuerzo)} —{" "}
                {recomendacion.motivo}
              </p>
            </div>
          )}
        </article>
      </section>
    </div>
  );
}
