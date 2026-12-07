# Kleiber

> Gestor de proyectos y orquestador multi-agente nativo en **Tauri v2**, nombrado en honor a Carlos Kleiber.

**Kleiber** reúne en un único puesto de mando local todos tus proyectos (repositorios Git y espacios de trabajo sin código), centraliza sus tableros Kanban, comparte memoria en archivos Markdown entre agentes de distintas suscripciones (**Claude Code** y **Antigravity**) y optimiza el consumo de tokens mediante sesiones limpias desde cero, enrutamiento inteligente de modelos y carga mínima de herramientas MCP.

## Pilares del diseño

- **Multi-suscripción equilibrada**: orquesta sesiones sobre **Claude Pro** (`claude` CLI con perfil aislado `CLAUDE_CONFIG_DIR`) y **Google AI Pro** (`agy` CLI), repartiendo carga y permitiendo respaldo automático ante límites de cuota.
- **Sesiones desde 0 con memoria en Markdown**: en lugar de arrastrar conversaciones kilométricas, cada tarea abre una sesión limpia alimentada por `AGENTS.md`, `MEMORY.md` y el paquete de contexto de la tarjeta.
- **Kanban centralizado y foco**: SQLite local como única fuente de verdad (`~/.kleiber/kleiber.db`), con importadores puntuales para formatos existentes (`FEATURES.json`, tableros Markdown) y exportación viva a `.md`.
- **Enrutamiento inteligente y ahorro de tokens**: selecciona proveedor, modelo y nivel de esfuerzo según la complejidad real de la tarea, inyecta únicamente los servidores MCP estrictamente necesarios y soporta compresión de terminal con `rtk`.
- **Modo dual**: modo **Conductor** (terminal interactiva embebida sobre `tmux`) y modo **Orquestador** (ejecución autónoma estructurada con verificación objetiva mediante `.puerta`).
- **Privacidad y Open Source por defecto**: toda la configuración personal, rutas locales, credenciales y registros viven fuera del repositorio en `~/.kleiber/`.

## Arquitectura

Kleiber sigue **DDD + Arquitectura Hexagonal + SOLID + TDD** con código y documentación 100% en español:

- `src-tauri/src/dominio/`: núcleo puro en Rust (cero dependencias de Tauri, SQLite, red o sistema de ficheros).
- `src-tauri/src/aplicacion/`: casos de uso y puertos (`traits`).
- `src-tauri/src/infraestructura/`: adaptadores concretos (SQLite, registros `.jsonl`, CLI de Claude y Antigravity, preparado para ACP, Git y `.puerta`).
- `src-tauri/src/interfaz/`: comandos IPC de Tauri y barra de menús.
- `src/`: interfaz en **React 19 + TypeScript + Tailwind CSS**, estructurada también en `dominio/`, `aplicacion/`, `infraestructura/` y `presentacion/`.

## Requisitos previos

- **Node.js** `>= 22` y **pnpm**
- **Rust** estable (`rustup`, `cargo`, `clippy`, `rustfmt`, `llvm-tools-preview`)
- **macOS** con Xcode Command Line Tools (`xcode-select --install`)
- **tmux** (para sesiones interactivas persistentes)
- Al menos un CLI de agente instalado y autenticado: `claude` y/o `agy`

## Desarrollo local

```bash
# Instalar dependencias frontend
pnpm install

# Ejecutar la puerta completa (pureza DDD, anti-fugas, tests + cobertura Rust y TS, compilación)
sh .puerta

# Arrancar la app en modo desarrollo
pnpm tauri dev
```

## Configuración local

La configuración personal no se versiona en Git. Copia [`ejemplo-configuracion.json`](./ejemplo-configuracion.json) a `~/.kleiber/configuracion.json` y adáptalo a tus rutas y perfiles locales.

## Contribuir

Lee [`CONTRIBUTING.md`](./CONTRIBUTING.md) y [`AGENTS.md`](./AGENTS.md) antes de abrir cambios. Toda contribución debe pasar `sh .puerta` en verde.

## Licencia

[MIT](./LICENSE)
