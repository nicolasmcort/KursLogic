//! Modelos de entrada/salida del combinador (JSON ↔ Rust).
//!
//! Diseñados para deserialización elástica desde el frontend: campos opcionales
//! con `Option` y valores por defecto sensatos en el motor.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum TipoComponente {
    Teorica,
    Taller,
    Laboratorio,
    Magistral,
    Practica,
    PorDefinir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum DiaSemana {
    Lunes,
    Martes,
    Miercoles,
    Jueves,
    Viernes,
    Sabado,
    Domingo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SesionClase {
    pub componente: TipoComponente,
    pub dia: DiaSemana,
    pub hora_inicio_minutos: u16,
    pub duracion_minutos: u16,
    pub profesor: String,
    pub salon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grupo {
    pub numero: u8,
    pub cupos_disponibles: u16,
    pub sesiones: Vec<SesionClase>,
    #[serde(default)]
    pub componente: Option<TipoComponente>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum ModoGruposMateria {
    #[default]
    Simple,
    AcopladosPorNumero,
    IndependientesPorComponente,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Materia {
    pub codigo: u32,
    pub nombre: String,
    pub creditos: u8,
    pub grupos: Vec<Grupo>,
    /// Prioridad blanda compartida (1–10). Valores iguales = mismo peso.
    #[serde(default)]
    pub prioridad: Option<u8>,
    /// Posición en la lista de inscritas (0 = arriba). Desempate en choques.
    #[serde(default)]
    pub orden_lista: Option<u8>,
    #[serde(default)]
    pub modo_grupos: ModoGruposMateria,
}

/// Franja bloqueada por el usuario (trabajo, gym, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BloqueoFranja {
    pub dia: DiaSemana,
    pub inicio_minutos: u16,
    pub fin_minutos: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FranjaPreferida {
    Manana,
    Tarde,
    Noche,
    Indiferente,
}

impl Default for FranjaPreferida {
    fn default() -> Self {
        Self::Indiferente
    }
}

/// Preferencias blandas (pesos 0–10) y duras del estudiante.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferencias {
    /// Cuántos mejores horarios devolver (Top-K). Default: 100.
    pub top_k: Option<u32>,
    /// Tope de exploración DFS (protege RAM/tiempo en navegador). Default: 500_000.
    pub max_nodos_explorados: Option<u64>,
    /// Días permitidos; si `None`, Lun–Sáb.
    pub dias_permitidos: Option<Vec<DiaSemana>>,
    pub franja_preferida: Option<FranjaPreferida>,
    /// Varias franjas permitidas (unión). Tiene prioridad sobre `franja_preferida`.
    pub franjas_preferidas: Option<Vec<FranjaPreferida>>,
    /// Hueco máximo entre clases consecutivas el mismo día (minutos).
    /// Restricción **dura** si está definido; además influye el score blando vía `peso_huecos`.
    pub max_hueco_minutos: Option<u16>,
    pub peso_profesor: Option<f32>,
    pub peso_franja: Option<f32>,
    pub peso_dia: Option<f32>,
    pub peso_huecos: Option<f32>,
    pub peso_balance: Option<f32>,
    pub peso_cupos: Option<f32>,
    pub profesores_favoritos: Option<Vec<String>>,
    pub profesores_vetados: Option<Vec<String>>,
    pub bloqueos: Option<Vec<BloqueoFranja>>,
    /// Intervalos pintados como preferidos en la rejilla (criterio blando).
    pub celdas_preferidas: Option<Vec<BloqueoFranja>>,
    /// Solo grupos con cupo > 0 (default true).
    pub requerir_cupo: Option<bool>,
    /// Mínimo de materias por horario generado (default 1). Restricción dura.
    pub min_materias: Option<u8>,
    /// Mínimo de créditos por horario generado (default 1). Restricción dura.
    pub min_creditos: Option<u8>,
    /// Máximo de materias por horario generado (default 10). Restricción dura.
    pub max_materias: Option<u8>,
    /// Máximo de créditos por horario generado (default 24). Restricción dura.
    pub max_creditos: Option<u8>,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self {
            top_k: Some(100),
            max_nodos_explorados: Some(500_000),
            dias_permitidos: None,
            franja_preferida: Some(FranjaPreferida::Indiferente),
            franjas_preferidas: None,
            max_hueco_minutos: None,
            peso_profesor: Some(5.0),
            peso_franja: Some(5.0),
            peso_dia: Some(3.0),
            peso_huecos: Some(6.0),
            peso_balance: Some(4.0),
            peso_cupos: Some(2.0),
            profesores_favoritos: None,
            profesores_vetados: None,
            bloqueos: None,
            celdas_preferidas: None,
            requerir_cupo: Some(true),
            min_materias: Some(1),
            min_creditos: Some(1),
            max_materias: Some(10),
            max_creditos: Some(24),
        }
    }
}

/// Selección parcial durante DFS (índices internos, no expuesto a JS).
#[derive(Debug, Clone)]
pub struct HorarioParcial {
    pub seleccion_indices: Vec<usize>,
}

/// Par materia–grupo en la salida JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeleccionGrupo {
    pub codigo: u32,
    pub nombre: String,
    pub grupo: u8,
    pub creditos: u8,
    #[serde(default)]
    pub componente: Option<TipoComponente>,
}

/// Materia que no entró en la optimización (global o por horario).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateriaOmitida {
    pub codigo: u32,
    pub nombre: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HorarioResultado {
    pub score: f32,
    pub seleccion: Vec<SeleccionGrupo>,
    /// Avisos legibles para este horario concreto.
    #[serde(default)]
    pub notas: Vec<String>,
    #[serde(default)]
    pub materias_omitidas: Vec<MateriaOmitida>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoOptimizacion {
    pub horarios: Vec<HorarioResultado>,
    pub nodos_explorados: u64,
    pub soluciones_validas: u64,
    pub top_k: u32,
    pub error: Option<String>,
    /// Avisos que aplican a todas las opciones generadas.
    #[serde(default)]
    pub notas_globales: Vec<String>,
    #[serde(default)]
    pub materias_excluidas: Vec<MateriaOmitida>,
}

impl DiaSemana {
    /// Índice 0..=5 para Lun–Sáb; Domingo se mapea a 6 (no usado en máscara semanal de 6 días).
    #[inline]
    pub fn indice_semana(self) -> u32 {
        match self {
            DiaSemana::Lunes => 0,
            DiaSemana::Martes => 1,
            DiaSemana::Miercoles => 2,
            DiaSemana::Jueves => 3,
            DiaSemana::Viernes => 4,
            DiaSemana::Sabado => 5,
            DiaSemana::Domingo => 6,
        }
    }
}
