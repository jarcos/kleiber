use crate::aplicacion::estado_sistema::{
    obtener_resumen_salud, recomendar_modelo_para_tarea, ResumenSalud,
};
use crate::dominio::enrutamiento::{EstadoCuota, NivelComplejidad, RecomendacionModelo};

#[tauri::command]
pub fn obtener_salud() -> ResumenSalud {
    obtener_resumen_salud()
}

#[tauri::command]
pub fn recomendar_enrutamiento(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
) -> Result<RecomendacionModelo, String> {
    recomendar_modelo_para_tarea(complejidad, cuota).map_err(|e| e.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::dominio::enrutamiento::ProveedorAgente;

    #[test]
    fn comando_salud_devuelve_kleiber() {
        let salud = obtener_salud();
        assert_eq!(salud.aplicacion, "Kleiber");
    }

    #[test]
    fn comando_enrutamiento_propaga_recomendacion_y_error() {
        let ok = recomendar_enrutamiento(
            NivelComplejidad::Ligera,
            EstadoCuota {
                claude_disponible_pct: 50,
                antigravity_disponible_pct: 50,
            },
        )
        .unwrap();
        assert_eq!(ok.proveedor, ProveedorAgente::Antigravity);

        let err = recomendar_enrutamiento(
            NivelComplejidad::Ligera,
            EstadoCuota {
                claude_disponible_pct: 0,
                antigravity_disponible_pct: 0,
            },
        );
        assert!(err.is_err());
    }
}
