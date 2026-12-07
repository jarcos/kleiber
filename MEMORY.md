# MEMORY.md — Memoria viva de Kleiber (L0)

> Índice corto del estado actual del proyecto. Se actualiza al cerrar cada fase o hito relevante para que cualquier agente arranque desde 0 con contexto exacto.

## Estado actual

- **Fase activa**: Fase 0 — Cimientos, repositorio Open Source (`jarcos/kleiber`, MIT), esqueleto Tauri v2 + React 19 + Tailwind CSS, núcleo DDD/Hexagonal inicial y `.puerta` en verde.
- **Rama principal**: `main` (trabajo directo a `main` validado por `.puerta`).

## Decisiones activas

- **D1 — Nombre e idioma**: el proyecto se llama **Kleiber** (`Kleiber.app`) y todo el código, arquitectura, UI y documentación es 100% en español.
- **D2 — Open Source desde el día 1**: repositorio público bajo licencia MIT; configuración personal desacoplada en `~/.kleiber/` y vigilada por `herramientas/comprobar-fugas.sh`.
- **D3 — Fuente de verdad**: SQLite local (`~/.kleiber/kleiber.db`) + registros append-only `.jsonl` en `~/.kleiber/registros/` + exportación viva a `MEMORY.md` / `kanban.md`.
- **D4 — Proveedores iniciales**: exclusivamente Claude Pro (`claude` CLI con `CLAUDE_CONFIG_DIR` configurable) y Google AI Pro (`agy` CLI), detrás del puerto `EjecutorAgente` preparado para ACP.
- **D5 — Modo dual**: modo Conductor (`xterm.js` + `tmux`) y modo Orquestador (`stream-json` con tope estricto de reintentos y verificación por `.puerta`).

## Mapa de punteros

- Contrato de ingeniería y arquitectura: [`AGENTS.md`](./AGENTS.md)
- Configuración de ejemplo para usuarios: [`ejemplo-configuracion.json`](./ejemplo-configuracion.json)
- Puerta de verificación: [`.puerta`](./.puerta) y [`herramientas/puerta.sh`](./herramientas/puerta.sh)
