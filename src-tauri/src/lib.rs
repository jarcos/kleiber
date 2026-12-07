pub mod aplicacion;
pub mod dominio;
pub mod infraestructura;
pub mod interfaz;

use crate::infraestructura::configuracion::ConfiguracionLocal;
use crate::interfaz::comandos::EstadoAplicacion;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn ejecutar() {
    let configuracion = ConfiguracionLocal::cargar_o_defecto();
    let estado = EstadoAplicacion::desde_configuracion(&configuracion)
        .expect("error al inicializar la base de datos local de Kleiber");

    tauri::Builder::default()
        .manage(estado)
        .invoke_handler(tauri::generate_handler![
            interfaz::comandos::obtener_salud,
            interfaz::comandos::recomendar_enrutamiento,
            interfaz::comandos::cmd_listar_proyectos,
            interfaz::comandos::cmd_registrar_proyecto,
            interfaz::comandos::cmd_cambiar_fase_proyecto,
            interfaz::comandos::cmd_listar_tareas,
            interfaz::comandos::cmd_crear_tarea,
            interfaz::comandos::cmd_mover_tarea,
            interfaz::comandos::cmd_bloquear_tarea,
            interfaz::comandos::cmd_desbloquear_tarea,
            interfaz::comandos::cmd_importar_tareas,
            interfaz::comandos::cmd_leer_memoria,
            interfaz::comandos::cmd_guardar_memoria,
            interfaz::comandos::cmd_exportar_kanban,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicacion Kleiber");
}
