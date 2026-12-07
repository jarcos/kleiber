use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Suscripciones de agentes soportadas por el enrutador de Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProveedorAgente {
    ClaudePro,
    Antigravity,
}

/// Complejidad estimada de una tarea del Kanban.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NivelComplejidad {
    Ligera,
    Estandar,
    Profunda,
}

/// Nivel de esfuerzo de razonamiento solicitado al modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EsfuerzoModelo {
    Bajo,
    Medio,
    Alto,
}

/// Porcentaje estimado de cuota disponible (0..=100) por suscripcion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoCuota {
    pub claude_disponible_pct: u8,
    pub antigravity_disponible_pct: u8,
}

/// Recomendacion concreta devuelta por el enrutador de modelos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecomendacionModelo {
    pub proveedor: ProveedorAgente,
    pub modelo: String,
    pub esfuerzo: EsfuerzoModelo,
    pub motivo: String,
}

/// Errores posibles al enrutar una tarea.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorEnrutamiento {
    #[error("ambas suscripciones han agotado su cuota disponible")]
    SinCuotaDisponible,
}

/// Servicio de dominio que equilibra Claude Pro y Google AI Pro (Antigravity)
/// evitando malgastar modelos costosos en tareas simples.
pub struct PoliticaEnrutamiento;

impl PoliticaEnrutamiento {
    pub fn recomendar(
        complejidad: NivelComplejidad,
        cuota: EstadoCuota,
    ) -> Result<RecomendacionModelo, ErrorEnrutamiento> {
        let proveedor = Self::elegir_proveedor(cuota)?;
        let (modelo, esfuerzo, motivo) = match (proveedor, complejidad) {
            (ProveedorAgente::Antigravity, NivelComplejidad::Ligera) => (
                "gemini-4-hydrogen-low",
                EsfuerzoModelo::Bajo,
                "Tarea ligera: modelo rapido de bajo consumo para ahorrar cuota.",
            ),
            (ProveedorAgente::Antigravity, NivelComplejidad::Estandar) => (
                "gemini-4-carbon-medium",
                EsfuerzoModelo::Medio,
                "Tarea estandar: equilibrio entre precision y consumo en Antigravity.",
            ),
            (ProveedorAgente::Antigravity, NivelComplejidad::Profunda) => (
                "gemini-4-neon-high",
                EsfuerzoModelo::Alto,
                "Tarea profunda: razonamiento avanzado en Antigravity.",
            ),
            (ProveedorAgente::ClaudePro, NivelComplejidad::Ligera) => (
                "sonnet",
                EsfuerzoModelo::Bajo,
                "Tarea ligera: Sonnet con esfuerzo bajo para conservar cuota de Opus.",
            ),
            (ProveedorAgente::ClaudePro, NivelComplejidad::Estandar) => (
                "sonnet",
                EsfuerzoModelo::Medio,
                "Tarea estandar: Sonnet en esfuerzo medio para implementacion equilibrada.",
            ),
            (ProveedorAgente::ClaudePro, NivelComplejidad::Profunda) => (
                "opus",
                EsfuerzoModelo::Alto,
                "Tarea profunda: Opus con esfuerzo alto para arquitectura y dominio critico.",
            ),
        };

        Ok(RecomendacionModelo {
            proveedor,
            modelo: modelo.to_string(),
            esfuerzo,
            motivo: motivo.to_string(),
        })
    }

    fn elegir_proveedor(cuota: EstadoCuota) -> Result<ProveedorAgente, ErrorEnrutamiento> {
        if cuota.claude_disponible_pct == 0 && cuota.antigravity_disponible_pct == 0 {
            return Err(ErrorEnrutamiento::SinCuotaDisponible);
        }
        if cuota.antigravity_disponible_pct >= cuota.claude_disponible_pct {
            Ok(ProveedorAgente::Antigravity)
        } else {
            Ok(ProveedorAgente::ClaudePro)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn falla_si_no_queda_cuota_en_ninguna_suscripcion() {
        let cuota = EstadoCuota {
            claude_disponible_pct: 0,
            antigravity_disponible_pct: 0,
        };
        assert_eq!(
            PoliticaEnrutamiento::recomendar(NivelComplejidad::Ligera, cuota),
            Err(ErrorEnrutamiento::SinCuotaDisponible)
        );
    }

    #[test]
    fn equilibra_hacia_antigravity_cuando_tiene_igual_o_mayor_cuota() {
        let cuota = EstadoCuota {
            claude_disponible_pct: 60,
            antigravity_disponible_pct: 80,
        };

        let ligera = PoliticaEnrutamiento::recomendar(NivelComplejidad::Ligera, cuota).unwrap();
        assert_eq!(ligera.proveedor, ProveedorAgente::Antigravity);
        assert_eq!(ligera.modelo, "gemini-4-hydrogen-low");
        assert_eq!(ligera.esfuerzo, EsfuerzoModelo::Bajo);

        let estandar = PoliticaEnrutamiento::recomendar(NivelComplejidad::Estandar, cuota).unwrap();
        assert_eq!(estandar.modelo, "gemini-4-carbon-medium");
        assert_eq!(estandar.esfuerzo, EsfuerzoModelo::Medio);

        let profunda = PoliticaEnrutamiento::recomendar(NivelComplejidad::Profunda, cuota).unwrap();
        assert_eq!(profunda.modelo, "gemini-4-neon-high");
        assert_eq!(profunda.esfuerzo, EsfuerzoModelo::Alto);
    }

    #[test]
    fn equilibra_hacia_claude_pro_cuando_tiene_mayor_margen_o_respaldo() {
        let cuota = EstadoCuota {
            claude_disponible_pct: 75,
            antigravity_disponible_pct: 20,
        };

        let ligera = PoliticaEnrutamiento::recomendar(NivelComplejidad::Ligera, cuota).unwrap();
        assert_eq!(ligera.proveedor, ProveedorAgente::ClaudePro);
        assert_eq!(ligera.modelo, "sonnet");
        assert_eq!(ligera.esfuerzo, EsfuerzoModelo::Bajo);

        let estandar = PoliticaEnrutamiento::recomendar(NivelComplejidad::Estandar, cuota).unwrap();
        assert_eq!(estandar.modelo, "sonnet");
        assert_eq!(estandar.esfuerzo, EsfuerzoModelo::Medio);

        let profunda = PoliticaEnrutamiento::recomendar(NivelComplejidad::Profunda, cuota).unwrap();
        assert_eq!(profunda.modelo, "opus");
        assert_eq!(profunda.esfuerzo, EsfuerzoModelo::Alto);
    }
}
