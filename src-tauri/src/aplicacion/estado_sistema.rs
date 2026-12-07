use serde::{Deserialize, Serialize};

use crate::dominio::enrutamiento::{
    ErrorEnrutamiento, EstadoCuota, NivelComplejidad, PoliticaEnrutamiento, ProveedorAgente,
    RecomendacionModelo,
};

/// Estado operativo inicial expuesto por el nucleo de Kleiber.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenSalud {
    pub aplicacion: String,
    pub version: String,
    pub proveedores_soportados: Vec<ProveedorAgente>,
    pub modo_open_source: bool,
}

pub fn obtener_resumen_salud() -> ResumenSalud {
    ResumenSalud {
        aplicacion: "Kleiber".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        proveedores_soportados: vec![ProveedorAgente::ClaudePro, ProveedorAgente::Antigravity],
        modo_open_source: true,
    }
}

pub fn recomendar_modelo_para_tarea(
    complejidad: NivelComplejidad,
    cuota: EstadoCuota,
) -> Result<RecomendacionModelo, ErrorEnrutamiento> {
    PoliticaEnrutamiento::recomendar(complejidad, cuota)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn devuelve_resumen_salud_con_ambos_proveedores() {
        let resumen = obtener_resumen_salud();
        assert_eq!(resumen.aplicacion, "Kleiber");
        assert!(resumen.modo_open_source);
        assert_eq!(
            resumen.proveedores_soportados,
            vec![ProveedorAgente::ClaudePro, ProveedorAgente::Antigravity]
        );
    }

    #[test]
    fn delega_recomendacion_al_enrutador_de_dominio() {
        let cuota = EstadoCuota {
            claude_disponible_pct: 90,
            antigravity_disponible_pct: 40,
        };
        let recomendacion =
            recomendar_modelo_para_tarea(NivelComplejidad::Profunda, cuota).unwrap();
        assert_eq!(recomendacion.proveedor, ProveedorAgente::ClaudePro);
        assert_eq!(recomendacion.modelo, "opus");
    }
}
