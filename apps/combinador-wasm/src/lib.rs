//! # sia_combinador_wasm
//!
//! Motor de combinación de horarios para el navegador (WebAssembly).
//!
//! Aislado del servidor y de WebSockets: el frontend inyecta catálogos JSON crudos
//! obtenidos del central y recibe el Top-K de horarios válidos.
//!
//! ## Frontera JS
//!
//! Punto de entrada: [`optimizar_horarios`], expuesto vía `wasm-bindgen`.

mod bitset;
mod combinador;
mod models;

use wasm_bindgen::prelude::*;

use crate::combinador::optimizar;
use crate::models::{Materia, Preferencias, ResultadoOptimizacion};

/// Inicialización opcional del módulo WASM (reservado para hooks de panic en debug).
#[wasm_bindgen(start)]
pub fn init() {}

/// Optimiza horarios a partir de JSON de materias y preferencias.
///
/// # Entrada
/// - `materias_json`: array JSON de [`Materia`] (misma forma que `sia_client/models`).
/// - `preferencias_json`: objeto [`Preferencias`] (campos opcionales).
///
/// # Salida
/// JSON [`ResultadoOptimizacion`] con Top-K horarios ordenados por score descendente.
#[wasm_bindgen]
pub fn optimizar_horarios(materias_json: &str, preferencias_json: &str) -> String {
    match optimizar_horarios_inner(materias_json, preferencias_json) {
        Ok(s) => s,
        Err(e) => {
            let fallback = ResultadoOptimizacion {
                horarios: vec![],
                nodos_explorados: 0,
                soluciones_validas: 0,
                top_k: 0,
                error: Some(e),
                notas_globales: vec![],
                materias_excluidas: vec![],
            };
            serde_json::to_string(&fallback).unwrap_or_else(|_| "{}".into())
        }
    }
}

fn optimizar_horarios_inner(
    materias_json: &str,
    preferencias_json: &str,
) -> Result<String, String> {
    let materias: Vec<Materia> =
        serde_json::from_str(materias_json).map_err(|e| format!("materias_json invalido: {e}"))?;

    let prefs: Preferencias = if preferencias_json.trim().is_empty() {
        Preferencias::default()
    } else {
        serde_json::from_str(preferencias_json)
            .map_err(|e| format!("preferencias_json invalido: {e}"))?
    };

    let resultado = optimizar(&materias, prefs);
    serde_json::to_string(&resultado).map_err(|e| format!("serializacion salida: {e}"))
}

/// Versión nativa (tests / benchmarks sin WASM).
#[cfg(not(target_arch = "wasm32"))]
pub fn optimizar_horarios_native(materias_json: &str, preferencias_json: &str) -> String {
    optimizar_horarios(materias_json, preferencias_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puente_json_basico() {
        let materias = r#"[
            {
                "codigo": 1,
                "nombre": "A",
                "creditos": 3,
                "grupos": [{
                    "numero": 1,
                    "cupos_disponibles": 5,
                    "sesiones": [{
                        "componente": "Teorica",
                        "dia": "Lunes",
                        "hora_inicio_minutos": 540,
                        "duracion_minutos": 120,
                        "profesor": "X",
                        "salon": "1"
                    }]
                }]
            }
        ]"#;
        let out = optimizar_horarios(materias, r#"{"top_k": 5}"#);
        assert!(out.contains("horarios"));
    }

    /// Fixture sintético del repo público (`examples/materias_demo.json`).
    #[test]
    fn horarios_demo_dos_materias() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/materias_demo.json");
        let materias = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", path.display()));
        let prefs = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/preferencias_demo.json"),
        )
        .unwrap_or_else(|_| r#"{"top_k": 5}"#.into());
        let out = optimizar_horarios(&materias, &prefs);
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("json salida");
        let horarios = parsed["horarios"].as_array().expect("horarios array");
        assert!(
            !horarios.is_empty(),
            "se esperaba al menos un horario válido: {out}"
        );
    }
}
