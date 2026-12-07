# CLAUDE.md

Lee [`AGENTS.md`](./AGENTS.md) (contrato canónico de arquitectura e ingeniería) y [`MEMORY.md`](./MEMORY.md) (estado vivo L0 del proyecto).

Recordatorios clave:
- **Idioma**: 100% en español (código, tests, UI, docs y commits).
- **Open Source (MIT)**: cero datos personales, rutas locales absolutas o secretos en el repo; toda configuración de usuario vive en `~/.kleiber/`.
- **Estándares**: TDD estricto, DDD + Hexagonal (dominio puro sin imports externos), SOLID y trinquete de cobertura.
- **Puerta obligatoria**: ejecuta `sh .puerta` antes de commitear; usa `sh herramientas/commit-en-verde.sh "<mensaje>"` para commitear en `main`.
