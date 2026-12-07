import { useEffect, useState } from "react";
import type { PuertoSistema } from "../aplicacion/puertoSistema";
import {
  etiquetaComplejidad,
  etiquetaEsfuerzo,
  etiquetaProveedor,
  type NivelComplejidad,
  type RecomendacionModelo,
  type ResumenSalud,
} from "../dominio/salud";

const COMPLEJIDADES: NivelComplejidad[] = ["ligera", "estandar", "profunda"];

interface PropiedadesAplicacion {
  sistema: PuertoSistema;
}

export function Aplicacion({ sistema }: PropiedadesAplicacion) {
  const [salud, setSalud] = useState<ResumenSalud | null>(null);
  const [complejidad, setComplejidad] = useState<NivelComplejidad>("estandar");
  const [recomendacion, setRecomendacion] =
    useState<RecomendacionModelo | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let activo = true;
    sistema
      .obtenerSalud()
      .then((resumen) => {
        if (activo) {
          setSalud(resumen);
        }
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
    sistema
      .recomendarEnrutamiento(complejidad, {
        claude_disponible_pct: 70,
        antigravity_disponible_pct: 70,
      })
      .then((rec) => {
        if (activo) {
          setRecomendacion(rec);
          setError(null);
        }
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

  return (
    <main className="min-h-screen bg-stone-950 text-stone-100 p-8">
      <div className="mx-auto max-w-4xl space-y-8">
        <header className="flex items-center justify-between border-b border-stone-800 pb-6">
          <div>
            <h1 className="text-3xl font-semibold tracking-tight text-amber-50">
              {salud?.aplicacion ?? "Kleiber"}
            </h1>
            <p className="mt-1 text-sm text-stone-400">
              Cabina local de proyectos y orquestador multi-agente
            </p>
          </div>
          {salud && (
            <span className="rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 text-xs font-medium text-emerald-300">
              v{salud.version} · Open Source MIT
            </span>
          )}
        </header>

        {error && (
          <div
            role="alert"
            className="rounded-xl border border-rose-500/40 bg-rose-950/50 p-4 text-sm text-rose-200"
          >
            {error}
          </div>
        )}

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
                    onClick={() => setComplejidad(nivel)}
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
    </main>
  );
}
