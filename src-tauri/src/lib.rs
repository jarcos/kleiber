pub mod aplicacion;
pub mod dominio;
pub mod infraestructura;
pub mod interfaz;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn ejecutar() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            interfaz::comandos::obtener_salud,
            interfaz::comandos::recomendar_enrutamiento
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicacion Kleiber");
}
