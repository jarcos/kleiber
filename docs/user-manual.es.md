# Manual de usuario de Kleiber

Esta guía cubre la **versión 0.2.1** para macOS. Kleiber guarda los proyectos, las tareas, los hilos del Project Lead y los registros de sesión en tu Mac. Puedes organizar el trabajo sin usar un agente. Al iniciar uno, su herramienta de línea de comandos (CLI) puede enviar contenido del proyecto al proveedor y modificar archivos según los permisos que le concedas.

## Tu primera tarea

1. Si tu Mac tiene un chip de Apple, abre el archivo firmado `Kleiber_*_aarch64.dmg` de [Releases](https://github.com/jarcos/kleiber/releases) y arrastra Kleiber a Aplicaciones. Para compilarlo desde el código fuente, consulta la [guía de desarrollo](../README.md#quick-start). Instala Git para trabajar con repositorios, la CLI del agente que elijas para usar IA y `tmux` para las sesiones interactivas.
2. Abre **Settings & Subscriptions** con **⌘,**. En **Providers**, deja conectados solo los proveedores instalados y disponibles. Guarda los cambios, vuelve a abrir los ajustes y comprueba el inicio de sesión. Mantén **General → Default terminal permission mode** en **Ask** mientras te familiarizas con los valores predeterminados de la CLI.
3. Pulsa **+** junto a **Focus**. Elige **Local Folder**, busca un repositorio de prácticas de confianza con un archivo `.gate` que funcione, elige **Prioritized**, revisa el flujo de trabajo y conecta la carpeta. Pulsa **Open Workspace**. El asistente puede escribir archivos, como se explica en el capítulo siguiente.
4. Pídele trabajo directamente al **Project Lead** en el chat central (por ejemplo, «Corrige el ejemplo de instalación en README.md y ejecuta la verificación existente») para crear y lanzar al instante una terminal de subagente aislada. También puedes abrir la pestaña **Tasks** del inspector derecho, pulsar **+ Task**, elegir **Manual**, escribir «Corregir el ejemplo de instalación» con **Medium** y **Light** y pulsar **Create task**.
5. Pulsa cualquier tarjeta de subagente o abre la pestaña **Terminal** del inspector derecho para seguir y conversar directamente en su terminal tmux activa, o envía actualizaciones al hilo principal con **Sync to Lead**. Revisa los cambios antes de cerrar y pulsa **Run .gate**. Si la verificación se supera, la sesión se cierra, el resultado se registra en el hilo del Lead y la tarea pasa a **Done**. Si falla, queda abierta para corregirla.

Para probar Kleiber sin una CLI, crea un espacio desde **New Local → Non-Code Workspace**, añade a mano «Revisar el programa del curso» desde **+ Task** y prueba **Workspace tools → Export kanban.md**. Tras revisar el programa, pulsa **Mark Done**.

## Espacios de trabajo

Abre **New Project / Workspace** desde Focus o con **⌘K**. Elige el origen antes de editar el nombre y la ruta local sugeridos.

| Origen | Qué necesitas | Ejemplo |
|---|---|---|
| Clone Git Repo | Una URL remota y un destino nuevo o vacío. Git gestiona la autenticación. | Usa `https://github.com/jarcos/kleiber.git` o la dirección SSH `git@github.com:jarcos/kleiber.git`. Comprueba el nombre y la ruta sugeridos. |
| Local Folder | Una carpeta existente. Usa **Auto-detect (.git)** o indica Git Repository o Non-Code Workspace. | Conecta `~/Projects/atlas` sin volver a clonarlo. |
| New Local | Una carpeta nueva o vacía. Elige Git Repository para ejecutar `git init` o Non-Code Workspace para archivos sin Git. | Crea `~/Projects/field-notes` para tus notas de investigación. |

**General → Default Workspaces Folder** define la carpeta base sugerida. Si la dejas vacía, Kleiber la deduce de los proyectos registrados o usa `~/Projects`. Evita segmentos como `..` en la ruta. Para un destino que ya contiene archivos, elige **Local Folder**.

**Initial Phase** empieza en **Queue**. Solo los proyectos **Prioritized** ocupan plazas en Focus. Los de las fases **Active**, **Pilot**, **Clock** y **Queue** siguen accesibles en **parked workspaces**. Cambia la fase desde **Workspace → Focus Phase**. El límite inicial es de tres proyectos. En Settings → General puedes elegir entre uno y cinco. Si alcanzas el límite, cambia de fase otro proyecto antes de dar prioridad al nuevo. Aparcar un proyecto **no lo excluye de la automatización**.

### Flujo de trabajo y archivos del proyecto

En Git, elige **Trunk** para trabajar directamente en main o **External** para usar ramas por tarea y solicitudes de integración. **Auto** elige Trunk si no hay remoto o si el propietario coincide con tu usuario de GitHub CLI. Para los demás remotos, incluidos los de propiedad incierta, elige External. Si main está protegida en un repositorio de equipo, selecciona External expresamente. Estas indicaciones orientan al agente. Los permisos del repositorio siguen vigentes.

Sigue el progreso del asistente y revisa las tecnologías detectadas, los manifiestos, la rama, el comando de verificación y los archivos del proyecto. El asistente puede generar `MEMORY.md` y crea `KLEIBER.md` con el perfil del proyecto si falta. Conserva los archivos existentes. En proyectos Git externos añade `KLEIBER.md`, `MEMORY.md` y `.claude/skills/` a `.git/info/exclude`. Revisa los cambios antes de hacer un commit, en especial los demás archivos generados.

Edita **Project profile** entre los marcadores de [KLEIBER.md](./conventions/KLEIBER.md) para especificar el despliegue, el idioma y los archivos que los agentes deben dejar intactos. Para actualizar convenciones antiguas, abre **Settings → Conventions → Preview refresh**. Revisa cada resultado y usa **Refresh** para un proyecto o **Refresh all** para todos los desactualizados. La acción vuelve a leer los archivos, conserva el perfil y escribe los cambios de inmediato. Guarda una copia de las modificaciones fuera del perfil porque la plantilla sustituye ese texto. Kleiber omite los archivos que faltan, las versiones inválidas y los marcadores ambiguos. Respeta las versiones más recientes.

## Navegación

En la barra izquierda eliges el proyecto o una vista global. Dentro de un proyecto, la vista central aloja un único hilo vivo del **Project Lead** que lanza terminales de subagente directamente y muestra sus tarjetas de estado en línea. Un **Inspector** derecho plegable alterna entre **Tasks** (Active y Done), **Terminal** (sesión tmux integrada con envío bidireccional **Sync to Lead**) y **Memory** (`MEMORY.md` y `lead-thread.md`). La vista global **Ready Queue** conserva la lista clásica de tareas y el panel en tres columnas. Al abrir la aplicación, Kleiber da preferencia a un proyecto prioritario. La cifra de cada proyecto indica sus tareas abiertas. El punto ámbar señala una decisión pendiente, el azul indica actividad, el verde indica otras tareas abiertas y el gris indica que no hay tareas abiertas. Las decisiones tienen preferencia.

| Vista | Para qué sirve |
|---|---|
| Active | Revisa las tareas del proyecto en Awaiting Decision, In Progress, Verification, To Do y Backlog dentro de la pestaña **Tasks** del inspector derecho. |
| Done | Reúne las tareas terminadas del proyecto. Los seis estados aparecen como grupos y encabezados al exportar. No hay un tablero de seis columnas para arrastrar tarjetas. |
| Inbox | Centraliza en una sola bandeja las decisiones bloqueadas, verificaciones fallidas, pausas por cuota, preguntas de Autopilot y terminales que esperan respuesta de todos los proyectos. |
| Ready Queue | Muestra To Do e In Progress de todos los proyectos en la cola de tres paneles. Comprueba las dependencias, ya que también aparecen tareas que aún no se pueden iniciar. |
| Orchestrator & Insights | Permite ejecutar un lote limitado, revisar estadísticas y valorar propuestas. |
| Autopilot | Gestiona la programación continua de God Mode, la supervisión de sesiones manuales, las preguntas y los proyectos excluidos. El indicador de la barra lateral también abre esta vista. |

Con **⌘K** puedes buscar en títulos, subtítulos y etiquetas. Escribe parte de una ruta, un título, un modelo o un resumen de sesión y pulsa un resultado. Aparecen hasta 12. Los resultados **Start** seleccionan una tarea abierta para revisarla. Inicia el trabajo en el panel derecho. Los resultados de sesiones abren esa sesión exacta en la pestaña **Terminal**. Si es anterior, **Back to latest** vuelve al intento actual.

### Atajos de teclado

| Teclas | Acción |
|---|---|
| ⌘K · ⌘, · ⌘/ o ⌘? | Abren o cierran la paleta, los ajustes o la referencia de atajos, respectivamente. |
| ⌘1 a ⌘9 | Seleccionan una pestaña de terminal por su posición en el proyecto activo. |
| ⌘⇧[ o ⌘⇧] | Retroceden o avanzan entre las pestañas de forma circular. |
| ⌘T | Inicia la tarea seleccionada en el modo actual si está inactiva y en To Do, Backlog o In Progress. En los demás casos abre New Task cuando está disponible. Usa **+** para crear siempre una tarea. |
| ⌘W | Cierra un diálogo o descarta una pestaña finalizada. Una sesión activa sigue en ejecución. |
| ⌘B | Oculta o muestra toda la barra lateral durante la sesión de la aplicación. |
| Opción+↑ u Opción+↓ | Mueven la tarea que tiene el foco dentro de su grupo. |
| Esc | Cierra diálogos o cancela el arrastre de una tarea. Guarda los borradores antes de cerrar. |

Los atajos con Comando funcionan incluso con el foco en la terminal. Las combinaciones con Control siguen disponibles para la CLI. Pulsa el icono de la barra de menús de macOS o **Show Kleiber** para volver a la ventana. Desde ese menú también puedes activar o desactivar God Mode, detener todas sus sesiones o salir de Kleiber. Los menús de la aplicación incluyen información sobre Kleiber, edición, ocultación, tamaño de ventana y pantalla completa.

## Tareas

### Crear y refinar

**Manual** guarda una tarea en To Do con título obligatorio, descripción opcional, prioridad y complejidad. Los valores iniciales son Medium y Standard. La prioridad ordena el trabajo autónomo y la complejidad elige el nivel de modelo. Para una corrección de texto urgente y sencilla, elige High y Light. Para revisar un diseño con varias restricciones, prueba Standard o Deep. Usa la importación JSON para definir códigos de dependencias y comprobaciones por tarea.

**Ask Agent** abre una conversación para definir la tarea. Elige el proyecto y deja el proveedor en Auto o selecciona una CLI habilitada. Auto usa el nivel Light y la cuota disponible. Cada turno satisfactorio de definición o refinamiento se registra como una ejecución Light. Prueba «Define una exportación CSV con pruebas para resultados vacíos. Pregunta qué separador admitimos». Pulsa **Scope with Agent**. Un turno satisfactorio **ya guarda la tarea**. Revisa el estado, el proveedor, el resumen y las preguntas. Responde «Usa comas y conserva los campos entre comillas» con **Refine Task** para actualizar la misma tarjeta. **Close Session** la deja guardada. Si aparece **Start Implementing Now**, podrás iniciarla con los ajustes de ejecución actuales. Comprueba por separado el proveedor de ejecución y el que definió la tarea.

El agente usa la memoria del proyecto, la conversación actual y la tarea existente si la estás refinando. Un bloqueo puede dejarla en Awaiting Decision. Si la respuesta indica que el trabajo ha empezado, puede pasar a In Progress. Si la CLI devuelve texto sin estructura, revisa la tarea que Kleiber genera a partir de tu petición. Si al guardar manualmente en otro espacio sigues en la vista anterior, abre **Now** en el proyecto que elegiste.

### Adjuntar imágenes

En cualquiera de los dos modos, arrastra archivos al recuadro de imágenes o pulsa **Choose images…**. Para una tarea de diseño, adjunta `before.png` y `expected.webp` y describe la diferencia. Revisa las miniaturas y elimina los archivos incorrectos con **×**. Cada tarea admite hasta ocho imágenes PNG, JPEG, GIF o WebP de hasta 10 MiB cada una. Se rechazan archivos vacíos y duplicados con el mismo tamaño y nombre, sin distinguir mayúsculas ASCII.

Si falla una copia durante la creación manual, se revierten los cambios. Ask Agent comprueba los archivos antes de consultar al agente, incluye las rutas en la petición y adjunta las copias tras guardar. Si falla este último paso, la tarea se conserva. Corrige los archivos y vuelve a refinarla. Los adjuntos anteriores se mantienen. El panel derecho muestra miniaturas, nombres y tamaños y permite eliminar imágenes. Si el proveedor no puede leerlas, describe su contenido.

### Ordenar, pausar y eliminar

- Arrastra la tarea hasta la línea de inserción o selecciónala y usa Opción+↑/↓. Solo puedes cambiar el orden relativo dentro del mismo proyecto y estado. El orden se conserva y afecta a la exportación, pero no a la programación automática.
- Usa **Show full spec** para las descripciones largas y revisa **Depends on** cuando aparezca. Una dependencia pendiente impide iniciar, verificar o completar la tarea. Termina primero el requisito previo.
- Con el cuadro de instrucciones visible, pulsa **Pause / Block**, escribe «Elegir el delimitador del CSV» y envíalo. Encontrarás la tarea en **Decisions**. **Unblock & Ready** elimina el bloqueo y la devuelve a To Do sin iniciarla. Iniciarla directamente puede borrar el bloqueo, así que resuelve antes la decisión. Este control registra la consulta y deja los procesos de terminal en marcha. Si hay una solicitud de God Mode, responde desde el panel de la tarea con **Answer & Send** si la terminal sigue activa o **Answer & Re-queue** si la sesión ha terminado. La cola distingue **Blocked · Decision**, **Needs input · God Mode**, **Blocked · .gate red** y **Paused · Quota**. El contador Decisions incluye todas las tareas bloqueadas, mientras que el de God Mode refleja las solicitudes abiertas.
- **Delete task → Confirm delete** elimina la tarea, sus registros de sesión y las copias de los adjuntos. **Keep task** cancela la acción. No se puede borrar una tarea con una sesión en marcha. Los archivos de registro independientes, las exportaciones y los cambios del repositorio pueden permanecer.

## Importar y exportar

Selecciona el proyecto de destino, abre **Workspace → One-Shot Import**, elige el formato, introduce la ruta local y pulsa **Import**. El aviso indica cuántas tareas se han importado y cuántas se han omitido. Puedes usar cualquier nombre de archivo. Usa datos de confianza porque los comandos de verificación pueden ejecutarse en el espacio de trabajo.

### FEATURES.json

Guarda el ejemplo en `~/Projects/atlas/FEATURES.json` dentro de un proyecto de prácticas con verificación configurada.

```json
{
  "tasks": [
    {
      "id": "atlas-schema",
      "title": "Define the export columns",
      "why": "Readers need a stable CSV header.",
      "detail": "Document the header and add an empty-result test.",
      "priority": 1,
      "check": "sh .gate"
    },
    {
      "id": "atlas-export",
      "title": "Write the CSV exporter",
      "depends_on": ["atlas-schema"],
      "blocked_by": "Confirm the delimiter",
      "priority": 3,
      "done": false
    }
  ]
}
```

La primera tarea empieza en To Do. La segunda necesita una decisión y que la primera haya terminado. Desbloquearla solo resuelve la decisión.

| Campo | Comportamiento al importar |
|---|---|
| `tasks` | Lista obligatoria dentro de un objeto JSON. También funciona la clave antigua `tareas`. |
| `id`, `title` | Cadenas obligatorias. Usa códigos y títulos únicos y no vacíos. Kleiber antepone el ID del proyecto al identificador interno y conserva el código original. |
| `why`, `detail` | Textos opcionales que se unen con una línea en blanco para formar la descripción. La clave `description` por sí sola se ignora. |
| `priority` | Entero de 0 a 255. 1–2 equivale a High, 3–4 a Medium y el resto a Low. Si se omite, se usa Medium. La complejidad importada es Standard. |
| `check` | Comando de shell opcional que sustituye la detección de la verificación del proyecto. Omítelo para usar la predeterminada. |
| `depends_on` | Lista de códigos o ID de tareas previas. Usa tareas del mismo proyecto y evita ciclos, incluido el código de la propia tarea. Elige códigos específicos de cada proyecto para evitar conflictos entre proyectos. |
| `done`, `blocked_by` | El booleano true marca Done. En otro caso, un motivo de bloqueo con contenido marca Awaiting Decision. El resto de tareas pasa a To Do. |

También se admiten los nombres antiguos `titulo`, `porque`, `detalle`, `prioridad`, `depende_de`, `hecha` y `bloqueada_por`. Usa una sola variante por campo.

Para cargar los [hallazgos confirmados de la revisión original de la versión 0.1.26](./review-bugs.json), elige **FEATURES.json** en el proyecto Kleiber e introduce la ruta de tu copia, por ejemplo `~/Projects/kleiber/docs/review-bugs.json`. Se crearán tareas abiertas con `sh .gate` como comprobación. **Desactiva God Mode o excluye el proyecto antes de importar** si quieres revisar primero la cola. El archivo recoge casos confirmados en el código, reproducciones con datos de prueba y un error del entorno de pruebas de aquella revisión. Comprueba cada incidencia en el comportamiento actual antes de importarla, ya que las correcciones posteriores pueden haberla resuelto. Se excluyen comportamientos nativos sin verificar.

### Markdown Kanban

Guarda este contenido en `~/Projects/atlas/board.md` y selecciona **Markdown Kanban**.

```markdown
## To Do — High
- [ ] **Check the header**: compare it with the agreed column order
## Backlog
- [ ] Consider a second output format
## Done
- [x] Collect sample rows
```

Usa encabezados de nivel dos o superior y casillas con guion. Un título inicial en negrita separa la descripción. Las casillas marcadas prevalecen sobre la sección. Los encabezados In Progress, Verification, Awaiting Decision, Backlog y Done definen el estado. Backlog asigna prioridad Low, To Do sin calificativos restablece Medium y un encabezado con High asigna High. Los códigos siguen el orden de las casillas (`md-1`, `md-2`, …).

Ambos formatos omiten coincidencias por identificador interno, código externo o título sin distinguir mayúsculas dentro del proyecto, incluidos duplicados del mismo archivo. Volver a importar no actualiza las filas existentes. Reordenar o combinar listas Markdown puede reutilizar códigos. Para añadir tareas de forma periódica, usa identificadores JSON estables. Si la validación falla a mitad del proceso, comprueba qué filas se han guardado antes de reintentar.

**Export kanban.md** escribe en la raíz una instantánea de seis secciones con recuentos, casillas de estado, códigos, bloqueos y nombres de imágenes. SQLite sigue siendo la fuente de datos. Editar el archivo no actualiza las tareas y volver a importarlo no recupera todos los campos.

## Memoria y habilidades

Abre la pestaña **Memory** del inspector derecho (o pulsa **MEMORY.md** en la cabecera del proyecto o **Workspace tools**). Edita `MEMORY.md` y pulsa **Save**, o edita el hilo portable del Project Lead (`lead-thread.md`) y pulsa **Save thread**. Toda la memoria duradera y el hilo del Lead se guardan en archivos Markdown locales en lugar de quedar atrapados en el historial de un proveedor, de modo que cambiar de proveedor o hacer failover nunca pierde contexto. El contador avisa al superar las 80 líneas en `MEMORY.md`. El contexto incluye el texto incluso si rebasa esa cifra. Pon al principio los datos duraderos, por ejemplo «Las exportaciones usan UTF-8. Ejecutar sh .gate. Las decisiones sobre el esquema están en docs/export.md».

**Auto-fill from repo sustituye el contenido de inmediato** con datos del repositorio y las tareas actuales. Guarda antes una copia del texto personalizado. El asistente de alta sí conserva el archivo existente. Si falta, puedes ver una plantilla inicial hasta que la guardes.

**Sync SKILL.md** escribe cuatro guías en `.claude/skills/` y `.agent/skills/`, cada una en su carpeta. Revisa antes los cambios locales. Usa `kleiber-triage` para dividir el trabajo, `kleiber-start-task` para empezar, `kleiber-handoff` para resumir el avance y `kleiber-verify` para comprobar el resultado. Por ejemplo, revisa `.agent/skills/kleiber-verify/SKILL.md` antes de publicar una versión. **Migrate handoffs** traslada los informes de relevo antiguos al almacenamiento local, como se explica [más adelante](#reanudar-y-cambiar-de-proveedor).

## Proveedores y cuotas

Abre **Settings → Providers**. Las instalaciones nuevas incluyen perfiles de Claude Code y Antigravity. Pulsa **+ Connect Provider**, elige una plantilla, ponle un nombre reconocible e indica el ejecutable y, si procede, el directorio de configuración. Pulsa **Add Provider → Save Settings**. Vuelve a abrir los ajustes y pulsa **Re-check Status**. **Disconnect** desactiva un perfil, **Connect** lo reactiva y **Remove** lo elimina de la configuración. Conserva al menos un perfil. Guarda los cambios antes de comprobarlos.

| Adaptador disponible | Comprobación e inicio de sesión | Ejemplo |
|---|---|---|
| Claude Code | Comprueba `claude auth status`. **Sign in** ejecuta `claude auth login`. | Añade un segundo perfil con su propia carpeta `~/.claude-review`. El adaptador pasa `CLAUDE_CONFIG_DIR`. |
| Antigravity | Comprueba `agy usage --json`. Al iniciar sesión abre `agy`. | Indica la ruta del ejecutable si Finder no lo encuentra. El adaptador no usa el campo de directorio de configuración. |
| Codex CLI | Comprueba `codex --version`. Ready solo confirma que el ejecutable está disponible. **Sign in** ejecuta `codex login`. | El inicio de tareas, la definición de su alcance y **Sign in** usan el directorio seleccionado como `CODEX_HOME`. Por ejemplo, fija el directorio de configuración en `~/.codex-review`, guarda e inicia sesión en ese perfil. Si lo dejas vacío se usa el valor predeterminado de la CLI. |

Sigue las indicaciones oficiales de la CLI en la terminal integrada, abre el enlace de acceso si aparece y pulsa **Done & Re-check**. No escribas credenciales en las tareas. Si falta una CLI, instálala o corrige la ruta. La selección automática, Failover y God Mode omiten proveedores sin adaptador de ejecución. Puedes guardar perfiles de OpenRouter o API compatibles con OpenAI, ACP y Custom CLI, pero esta versión no puede ejecutarlos. Si eliges expresamente un proveedor incompatible, se devuelve un error.

### Consultar y ajustar la capacidad

**Live Quotas** muestra los porcentajes restantes en las ventanas de cinco horas y semanal, junto con los tiempos de reinicio disponibles. El botón de sincronización lateral y la consulta al arrancar obtienen el consumo real de los perfiles **agy** habilitados. Los demás adaptadores usan estimaciones locales o ajustes manuales. Si la consulta falla, pueden mantenerse datos antiguos. En **Providers**, introduce los porcentajes restantes y pulsa **Sync Quotas** en el perfil. El botón de reinicio lateral pone ambos valores locales al 100 %. Esto no renueva tu suscripción.

| Nivel | Tarea habitual | Esfuerzo | Coste estimado en puntos porcentuales, 5 h / semana |
|---|---|---|---|
| Light | Corregir una errata | Bajo | 3 / 1 |
| Standard | Añadir exportación CSV | Medio | 10 / 3 |
| Deep | Rediseñar un modelo de datos | Alto | 20 / 6 |

Kleiber toma el menor porcentaje restante y elige el perfil disponible con mayor capacidad. El umbral es la estimación **semanal** del nivel. Por ejemplo, con un 75 % en cinco horas y un 4 % semanal, queda un 4 % efectivo. Basta para Standard, pero no alcanza el 6 % de Deep. Una selección manual ordinaria también necesita cuota suficiente. Al detectar un límite de uso, la cuota local de cinco horas puede bajar a cero. El perfil determina el modelo de cada nivel. Consulta la estructura de `providers[].models` en [config.example.json](../config.example.json).

## Permisos

**Settings → General → Default terminal permission mode** afecta a las nuevas terminales de agentes en Conductor, incluidas las que se reanudan. Las terminales ya abiertas, el inicio de sesión, la definición de tareas y las ejecuciones desatendidas conservan su propio comportamiento. Guarda los ajustes antes de empezar.

| Modo | Claude Code y agy | Codex |
|---|---|---|
| Ask (predeterminado) | Sin opciones adicionales. Comprueba los valores de cada CLI, especialmente el ajuste Auto de agy. | Usa la configuración de la CLI. |
| Auto | Solicita el modo automático de la CLI. | Solicita un entorno aislado con escritura en el espacio de trabajo y aprobación bajo petición. |
| Skip | Omite las solicitudes de permiso. | **Omite las aprobaciones y el aislamiento de la ejecución.** |

Por ejemplo, selecciona Ask antes de revisar un repositorio recién clonado y comprueba los permisos efectivos de la CLI. Skip permite ejecutar comandos y modificar archivos sin confirmación. El ajuste también se aplica a las terminales que inicia el Project Lead.

## Inicio y contexto

Selecciona una tarea y elige **Conductor** para conversar en directo u **Orchestrator** para una ejecución sin interacción. Cuando hay un plan, el panel derecho muestra el proveedor recomendado, el modelo y una estimación del contexto. Antes del primer inicio, consulta **Command preview**. En un proyecto, el selector de modo está en la pestaña **Terminal**. La lista de tareas identifica las sesiones registradas de Codex con la etiqueta CODEX. Elige **Auto** o selecciona un proveedor en el cuadro de instrucciones. Revisa el proveedor, las capacidades y el texto sin enviar al cambiar de tarea.

- Pulsa **Start Agent** o **Run Autonomous** según el modo. Para incluir una instrucción concreta, escríbela en **Guide Conductor** y envíala con la flecha o Intro. Por ejemplo, «Conserva la API JSON actual». El trabajo comienza en cuanto lo envías. Durante una sesión interactiva, escribe directamente en la terminal.
- Una sesión nueva recibe la tarea, prioridad, nivel, verificación, indicación de leer `AGENTS.md` si existe, memoria L0, nombres de MCP seleccionados, rutas de imágenes, último informe de relevo disponible y notas del operador. **0 chat history** indica un inicio sin historial. Resume puede recuperar una conversación de la CLI.
- **General → Enable rtk** añade instrucciones para usar la CLI opcional Rust Token Killer con comandos de salida extensa. Instálala por separado. El indicador refleja una preferencia y no mide la compresión ni garantiza que se haya utilizado.
- Una ejecución individual con **Run Autonomous** espera a la CLI y recoge su salida. Claude y agy usan un flujo JSON y Codex ejecuta en modo JSON con escritura limitada al espacio de trabajo. Cuando termine, revisa el resumen y las entradas recientes y ejecuta la verificación. Usa un lote o God Mode para automatizar las comprobaciones. Con God Mode activo, también puede verificarse automáticamente una sesión manual inactiva de Conductor de un proyecto incluido.

### Seleccionar herramientas MCP

Los servidores MCP proporcionan herramientas al agente. Si ninguna entrada del catálogo coincide, Kleiber no selecciona ninguna. Abre el botón MCP del cuadro de instrucciones e introduce capacidades separadas por comas, como `design, browser`. Pasa el puntero sobre el recuento MCP del panel derecho para ver los nombres seleccionados. Borra el campo al terminar. El cuadro muestra las peticiones y el proyecto puede tener selecciones automáticas.

Gestiona el catálogo en **Settings → MCP servers**. Los cambios se guardan al momento y se aplican a las sesiones nuevas. También puedes editar `mcpCatalog` en `~/.kleiber/config.json` con Kleiber cerrado. Esta entrada de ejemplo usa un servidor stdio que debes sustituir por el tuyo.

```json
{
  "name": "atlas-tracker",
  "projects": ["Atlas"],
  "command": "~/.local/bin/tracker-mcp",
  "args": ["--stdio"],
  "env_file": "~/.config/atlas/tracker.env",
  "estimated_schema_tokens": 4000
}
```

Una lista de proyectos con contenido selecciona el servidor automáticamente por nombre o ID e ignora mayúsculas y espacios en los extremos. Pedir la capacidad desde otro proyecto no permite activarlo. Para usarlo bajo demanda, omite `projects` y añade `"capabilities": ["tracker"]`. Los lotes, God Mode y el relevo manual se inician sin las capacidades pedidas en el cuadro de instrucciones. Se siguen aplicando las coincidencias por proyecto. El ahorro suma el tamaño estimado de los esquemas omitidos.

**Cada CLI aplica la selección de forma distinta.** Claude recibe una configuración estricta vacía si no se selecciona nada, o definiciones estrictas de las entradas ejecutables elegidas. Si la selección solo contiene metadatos sin comandos, no se activa la configuración estricta. Codex desactiva todos los servidores configurados que la tarea no haya seleccionado y añade los ejecutables elegidos; no cubre los servidores que aportan los plugins de Codex. agy no permite cambiarlos por sesión, así que siempre carga los servidores activos en su propia configuración. Guarda los secretos en un archivo de entorno con permisos restringidos fuera de Git. La [guía del catálogo MCP](./mcp-catalog.md) explica los alias, la validación, la carga del entorno y los comandos de registro.

## Terminal

Conductor ejecuta una CLI real en una sesión persistente de tmux dentro de la pestaña **Terminal** del inspector derecho (usa **Expand** / **Narrow** para ajustar su anchura). Al cambiar de tarea, se desconecta la vista integrada. Vuelve a la tarea para reconectar mientras tmux siga activo, incluso después de reiniciar la aplicación. Puedes conversar directamente en cualquier terminal de subagente y enviar notas de progreso al hilo principal con **Sync to Lead**; los resultados de `.gate` y **Mark Done** también se comunican automáticamente. Las pestañas muestran tarea, proveedor y modelo. **Input** indica que se ha detectado una posible petición de respuesta. Pasa el puntero para ver detalles. **Exited** identifica una sesión finalizada. Las consultas en segundo plano pueden generar notificaciones de escritorio. Comprueba la terminal para saber qué necesita la CLI.

| Acción | Cómo hacerlo |
|---|---|
| Escribir varias líneas | Usa Mayús+Intro para insertar una línea en las CLI compatibles e Intro para enviar. Ctrl+C sigue llegando a la CLI. |
| Copiar la salida | Arrastra para copiar mediante tmux cuando esté disponible. Para una selección nativa, mantén Opción mientras arrastras y pulsa ⌘C. Sin selección, ⌘C deja el proceso en marcha. El envío al portapapeles admite escrituras UTF-8 de tamaño limitado mediante OSC 52. |
| Indicar un archivo | Arrastra uno o varios archivos o imágenes a la terminal. Se pegarán las rutas con caracteres escapados y separadas por espacios en la posición del cursor. Revísalas antes de enviar. Para conservar copias, usa el recuadro de imágenes de New Task. Consulta [cómo arrastrar archivos](./terminal-file-drop.md). |
| Abrir un enlace | Pulsa una dirección web detectada en la salida de la terminal para abrirla externamente. |
| Trabajar fuera de Kleiber | Pulsa **Open External** o el botón de la terminal elegida en una sesión tmux activa. **General → External Terminal App** admite iTerm2, Ghostty, Warp y Terminal de macOS. Auto los busca en ese orden. |

Cuando un agente sale, Kleiber comprueba si la sesión tmux ha desaparecido o su panel ha terminado y puede mostrar la última línea. El fin de la sesión y la finalización de la tarea son estados distintos. El panel derecho carga hasta 100 entradas recientes de la última sesión. Los registros interactivos pueden contener solo eventos de sesión. Cuando hay salida estructurada de Orchestrator, el panel presenta los mensajes del agente y filas de comandos desplegables con los códigos de salida y la salida capturada cuando está disponible. Pulsa **Raw JSON** para ver las entradas originales y **Formatted** para volver. Por ejemplo, despliega un comando de pruebas fallido y lee su salida antes de repetirlo. Guarda las decisiones importantes en la memoria.

## Reanudar y cambiar de proveedor

| Objetivo | Acción y resultado |
|---|---|
| Empezar de cero | Usa **Start Agent**. El nuevo contexto puede incluir el último informe de relevo guardado. |
| Continuar tras salir | En una tarea abierta con una sesión terminada, elige Conductor. Si quieres, escribe «Continúa con las pruebas» sin enviarlo y pulsa **Resume**. Con Auto se mantiene el proveedor anterior si sigue habilitado, incluso con cuota cero. Claude y agy solicitan continuar y Codex pide la última conversación. |
| Cambiar de proveedor tras salir | Elige otro proveedor habilitado y pulsa **Resume**. El cambio inicia una sesión nueva con las comprobaciones normales de cuota. |
| Transferir trabajo en curso | Pulsa **Failover** durante una sesión activa, o **↻ Failover Lead** en la cabecera del Project Lead. En tareas, Kleiber busca otro proveedor, guarda un informe de relevo, pone a cero la cuota local de cinco horas del anterior e inicia una sesión nueva. En el Project Lead, cambia de proveedor al instante apoyándose en `MEMORY.md` y `lead-thread.md` locales (y también hace failover automático si el Lead alcanza un límite de cuota). |

La continuación depende de la conversación guardada por la CLI en ese directorio. Si Claude no tiene una transcripción guardada, Kleiber registra que empieza de cero. Revisa el contexto si varias tareas usaron la misma carpeta. Si no hay alternativa válida, recupera capacidad o conecta otro proveedor ejecutable. La selección comprueba la cuota y la disponibilidad de un adaptador antes de modificar la sesión anterior, guardar el informe o persistir cambios de cuota. Si el relevo falla al arrancar después de seleccionar un proveedor, revisa el informe y la cuota antes de repetirlo.

El relevo manual recoge un fragmento acotado de la terminal o del registro, el estado de Git y estadísticas de cambios si existen, y una nota reciente del operador. Aplica filtros para ocultar datos sensibles. Trata el resultado como privado. Los archivos se guardan en `~/.kleiber/handoffs/<project-id>/<task-id>-<reason>-<timestamp>.md`. Si el informe es largo se incluye la ruta. Los informes antiguos de `docs/handoffs/` siguen disponibles como alternativa hasta que los traslades con **Workspace → Migrate handoffs**.

## Trabajo en paralelo

Kleiber admite una sesión en ejecución por tarea. Por ejemplo, puedes iniciar una tarea de pruebas mientras otra prepara la documentación. En proyectos Git, Kleiber intenta aislar el trabajo simultáneo en un árbol de trabajo (worktree) en `~/.kleiber/worktrees/<project-id>/<task-id>`, con la rama `kleiber/<task-id>`. Los subagentes nuevos que lanza el Project Lead reciben su propio árbol aunque no haya nada más en marcha; una tarea que ya empezaste en el árbol principal continúa allí. Resume y Failover intentan volver al mismo árbol. El panel muestra `worktree · kleiber/<task-id>` cuando la sesión tiene un árbol aislado. Pasa el puntero sobre la etiqueta para ver su ruta. Comprueba el directorio y la rama antes de editar. Los cambios sin confirmar en otro árbol pueden no estar disponibles.

Sin aislamiento, dos sesiones de Conductor pueden compartir el mismo árbol. Presta atención al aviso y reparte los archivos entre los agentes. Orchestrator necesita acceso exclusivo a un espacio compartido. Si no se puede crear el árbol de trabajo, se aplican las mismas reglas de uso compartido.

Ejecuta las verificaciones en el árbol de trabajo y haz los commits en su rama según el [flujo del proyecto](./conventions/KLEIBER.md). Durante la limpieza se conservan los árboles con tareas abiertas o cambios sin confirmar. Los árboles limpios sin commits nuevos pueden eliminarse junto con sus ramas. Si hay commits, Kleiber intenta integrar la rama localmente mediante avance rápido. Si no es posible, conserva la rama para la integración manual. Revisa `git worktree list` y `git branch --list 'kleiber/*'` antes de dar por hecho que los cambios llegaron a la copia principal. Una integración local no publica en el remoto.

Cuando **Mark Done**, **Run .gate** o un lote liberan un árbol de trabajo, un aviso informa del resultado y permanece hasta que lo descartas. Si se conserva el árbol o la rama, el aviso indica ambos para que puedas terminar el relevo a mano. Por ejemplo, confirma o descarta los cambios pendientes en la ruta indicada y después integra `kleiber/<task-id>`.

## Verificación

Tiene preferencia el comando específico de la tarea. Si falta, Kleiber busca `.gate` en la raíz y después el archivo antiguo `.puerta`. Un único comando se ejecuta directamente en el intérprete. Si el archivo empieza por una línea de intérprete o tiene varios comandos, se ejecuta entero con `sh`. Usa una comprobación sin interacción que falle si falla algún paso esencial. En un proyecto pequeño con scripts de prueba y compilación podrías usar este archivo `.gate`.

```sh
#!/bin/sh
set -e
pnpm test
pnpm run build
```

**Run .gate** actúa sobre la sesión seleccionada en su espacio o árbol de trabajo. Espera a que el agente termine de editar. Revisa el comando, el resultado y las últimas 15 líneas de salida. Un código de salida cero indica éxito. Si la verificación manual falla, la tarea pasa a Verification y la sesión interactiva activa sigue disponible. Por ejemplo, pide que se corrija la prueba fallida del CSV y repite la verificación. Si se supera, se cierra la terminal activa y normalmente se añade un hito a `MEMORY.md`. Al verificar en un árbol de trabajo aislado se omite esa anotación automática.

| Acción | Quién verifica | Si no hay comprobación |
|---|---|---|
| Mark Done | Aceptas el trabajo directamente sin ejecutar la verificación. También se cierran las sesiones tmux activas de la tarea. | La tarea se cierra. |
| Start Agent o Run Autonomous individual | Tú pulsas **Run .gate** después del inicio. La salida de la CLI por sí sola no cierra la tarea. | Al pulsar **Run .gate**, se puede cerrar sin verificar. |
| Run Autonomous Batch | Kleiber verifica únicamente las sesiones completadas. | La tarea puede cerrarse y aparecer en verde aunque no haya verificación. |
| God Mode | Kleiber verifica automáticamente. El cierre automático requiere una comprobación satisfactoria en un repositorio Git. | El trabajo pasa a Verification para revisión humana. Los proyectos sin código también requieren revisión tras una comprobación satisfactoria. |

**Comprueba el resultado real y la salida.** Las etiquetas de Done pueden indicar éxito en tareas cerradas manualmente o importadas. Las [convenciones del proyecto](./conventions/KLEIBER.md) piden revisión si no hay verificación. Añade una comprobación útil antes de automatizar y revisa los resultados sin verificar, especialmente tras un fallo del agente o al alcanzar un límite de uso.

## Ejecución por lotes

Elige **Orchestrator & Insights** para una ejecución limitada. Por ejemplo, selecciona Atlas, fija **Max tasks** en **2** y pulsa **Run Autonomous Batch**. Revisa cuántas tareas se han intentado, cerrado o derivado a revisión y consulta el resultado y los intentos de cada una.

- Puedes elegir de 1 a 5 tareas, con 2 como valor inicial. Si quieres limitarte a un proyecto, selecciónalo expresamente. **All focused & eligible workspaces** puede incluir proyectos aparcados. Los proyectos en Focus tienen preferencia y después se ordena por prioridad e ID de tarea.
- Al empezar, el lote selecciona tareas To Do sin bloqueo y con las dependencias completadas dentro de su propio proyecto. Las que queden disponibles después pueden necesitar otro lote. Las tareas se ejecutan en serie con selección automática de proveedor.
- Se permiten **dos intentos en total** por tarea, incluidas las sesiones fallidas o que alcancen el límite de uso. Si se repite el fallo, se registra el motivo y la tarea pasa a **Decisions**. Resuélvelo y usa **Unblock & Ready** para volver a intentarlo. Un error de inicio puede interrumpir el lote. Si un inicio posterior falla, el informe conserva los resultados anteriores y muestra por qué se detuvo.
- Comprueba cada resultado antes de dar por válido el resumen. Las sesiones fallidas o que alcanzan el límite de uso omiten la verificación y no pueden cerrar la tarea en ese intento. El informe muestra el resultado de la comprobación si se ejecutó, o el estado de la sesión cuando no se verificó. Por ejemplo, si el primer proveedor agota su cuota, el siguiente intento puede usar otro perfil disponible. Una sesión completada sin comprobación puede seguir contando como cerrada. Las exclusiones de proyectos y Stop All de God Mode corresponden al programador continuo.

## God Mode

Utilízalo para trabajar sin supervisión de forma continua mientras Kleiber está abierto. Al iniciar la aplicación siempre está **desactivado**.

1. Abre **God Mode** desde la barra lateral o la paleta. En **Projects**, marca **Exclude from God Mode** para cada espacio que deba seguir siendo manual. Si hay más de cuatro proyectos excluidos, **Show excluded** despliega la lista y **Hide excluded** la contrae. Revisa **Queued**, incluidos los proyectos aparcados, y comprueba la verificación y los permisos de cada proyecto.
2. Elige entre 1 y 8 en **Concurrent sessions**. El valor inicial es 2. Las sesiones manuales que están trabajando cuentan para este límite. Las que esperan una respuesta o están inactivas en un prompt reconocido liberan una plaza y conservan la terminal abierta. God Mode ejecuta como máximo una tarea propia por proyecto a la vez. Para probarlo, incluye un solo proyecto de confianza y fija el límite en 1.
3. Pulsa **Turn God Mode On**. El programador busca periódicamente tareas To Do desbloqueadas y con las dependencias terminadas dentro de su propio proyecto. Da preferencia a la prioridad más alta, reparte el trabajo entre proyectos y después favorece las tareas más antiguas. El orden manual no influye.
4. Observa **Running** y el indicador lateral. Las filas muestran el tiempo transcurrido y la última actividad cuando está disponible. Pulsa **Live log** para consultar las entradas recientes en formato legible, **Refresh** para actualizarlas y **Close** para cerrar el panel. **Open session log** lleva a la tarea. Pasa el puntero sobre el enlace para ver la ruta del registro si está disponible. Los límites de uso pueden provocar un cambio automático de proveedor. Si no queda cuota suficiente, puede pausarse la programación y una tarea interrumpida puede necesitar tu intervención. Revisa la capacidad y la lista de espera. Cuando se recupere la cuota, pulsa **Re-queue all exhausted** para resolver todas las solicitudes abiertas por agotamiento de proveedores y devolver las tareas a la cola.
5. En **Needs input**, lee el motivo y la pregunta. Por ejemplo, el agente puede emitir `KLEIBER_NEEDS_INPUT: ¿Qué delimitador debo usar?`. Escribe «Usa comas. Pon entre comillas los campos que contengan comas» y pulsa **Answer & Re-queue**. El siguiente contexto de God Mode incluirá la respuesta. Si la tarea tiene una terminal de Conductor activa, pulsa **Answer & Send** para enviar la respuesta directamente y devolver la tarea a In Progress. También puedes responder desde el panel de la tarea. Filtra solicitudes con **All**, **Decisions**, **Gate failed** o **Quota**, despliega las preguntas largas con **Expand error** y pulsa el título para abrir la tarea. **Mark Done** acepta el trabajo directamente y resuelve las solicitudes abiertas. Si aparece `KLEIBER_NEEDS_CREDENTIAL:`, configura la credencial fuera de Kleiber y confirma su disponibilidad sin escribir el valor secreto.
6. Tras dos intentos fallidos de inicio o verificación, espera una consulta. Si falta la verificación o se trata de un proyecto sin código, inspecciona el resultado en **Now** dentro de su proyecto y decide si quieres dar la tarea por terminada o continuar.

### Supervisar sesiones manuales

Con God Mode activo, la supervisión también revisa las terminales de Conductor en ejecución de los proyectos incluidos. Reconoce trabajo activo, preguntas y prompts inactivos de Claude, agy y Codex, incluida actividad de comandos en segundo plano. La clasificación se deduce de la salida del panel. Tras al menos 30 segundos desde el inicio de la sesión, un prompt inactivo con salida del agente y sin preguntas pendientes puede activar la verificación. Una comprobación verde en un repositorio Git cierra la tarea y la terminal. Si falla, conserva la terminal y crea una solicitud en **Needs input**. Si falta la comprobación o el proyecto no es de código, requiere revisión humana. Si el agente retoma el trabajo directamente en la terminal, la supervisión resuelve el bloqueo pendiente. Los proyectos excluidos no se supervisan automáticamente.

En **Manual sessions**, consulta **Working**, **Needs input** e **Idle at prompt**, junto con **uses slot** o **idle · free**. Pulsa la tarea u **Open** para volver a la terminal, **Run .gate** para verificar manualmente o **Mark Done** para aceptar el resultado. **Suspend** cierra esa terminal pero deja la tarea abierta para **Resume**. **Suspend all idle** hace lo mismo con todas las sesiones manuales que aparecen sin ocupar plaza, incluidas las que esperan una respuesta. Por ejemplo, suspende dos sesiones en espera o inactivas después de dejar anotadas tus instrucciones y continúa más tarde con Resume. Una tarea suspendida ya no tiene terminal activa que pueda recibir una respuesta.

**Turn God Mode Off** evita que se inicien tareas nuevas y desactiva la supervisión automática de las manuales y deja terminar las que están en marcha. **Stop All** desactiva la programación y solicita detener las sesiones de God Mode, sin afectar a las manuales. Revisa los archivos modificados y las tareas devueltas a la cola. Ambos controles están en la paleta y en la barra de menús. Al reiniciar la aplicación, las sesiones autónomas interrumpidas se marcan como fallidas y las tareas afectadas pueden volver a To Do. Revisa la cola antes de volver a activar el modo.

## Métricas y avisos

**Orchestrator & Insights** muestra las ejecuciones registradas, el porcentaje de éxito al primer intento, el ahorro estimado de tokens MCP y los resultados por proveedor, modelo y nivel con las duraciones medias. Las verificaciones manuales, las de lotes y las de God Mode alimentan la telemetría local. Interpreta con cautela la cifra del primer intento. Solo cuenta como éxito si la verificación se ejecutó de verdad y ninguna ejecución previa de la misma tarea la había fallado. Los proyectos sin verificación quedan fuera. Los registros de la versión 0.2.0 y anteriores seguían una regla más laxa.

**Analyze Telemetry** busca patrones por proyecto. Dos fallos en Light o Standard pueden motivar una propuesta de subir de nivel. Dos ejecuciones Deep satisfactorias de 120 segundos o menos pueden sugerir un nivel inferior. Un motivo de fallo repetido puede originar una regla de memoria. Lee la justificación y la propuesta antes de elegir **Approve** o **Dismiss**. Aprobar una regla de memoria añade una línea `[Rule]` a `MEMORY.md` del proyecto. Aprobar una recomendación de nivel registra la decisión. Aplica tú el nivel sugerido en las tareas futuras. Por ejemplo, elige Standard para documentación rutinaria tras revisar los datos que justifican bajar de nivel.

Para recibir avisos en el móvil, suscribe tu cliente a un tema del servidor ntfy que elijas. En **Settings → General**, indica la misma URL de servidor y el mismo tema y pulsa **Save Settings**. El servidor predeterminado es `https://ntfy.sh`. Deja el tema vacío para desactivar los envíos. Un lote con tareas puede enviar un resumen. God Mode puede enviar al escritorio y a ntfy avisos de revisión y consultas con títulos y preguntas. Elige un destino privado adecuado para ese contenido. Comprueba la recepción en el dispositivo. Para los avisos de escritorio, permite las notificaciones de Kleiber en macOS.

## Personalización y actualizaciones

- **Settings → Appearance** guarda los cambios al instante. Elige System, Light o Dark, un color de acento predefinido o personalizado, una fuente instalada y el tamaño del texto. Ajusta por separado la fuente, el tamaño, el interlineado y los colores de la terminal. Prueba **Show all fonts**, compara `0O` y `1lI` en la vista previa y usa **Reset to defaults** para recuperar los ajustes iniciales. Las terminales activas se actualizan en directo.
- Contrae la barra de proyectos o la columna de agentes para dejar una tira de iconos. Pulsa las iniciales para navegar o el botón de expansión para recuperar el panel completo. Arrastra un separador o haz doble clic para restablecerlo. Si tiene el foco, usa las flechas izquierda y derecha para moverlo 16 píxeles, Mayús para pasos de 64 e Inicio o Fin para los extremos. La barra de proyectos mide de 180 a 420 píxeles (248 inicialmente) y la de agentes de 240 a 560 (320 inicialmente). Contraídas miden 56 píxeles. Se conservan el ancho y el estado. Busca **Reset Column Widths** en la paleta para restablecer ambos anchos.
- Kleiber busca actualizaciones al arrancar. Para repetir la consulta, abre **Settings → Updates → Check for Updates**. Si hay una actualización, guarda tu trabajo y termina las sesiones desatendidas antes de pulsar **Download & Restart** o **Update to** en la barra lateral. El actualizador firmado instala la versión y reinicia la aplicación. Sin conexión, comprueba la versión instalada en la barra lateral. El panel Updates puede mostrar un número de versión incorrecto.

## Solución de problemas

| Síntoma | Qué comprobar |
|---|---|
| No aparece la vista previa de inicio | Revisa el proveedor, el ejecutable, los perfiles activos y la cuota. Quita cualquier selección incompatible. Si el plan falla, puede quedar visible el mensaje de preparación. |
| No encuentras una tarea | Abre el proyecto de destino, expande los espacios aparcados y revisa Now y Done. Comprueba el número de tareas omitidas al importar, los ID y los títulos. |
| «Project folder … does not exist» | La carpeta se movió, cambió de nombre o se borró. Devuélvela a su sitio o añade de nuevo el proyecto desde su ubicación actual. Kleiber nunca la vuelve a crear ni inicia un agente sin ella. |
| Una tarea en cola no se inicia | Revisa las dependencias de su propio proyecto, decisiones pendientes, sesiones activas y disponibilidad de árboles de trabajo. La selección autónoma resuelve los códigos de dependencia y los ID de tareas dentro del propio proyecto. |
| Una terminal no reconecta | Lee el último resumen. Si el panel terminó, elige Resume o Start Agent. Si ves caracteres incorrectos, inicia un panel nuevo para que se aplique el ajuste de UTF-8. |
| La verificación se superó pero faltan cambios | Revisa el comando ejecutado, la rama, el árbol de trabajo y el historial de commits. Antes de repetir, busca ramas conservadas y cambios sin confirmar. |

### Dónde se guardan tus datos

Por defecto, `~/.kleiber/config.json` contiene las preferencias y los ajustes de proveedores. Un valor personalizado en `dataDir` cambia la raíz de datos al arrancar. Haz una copia de seguridad antes de modificarlo. Si la configuración no es válida, se pueden recuperar los valores predeterminados. Trabaja sobre una copia de la [configuración de ejemplo](../config.example.json) e incorpora solo los campos que necesites. Registra los espacios con el asistente.

| Ubicación predeterminada | Contenido |
|---|---|
| `~/.kleiber/kleiber.db` | Base SQLite con proyectos, tareas, orden, sesiones, cuotas, telemetría, propuestas, exclusiones y consultas |
| `~/.kleiber/logs/` | Registros JSONL de sesión a los que se añaden entradas y decisiones del programador en `god-mode.jsonl` |
| `~/.kleiber/attachments/`, `~/.kleiber/handoffs/` | Copias de imágenes de las tareas e informes de relevo en Markdown |
| `~/.kleiber/projects/<id>/lead-thread.md` | Hilo de conversación y resumen del Project Lead en Markdown local independiente del proveedor |
| `~/.kleiber/worktrees/`, `~/.kleiber/tmp-mcp/` | Árboles Git aislados y configuración MCP generada |
| Raíz del espacio de trabajo | Convenciones del proyecto, memoria compartida, tablero exportado opcional y directorios de habilidades sincronizados |

Mantén fuera de Git las rutas privadas, los registros de sesión y la configuración local. Antes de compartir una exportación o registro, revisa el texto de las tareas, nombres de archivo, salida de herramientas y notas del operador. Las llamadas a proveedores, clonaciones remotas, consultas de actualizaciones, herramientas configuradas y avisos opcionales de ntfy pueden usar servicios externos.

### Referencias de implementación

Este manual describe los [controles de escritorio](../src/presentation/App.tsx), el [espacio de trabajo conversacional](../src/presentation/ProjectWorkspace.tsx), las [vistas de tareas](../src/domain/conductorStage.ts), los [importadores](../src-tauri/src/infrastructure/importers), los [adaptadores de CLI](../src-tauri/src/infrastructure/agents), la [orquestación del Project Lead](../src-tauri/src/application/lead.rs), el [flujo de sesiones](../src-tauri/src/application/sessions.rs), la [verificación](../src-tauri/src/application/verification.rs), la [ejecución por lotes](../src-tauri/src/application/orchestrator.rs) y [God Mode](../src-tauri/src/application/god_mode.rs). El [archivo de incidencias](./review-bugs.json) distingue los casos reproducidos con datos de prueba de los confirmados al inspeccionar el código. El portapapeles nativo, el arrastre de archivos, el acceso a terceros, las notificaciones y la instalación firmada dependen de la configuración local. En esta revisión no se probaron en la aplicación empaquetada.
