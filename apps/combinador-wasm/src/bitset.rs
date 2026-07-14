//! Máscaras de bits para la semana lectiva (Lun–Sáb).
//!
//! ## Matemática de slots
//!
//! - Resolución: **5 minutos por bit** (compromiso precisión/velocidad).
//! - Minutos desde medianoche → slot del día: `slot = minuto / 5`  (rango 0..287).
//! - Índice global: `global = dia * SLOTS_PER_DAY + slot_dia`  (0..1727).
//! - Intervalo `[inicio, fin)` en minutos → bits `[slot_inicio, slot_fin)` con
//!   `slot_fin = ceil(fin / 5)`.
//!
//! ## Colisión (O(W), W fijo ≈ 27 palabras u64)
//!
//! ```text
//! colisiona(A, B) ⇔ (A.words[i] & B.words[i]) != 0  para algún i
//! unión(A, B)     →  C.words[i] = A.words[i] | B.words[i]
//! ```
//!
//! Operaciones bitwise sobre `u64` son single-cycle en CPU moderna; el costo es
//! constante y no depende del número de sesiones en runtime (precomputadas).

use crate::models::{BloqueoFranja, DiaSemana, SesionClase};

/// Minutos representados por cada bit.
pub const SLOT_MINUTES: u32 = 5;
/// Slots por día: 24h × 60min / 5 = 288.
pub const SLOTS_PER_DAY: u32 = 24 * 60 / SLOT_MINUTES;
/// Días modelados (Lunes..Sábado).
pub const NUM_DAYS: u32 = 6;
pub const TOTAL_SLOTS: usize = (SLOTS_PER_DAY * NUM_DAYS) as usize;
pub const WORDS: usize = (TOTAL_SLOTS + 63) / 64;

/// Bitset semanal de tamaño fijo (stack, sin heap en hot path).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BitSet {
    words: [u64; WORDS],
}

impl BitSet {
    #[inline]
    pub const fn empty() -> Self {
        Self { words: [0; WORDS] }
    }

    /// Marca bits para intervalo `[inicio_min, fin_min)` en un día.
    #[inline]
    pub fn set_intervalo_dia(&mut self, dia: DiaSemana, inicio_min: u16, fin_min: u16) {
        if fin_min <= inicio_min {
            return;
        }
        let day = dia.indice_semana();
        if day >= NUM_DAYS {
            return;
        }
        let start_slot = (inicio_min as u32) / SLOT_MINUTES;
        let end_slot = ((fin_min as u32) + SLOT_MINUTES - 1) / SLOT_MINUTES;
        let base = day * SLOTS_PER_DAY;
        for slot in start_slot..end_slot.min(SLOTS_PER_DAY) {
            self.set_bit((base + slot) as usize);
        }
    }

    #[inline]
    fn set_bit(&mut self, index: usize) {
        if index >= TOTAL_SLOTS {
            return;
        }
        let word = index / 64;
        let bit = index % 64;
        self.words[word] |= 1u64 << bit;
    }

    /// ¿Hay intersección no vacía entre dos máscaras?
    #[inline]
    pub fn intersecta(&self, other: &Self) -> bool {
        for i in 0..WORDS {
            if (self.words[i] & other.words[i]) != 0 {
                return true;
            }
        }
        false
    }

    /// Colisión bitwise: ¿hay algún slot en común?
    #[inline]
    pub fn colisiona(&self, other: &Self) -> bool {
        for i in 0..WORDS {
            if (self.words[i] & other.words[i]) != 0 {
                return true;
            }
        }
        false
    }

    /// Unión: ocupado ∪ candidato (sin mutar `self`).
    #[inline]
    pub fn union(&self, other: &Self) -> Self {
        let mut out = *self;
        for i in 0..WORDS {
            out.words[i] |= other.words[i];
        }
        out
    }

    /// Construye máscara desde sesiones de un grupo.
    pub fn from_sesiones(sesiones: &[SesionClase]) -> Self {
        let mut m = Self::empty();
        for s in sesiones {
            let fin = s.hora_inicio_minutos.saturating_add(s.duracion_minutos);
            m.set_intervalo_dia(s.dia, s.hora_inicio_minutos, fin);
        }
        m
    }

    pub fn from_bloqueo(b: &BloqueoFranja) -> Self {
        let mut m = Self::empty();
        m.set_intervalo_dia(b.dia, b.inicio_minutos, b.fin_minutos);
        m
    }

    /// Máscara de franja permitida (complemento parcial: bits fuera de [lo, hi) por día).
    pub fn franja_permitida(lo_min: u16, hi_min: u16) -> Self {
        let mut allowed = Self::empty();
        for day in 0..NUM_DAYS {
            let base = day * SLOTS_PER_DAY;
            let start_slot = (lo_min as u32) / SLOT_MINUTES;
            let end_slot = ((hi_min as u32) + SLOT_MINUTES - 1) / SLOT_MINUTES;
            for slot in start_slot..end_slot.min(SLOTS_PER_DAY) {
                allowed.set_bit((base + slot) as usize);
            }
        }
        allowed
    }
}

/// Convierte minutos desde medianoche a franja nominal.
#[inline]
pub fn franja_de_minuto(min: u16) -> u8 {
    if min < 720 {
        0 // mañana
    } else if min < 1080 {
        1 // tarde
    } else {
        2 // noche
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TipoComponente;

    #[test]
    fn colision_intervalos_solapados() {
        let mut a = BitSet::empty();
        a.set_intervalo_dia(DiaSemana::Lunes, 540, 660); // 9:00–11:00
        let mut b = BitSet::empty();
        b.set_intervalo_dia(DiaSemana::Lunes, 600, 720); // 10:00–12:00
        assert!(a.colisiona(&b));
    }

    #[test]
    fn sin_colision_horarios_separados() {
        let mut a = BitSet::empty();
        a.set_intervalo_dia(DiaSemana::Martes, 540, 660);
        let mut b = BitSet::empty();
        b.set_intervalo_dia(DiaSemana::Miercoles, 540, 660);
        assert!(!a.colisiona(&b));
    }

    #[test]
    fn from_sesion_nueve_am() {
        let ses = SesionClase {
            componente: TipoComponente::Teorica,
            dia: DiaSemana::Lunes,
            hora_inicio_minutos: 540,
            duracion_minutos: 120,
            profesor: "Test".into(),
            salon: "A1".into(),
        };
        let m = BitSet::from_sesiones(&[ses]);
        assert!(!m.colisiona(&BitSet::empty()));
        let mut otro = BitSet::empty();
        otro.set_intervalo_dia(DiaSemana::Lunes, 600, 660);
        assert!(m.colisiona(&otro));
    }
}
