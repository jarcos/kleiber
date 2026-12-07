# Guía de contribución — Kleiber

Gracias por tu interés en contribuir a **Kleiber**. El proyecto mantiene estándares estrictos de ingeniería automatizados en `.puerta`.

## Idioma

Todo el código (módulos, tipos, funciones, pruebas), la interfaz de usuario, la documentación y los mensajes de commit deben escribirse en **español**.

## Reglas obligatorias

1. **TDD (test primero)**: no entra código de producción sin una prueba que lo haya pedido antes (rojo → verde → refactor).
2. **DDD y Arquitectura Hexagonal**:
   - Dependencias siempre hacia dentro: `interfaz`/`presentacion` → `aplicacion` → `dominio`.
   - `dominio/` (tanto en Rust como en TypeScript) tiene **cero** importaciones de frameworks, I/O, base de datos o procesos externos.
3. **SOLID y puertos estrechos**: toda integración externa (CLIs de agentes, SQLite, Git, sistema de ficheros) vive detrás de un puerto.
4. **Trinquete de cobertura**: la cobertura de líneas y ramas declarada en la configuración nunca puede bajar. El código nuevo de dominio y aplicación debe aspirar al 100%.
5. **Disciplina Open Source (cero fugas)**: nunca incluyas rutas locales absolutas de usuario, correos personales, nombres de repositorios privados ni credenciales en código, fixtures o documentación.

## Verificación antes de cada commit

Ejecuta siempre la puerta completa:

```bash
sh .puerta
```

Solo se aceptan cambios con la puerta en verde.
