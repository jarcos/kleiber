# AGENTS.md — Contrato canónico de Kleiber

Este documento es la fuente canónica de reglas de arquitectura e ingeniería para cualquier persona o agente IA que trabaje en **Kleiber**.

## Idioma y carácter Open Source

- **100% en español**: nombres de módulos, tipos, métodos, pruebas, comentarios, UI, documentación y mensajes de commit.
- **Repositorio público (licencia MIT)**: prohibido introducir rutas absolutas personales, correos privados, secretos, tokens o referencias a proyectos privados del usuario en código, pruebas o documentación. Todo dato específico del equipo del usuario vive en `~/.kleiber/`.

## El contrato de ingeniería

Cuatro reglas verificables automáticamente en `.puerta`:

### 1. TDD — el test primero
- Sin código de producción sin un test que lo pidiera antes (rojo → verde → refactor).
- Los tests describen comportamiento, no detalles internos de implementación.
- Un fallo reportado empieza siempre por un test que lo reproduce.
- Nunca se commitea en rojo.

### 2. DDD y Arquitectura Hexagonal — el dominio primero y aislado
- Capas en Rust (`src-tauri/src/`): `dominio` / `aplicacion` / `infraestructura` / `interfaz`.
- Capas en TypeScript (`src/`): `dominio` / `aplicacion` / `infraestructura` / `presentacion`.
- Las dependencias apuntan siempre hacia dentro.
- **Pureza verificada**: `dominio/` no importa frameworks (`tauri`, `react`, `@tauri-apps/*`), persistencia (`rusqlite`), runtimes asíncronos (`tokio`), ni I/O (`std::fs`, `std::process`, `std::net`).
- Invariantes y comportamiento viven en el dominio (entidades, objetos de valor y servicios de dominio), nunca en modelos anémicos.
- **Capa anticorrupción**: todo CLI externo (`claude`, `agy`, futuro `ACP`, `git`, `tmux`, `rtk`) vive detrás de un puerto estrecho en `aplicacion/puertos/`.

### 3. SOLID — los cinco principios
- **S**: Responsabilidad única.
- **O**: Abierto/cerrado (nuevos proveedores de agentes o importadores se añaden como adaptadores sin editar el dominio).
- **L**: Sustitución de Liskov en implementaciones de puertos.
- **I**: Interfaces/traits estrechos y específicos.
- **D**: Inversión de dependencias (cableado en la raíz de composición en `infraestructura`/`interfaz`).

### 4. Cobertura — trinquete, no aspiración
- Cada lenguaje declara su suelo real de cobertura en su configuración (`vitest.config.ts` y `herramientas/puerta.sh` con `cargo llvm-cov`).
- El suelo **solo sube**. Bajarlo requiere decisión explícita y justificada.
- El código nuevo en `dominio/` y `aplicacion/` debe cubrir sus ramas y errores críticos al 100%.

## Puerta de verificación

El único criterio de «hecho» es ejecutar `sh .puerta` con código de salida `0`. Incluye:
1. Comprobación de pureza DDD (`herramientas/comprobar-pureza.sh`).
2. Guardia anti-fugas Open Source (`herramientas/comprobar-fugas.sh`).
3. Formato, linter (`clippy`), pruebas y cobertura Rust (`cargo llvm-cov`).
4. Comprobación de tipos TypeScript (`tsc --noEmit`), pruebas y cobertura (`vitest --coverage`) y build frontend (`vite build`).
