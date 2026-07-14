//! Motor DFS + backtracking + Top-K con poda temprana.
//!
//! Estrategia:
//! 1. Precomputar máscaras bitwise por grupo (ver `bitset`).
//! 2. Ordenar materias por **menor fan-out** (más restrictivas primero) → poda antes.
//! 3. DFS: en cada nivel probar grupos válidos; si `(ocupado & mask) != 0`, poda.
//! 4. Al completar N materias, calcular score y mantener **min-heap de tamaño K**
//!    (peor score en la cima; reemplazar solo si el nuevo es mejor).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::bitset::BitSet;
use crate::models::{
    DiaSemana, HorarioResultado, Materia, MateriaOmitida, ModoGruposMateria, Preferencias,
    ResultadoOptimizacion, SeleccionGrupo, SesionClase, TipoComponente,
};

/// Grupo preprocesado listo para el hot path (sin allocations en DFS).
#[derive(Clone)]
struct GrupoPrecomp {
    materia_idx: usize,
    grupo_num: u8,
    mask: BitSet,
    cupos: u16,
    creditos: u8,
    sesiones: Vec<SesionClase>,
    profesores: Vec<String>,
    /// Posición en la lista enviada (0 = grupo más preferido).
    rank_pref: u8,
    /// true si viola restricción dura (vetado, bloqueo, día prohibido).
    descartado_duro: bool,
}

/// Selección de grupos dentro de una materia.
#[derive(Clone)]
enum SelMateria {
    Uno(usize),
    /// (índice de bucket de componente, índice de grupo en el bucket).
    PorComponente(Vec<(usize, usize)>),
}

#[derive(Clone)]
enum GruposPrep {
    Unificado(Vec<GrupoPrecomp>),
    PorComponente(Vec<(TipoComponente, Vec<GrupoPrecomp>)>),
}

#[derive(Clone)]
struct ComboComponente {
    pairs: Vec<(usize, usize)>,
    mask: BitSet,
}

#[derive(Clone)]
struct MateriaPrecomp {
    codigo: u32,
    nombre: String,
    creditos: u8,
    prioridad: u8,
    orden_lista: u8,
    grupos: GruposPrep,
}

struct EstadoDfs<'a> {
    materias: &'a [MateriaPrecomp],
    prefs: &'a PreferenciasResueltas,
    bloqueos_mask: BitSet,
    top_k: usize,
    max_nodos: u64,
    nodos: u64,
    validos: u64,
    heap: BinaryHeap<EntradaScore>,
}

#[derive(Clone)]
struct EntradaScore {
    score: f32,
    seleccion: Vec<(usize, SelMateria)>,
    /// Suma de orden_lista incluidas (menor = mejor desempate).
    orden_incluida: u32,
}

impl PartialEq for EntradaScore {
    fn eq(&self, other: &Self) -> bool {
        self.score == other.score
    }
}

impl Eq for EntradaScore {}

impl PartialOrd for EntradaScore {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for EntradaScore {
    /// Min-heap: peor candidato arriba — menor cobertura, peor orden, menor score.
    fn cmp(&self, other: &Self) -> Ordering {
        match self.seleccion.len().cmp(&other.seleccion.len()) {
            Ordering::Equal => match self.orden_incluida.cmp(&other.orden_incluida) {
                Ordering::Equal => self
                    .score
                    .partial_cmp(&other.score)
                    .unwrap_or(Ordering::Equal),
                non_eq => non_eq,
            },
            non_eq => non_eq,
        }
    }
}

struct PreferenciasResueltas {
    inner: Preferencias,
    peso_profesor: f32,
    peso_franja: f32,
    peso_dia: f32,
    peso_huecos: f32,
    peso_balance: f32,
    peso_cupos: f32,
    top_k: u32,
    max_nodos: u64,
    requerir_cupo: bool,
    dias_permitidos: [bool; 7],
    favoritos: Vec<String>,
    vetados: Vec<String>,
    max_hueco: Option<u16>,
    preferidas_mask: Option<BitSet>,
    min_materias: usize,
    min_creditos: u16,
    max_materias: usize,
    max_creditos: u16,
}

impl PreferenciasResueltas {
    fn from_prefs(p: Preferencias) -> Self {
        let mut dias = [true; 7];
        if let Some(ref lista) = p.dias_permitidos {
            dias = [false; 7];
            for d in lista {
                let i = d.indice_semana() as usize;
                if i < 7 {
                    dias[i] = true;
                }
            }
        } else {
            dias[6] = false;
        }
        Self {
            peso_profesor: p.peso_profesor.unwrap_or(5.0),
            peso_franja: p.peso_franja.unwrap_or(5.0),
            peso_dia: p.peso_dia.unwrap_or(3.0),
            peso_huecos: p.peso_huecos.unwrap_or(6.0),
            peso_balance: p.peso_balance.unwrap_or(4.0),
            peso_cupos: p.peso_cupos.unwrap_or(2.0),
            top_k: p.top_k.unwrap_or(100).max(1),
            max_nodos: p.max_nodos_explorados.unwrap_or(500_000),
            requerir_cupo: p.requerir_cupo.unwrap_or(true),
            dias_permitidos: dias,
            favoritos: p.profesores_favoritos.clone().unwrap_or_default(),
            vetados: p.profesores_vetados.clone().unwrap_or_default(),
            max_hueco: p.max_hueco_minutos,
            preferidas_mask: preferidas_mask_for(&p),
            min_materias: p.min_materias.unwrap_or(1).max(1) as usize,
            min_creditos: p.min_creditos.unwrap_or(1).max(1) as u16,
            max_materias: p.max_materias.unwrap_or(10).max(1) as usize,
            max_creditos: p.max_creditos.unwrap_or(24).max(1) as u16,
            inner: p,
        }
    }
}

fn preferidas_mask_for(p: &Preferencias) -> Option<BitSet> {
    let lista = p.celdas_preferidas.as_ref()?;
    if lista.is_empty() {
        return None;
    }
    let mut combined = BitSet::empty();
    for b in lista {
        combined = combined.union(&BitSet::from_bloqueo(b));
    }
    Some(combined)
}

fn normalizar_profe(s: &str) -> String {
    s.trim().to_uppercase()
}

fn componente_grupo(g: &crate::models::Grupo) -> TipoComponente {
    g.componente
        .clone()
        .or_else(|| g.sesiones.first().map(|s| s.componente.clone()))
        .unwrap_or(TipoComponente::PorDefinir)
}

fn orden_componente(c: &TipoComponente) -> u8 {
    match c {
        TipoComponente::Magistral => 0,
        TipoComponente::Teorica => 1,
        TipoComponente::Practica => 2,
        TipoComponente::Laboratorio => 3,
        TipoComponente::Taller => 4,
        TipoComponente::PorDefinir => 5,
    }
}

fn construir_grupo_precomp(
    mi: usize,
    m: &Materia,
    g: &crate::models::Grupo,
    rank: usize,
    prefs: &PreferenciasResueltas,
    bloqueos: &BitSet,
) -> Option<GrupoPrecomp> {
    if prefs.requerir_cupo && g.cupos_disponibles == 0 {
        return None;
    }
    if g.sesiones.is_empty() {
        return None;
    }
    let mask = BitSet::from_sesiones(&g.sesiones);
    let mut descartado = false;

    if bloqueos.colisiona(&mask) {
        descartado = true;
    }

    for s in &g.sesiones {
        let di = s.dia.indice_semana() as usize;
        if di >= 7 || !prefs.dias_permitidos[di] {
            descartado = true;
        }
    }

    let profesores: Vec<String> = g
        .sesiones
        .iter()
        .map(|s| normalizar_profe(&s.profesor))
        .collect();

    for v in &prefs.vetados {
        let nv = normalizar_profe(v);
        if profesores
            .iter()
            .any(|p| p.contains(&nv) || nv.contains(p.as_str()))
        {
            descartado = true;
        }
    }

    Some(GrupoPrecomp {
        materia_idx: mi,
        grupo_num: g.numero,
        mask,
        cupos: g.cupos_disponibles,
        creditos: m.creditos,
        sesiones: g.sesiones.clone(),
        profesores,
        rank_pref: rank as u8,
        descartado_duro: descartado,
    })
}

fn fanout_materia(m: &MateriaPrecomp) -> usize {
    match &m.grupos {
        GruposPrep::Unificado(grupos) => grupos.iter().filter(|g| !g.descartado_duro).count(),
        GruposPrep::PorComponente(buckets) => {
            let counts: Vec<usize> = buckets
                .iter()
                .map(|(_, gs)| gs.iter().filter(|g| !g.descartado_duro).count())
                .collect();
            if counts.is_empty() || counts.iter().any(|&c| c == 0) {
                0
            } else {
                counts.iter().product()
            }
        }
    }
}

fn materia_tiene_grupos_validos(m: &MateriaPrecomp) -> bool {
    match &m.grupos {
        GruposPrep::Unificado(grupos) => grupos.iter().any(|g| !g.descartado_duro),
        GruposPrep::PorComponente(buckets) => buckets
            .iter()
            .all(|(_, gs)| gs.iter().any(|g| !g.descartado_duro)),
    }
}

fn producto_componentes_valido(
    buckets: &[(TipoComponente, Vec<GrupoPrecomp>)],
    ocupado: &BitSet,
) -> Vec<ComboComponente> {
    fn rec(
        bi: usize,
        buckets: &[(TipoComponente, Vec<GrupoPrecomp>)],
        ocupado: &BitSet,
        mask_acum: BitSet,
        pairs: Vec<(usize, usize)>,
        out: &mut Vec<ComboComponente>,
    ) {
        if bi >= buckets.len() {
            if !pairs.is_empty() {
                out.push(ComboComponente {
                    pairs,
                    mask: mask_acum,
                });
            }
            return;
        }
        for (gi, g) in buckets[bi].1.iter().enumerate() {
            if g.descartado_duro {
                continue;
            }
            let mask_nueva = mask_acum.union(&g.mask);
            if ocupado.colisiona(&mask_nueva) {
                continue;
            }
            let mut pairs2 = pairs.clone();
            pairs2.push((bi, gi));
            rec(bi + 1, buckets, ocupado, mask_nueva, pairs2, out);
        }
    }

    let mut out = Vec::new();
    rec(
        0,
        buckets,
        ocupado,
        BitSet::empty(),
        Vec::new(),
        &mut out,
    );
    out
}

fn creditos_seleccion(materias: &[MateriaPrecomp], sel: &[(usize, SelMateria)]) -> u16 {
    sel.iter()
        .map(|(mi, _)| materias[*mi].creditos as u16)
        .sum()
}

/// Mayor hueco entre clases consecutivas el mismo día (minutos).
fn hueco_max_individual_minutos(grupos: &[&GrupoPrecomp]) -> u32 {
    let mut max_gap = 0u32;
    for day in 0..6u32 {
        let mut intervalos: Vec<(u16, u16)> = Vec::new();
        for g in grupos {
            for s in &g.sesiones {
                if s.dia.indice_semana() == day {
                    intervalos.push((
                        s.hora_inicio_minutos,
                        s.hora_inicio_minutos.saturating_add(s.duracion_minutos),
                    ));
                }
            }
        }
        if intervalos.len() < 2 {
            continue;
        }
        intervalos.sort_by_key(|x| x.0);
        for w in intervalos.windows(2) {
            if w[1].0 > w[0].1 {
                max_gap = max_gap.max((w[1].0 - w[0].1) as u32);
            }
        }
    }
    max_gap
}

fn cumple_hueco_max_individual(grupos: &[&GrupoPrecomp], max_h: u16) -> bool {
    hueco_max_individual_minutos(grupos) <= max_h as u32
}

fn cumple_restricciones_duras(
    materias: &[MateriaPrecomp],
    prefs: &PreferenciasResueltas,
    sel: &[(usize, SelMateria)],
) -> bool {
    if sel.is_empty() {
        return false;
    }
    if sel.len() < prefs.min_materias || sel.len() > prefs.max_materias {
        return false;
    }
    let creditos = creditos_seleccion(materias, sel);
    if creditos < prefs.min_creditos || creditos > prefs.max_creditos {
        return false;
    }
    if let Some(max_h) = prefs.max_hueco {
        let grupos = grupos_desde_seleccion(materias, sel);
        if !cumple_hueco_max_individual(grupos.as_slice(), max_h) {
            return false;
        }
    }
    true
}

fn grupos_desde_seleccion<'a>(
    materias: &'a [MateriaPrecomp],
    sel: &[(usize, SelMateria)],
) -> Vec<&'a GrupoPrecomp> {
    let mut out = Vec::new();
    for (mi, sm) in sel {
        match sm {
            SelMateria::Uno(gi) => {
                if let GruposPrep::Unificado(grupos) = &materias[*mi].grupos {
                    if let Some(g) = grupos.get(*gi) {
                        out.push(g);
                    }
                }
            }
            SelMateria::PorComponente(pairs) => {
                if let GruposPrep::PorComponente(buckets) = &materias[*mi].grupos {
                    for (bi, gi) in pairs {
                        if let Some((_, gs)) = buckets.get(*bi) {
                            if let Some(g) = gs.get(*gi) {
                                out.push(g);
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn preprocesar(
    materias: &[Materia],
    prefs: &PreferenciasResueltas,
) -> (Vec<MateriaPrecomp>, Vec<MateriaOmitida>) {
    let mut bloqueos = BitSet::empty();
    if let Some(ref bl) = prefs.inner.bloqueos {
        for b in bl {
            bloqueos = bloqueos.union(&BitSet::from_bloqueo(b));
        }
    }

    let mut out = Vec::with_capacity(materias.len());
    let mut excluidas = Vec::new();
    for (mi, m) in materias.iter().enumerate() {
        let grupos_prep = if m.modo_grupos == ModoGruposMateria::IndependientesPorComponente {
            let mut por_comp: std::collections::HashMap<TipoComponente, Vec<GrupoPrecomp>> =
                std::collections::HashMap::new();
            for (rank, g) in m.grupos.iter().enumerate() {
                let Some(gp) = construir_grupo_precomp(mi, m, g, rank, prefs, &bloqueos) else {
                    continue;
                };
                let comp = componente_grupo(g);
                por_comp.entry(comp).or_default().push(gp);
            }
            let mut buckets: Vec<(TipoComponente, Vec<GrupoPrecomp>)> = por_comp.into_iter().collect();
            buckets.sort_by_key(|(c, _)| orden_componente(c));
            GruposPrep::PorComponente(buckets)
        } else {
            let mut grupos = Vec::new();
            for (rank, g) in m.grupos.iter().enumerate() {
                if let Some(gp) = construir_grupo_precomp(mi, m, g, rank, prefs, &bloqueos) {
                    grupos.push(gp);
                }
            }
            GruposPrep::Unificado(grupos)
        };

        if !materia_tiene_grupos_validos(&MateriaPrecomp {
            codigo: m.codigo,
            nombre: m.nombre.clone(),
            creditos: m.creditos,
            prioridad: 0,
            orden_lista: 0,
            grupos: grupos_prep.clone(),
        }) {
            excluidas.push(MateriaOmitida {
                codigo: m.codigo,
                nombre: m.nombre.clone(),
                motivo: "Ningún grupo cumple restricciones duras (bloqueos, cupos, días o profesor vetado)"
                    .into(),
            });
            continue;
        }

        let prioridad = m.prioridad.unwrap_or(5).clamp(1, 10);
        let orden_lista = m.orden_lista.unwrap_or(out.len() as u8);

        out.push(MateriaPrecomp {
            codigo: m.codigo,
            nombre: m.nombre.clone(),
            creditos: m.creditos,
            prioridad,
            orden_lista,
            grupos: grupos_prep,
        });
    }

    // Materias más restrictivas primero; a igual restrictividad, menor orden_lista primero.
    out.sort_by(|a, b| {
        let fa = fanout_materia(a);
        let fb = fanout_materia(b);
        match fa.cmp(&fb) {
            Ordering::Equal => a.orden_lista.cmp(&b.orden_lista),
            other => other,
        }
    });
    (out, excluidas)
}

fn notas_globales_desde_excluidas(
    total_entrada: usize,
    materias_pp: &[MateriaPrecomp],
    excluidas: &[MateriaOmitida],
) -> Vec<String> {
    let mut notas = Vec::new();
    if excluidas.is_empty() && materias_pp.len() == total_entrada {
        return notas;
    }

    if !excluidas.is_empty() {
        notas.push(format!(
            "{} materia(s) no entraron a la optimización por restricciones duras:",
            excluidas.len()
        ));
        for ex in excluidas {
            notas.push(format!("· {} ({}): {}", ex.codigo, ex.nombre, ex.motivo));
        }
    }

    if materias_pp.len() < total_entrada {
        notas.push(format!(
            "Se buscarán horarios con {} de {} materia(s); no todas caben en cada opción.",
            materias_pp.len(),
            total_entrada
        ));
    }

    notas
}

fn grupo_es_viable(g: &GrupoPrecomp, ocupado: &BitSet) -> bool {
    if g.descartado_duro {
        return false;
    }
    !ocupado.colisiona(&g.mask)
}

fn cobertura_preferidas(grupos: &[&GrupoPrecomp], preferidas: &BitSet) -> f32 {
    let mut mins_pref = 0u32;
    let mut mins_total = 0u32;
    for g in grupos {
        for s in &g.sesiones {
            let fin = s.hora_inicio_minutos.saturating_add(s.duracion_minutos);
            let mut t = s.hora_inicio_minutos;
            while t < fin {
                let slot_end = (t + 5).min(fin);
                let mut solo = BitSet::empty();
                solo.set_intervalo_dia(s.dia, t, slot_end);
                if solo.intersecta(preferidas) {
                    mins_pref += (slot_end - t) as u32;
                }
                mins_total += (slot_end - t) as u32;
                t = slot_end;
            }
        }
    }
    if mins_total == 0 {
        0.5
    } else {
        mins_pref as f32 / mins_total as f32
    }
}

pub fn optimizar(materias: &[Materia], prefs_raw: Preferencias) -> ResultadoOptimizacion {
    let prefs = PreferenciasResueltas::from_prefs(prefs_raw);
    let top_k = prefs.top_k as usize;
    let total_entrada = materias.len();
    let (materias_pp, materias_excluidas) = preprocesar(materias, &prefs);
    let notas_globales =
        notas_globales_desde_excluidas(total_entrada, &materias_pp, &materias_excluidas);

    if materias.is_empty() {
        return ResultadoOptimizacion {
            horarios: vec![],
            nodos_explorados: 0,
            soluciones_validas: 0,
            top_k: prefs.top_k,
            error: Some("sin materias".into()),
            notas_globales,
            materias_excluidas,
        };
    }

    if materias_pp.is_empty() {
        return ResultadoOptimizacion {
            horarios: vec![],
            nodos_explorados: 0,
            soluciones_validas: 0,
            top_k: prefs.top_k,
            error: Some("ninguna materia tiene grupos válidos tras restricciones duras".into()),
            notas_globales,
            materias_excluidas,
        };
    }

    let mut estado = EstadoDfs {
        materias: &materias_pp,
        prefs: &prefs,
        bloqueos_mask: BitSet::empty(),
        top_k,
        max_nodos: prefs.max_nodos,
        nodos: 0,
        validos: 0,
        heap: BinaryHeap::new(),
    };

    dfs(&mut estado, 0, BitSet::empty(), vec![]);

    let mut entradas: Vec<EntradaScore> = estado.heap.into_vec();
    entradas.sort_by(|a, b| match b.seleccion.len().cmp(&a.seleccion.len()) {
        Ordering::Equal => match a.orden_incluida.cmp(&b.orden_incluida) {
            Ordering::Equal => b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal),
            other => other,
        },
        other => other,
    });

    let horarios = entradas
        .into_iter()
        .map(|e| construir_horario_resultado(&materias_pp, e))
        .collect();

    ResultadoOptimizacion {
        horarios,
        nodos_explorados: estado.nodos,
        soluciones_validas: estado.validos,
        top_k: prefs.top_k,
        error: if estado.validos == 0 {
            Some("sin combinaciones válidas".into())
        } else {
            None
        },
        notas_globales,
        materias_excluidas,
    }
}

fn dfs(st: &mut EstadoDfs<'_>, depth: usize, ocupado: BitSet, sel: Vec<(usize, SelMateria)>) {
    if st.nodos >= st.max_nodos {
        return;
    }
    st.nodos += 1;

    if depth >= st.materias.len() {
        if !cumple_restricciones_duras(st.materias, st.prefs, &sel) {
            return;
        }
        st.validos += 1;
        let grupos = grupos_desde_seleccion(st.materias, &sel);
        let score = calcular_score(grupos, st.prefs);
        let orden_incluida: u32 = sel
            .iter()
            .map(|(mi, _)| st.materias[*mi].orden_lista as u32)
            .sum();
        push_top_k(st, score, sel, orden_incluida);
        return;
    }

    let materia = &st.materias[depth];
    let puede_incluir = sel.len() < st.prefs.max_materias
        && creditos_seleccion(st.materias, &sel) + materia.creditos as u16
            <= st.prefs.max_creditos;

    if puede_incluir {
        match &materia.grupos {
            GruposPrep::Unificado(grupos) => {
                for (gi, g) in grupos.iter().enumerate() {
                    if g.descartado_duro {
                        continue;
                    }
                    if ocupado.colisiona(&g.mask) {
                        continue;
                    }

                    let mut sel2 = sel.clone();
                    sel2.push((depth, SelMateria::Uno(gi)));
                    let ocupado2 = ocupado.union(&g.mask);
                    dfs(st, depth + 1, ocupado2, sel2);
                }
            }
            GruposPrep::PorComponente(buckets) => {
                for combo in producto_componentes_valido(buckets, &ocupado) {
                    let mut sel2 = sel.clone();
                    sel2.push((depth, SelMateria::PorComponente(combo.pairs)));
                    dfs(st, depth + 1, ocupado.union(&combo.mask), sel2);
                }
            }
        }
    }

    // Permitir horarios parciales omitiendo esta materia.
    dfs(st, depth + 1, ocupado, sel);
}

fn entrada_es_mejor(a: &EntradaScore, b: &EntradaScore) -> bool {
    match a.seleccion.len().cmp(&b.seleccion.len()) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match a.orden_incluida.cmp(&b.orden_incluida) {
            Ordering::Less => true,
            Ordering::Greater => false,
            Ordering::Equal => a.score > b.score,
        },
    }
}

fn push_top_k(
    st: &mut EstadoDfs<'_>,
    score: f32,
    seleccion: Vec<(usize, SelMateria)>,
    orden_incluida: u32,
) {
    let candidate = EntradaScore {
        score,
        seleccion,
        orden_incluida,
    };
    if st.heap.len() < st.top_k {
        st.heap.push(candidate);
        return;
    }
    if let Some(worst) = st.heap.peek() {
        if entrada_es_mejor(&candidate, worst) {
            st.heap.pop();
            st.heap.push(candidate);
        }
    }
}

fn calcular_score(grupos: Vec<&GrupoPrecomp>, prefs: &PreferenciasResueltas) -> f32 {
    if grupos.is_empty() {
        return 0.0;
    }

    let mut score = 0.0f32;
    let mut peso_total = 0.0f32;

    if prefs.peso_profesor > 0.0 {
        if !prefs.favoritos.is_empty() {
            let mut hits = 0u32;
            let mut total = 0u32;
            for g in &grupos {
                for p in &g.profesores {
                    total += 1;
                    if prefs.favoritos.iter().any(|f| {
                        let nf = normalizar_profe(f);
                        p.contains(&nf) || nf.contains(p.as_str())
                    }) {
                        hits += 1;
                    }
                }
            }
            let sub = if total > 0 {
                hits as f32 / total as f32
            } else {
                0.5
            };
            score += prefs.peso_profesor * sub;
            peso_total += prefs.peso_profesor;
        } else {
            let max_rank = grupos
                .iter()
                .map(|g| g.rank_pref as f32)
                .fold(0.0f32, f32::max)
                .max(1.0);
            let sub = grupos
                .iter()
                .map(|g| 1.0 - (g.rank_pref as f32 / max_rank))
                .sum::<f32>()
                / grupos.len() as f32;
            score += prefs.peso_profesor * sub;
            peso_total += prefs.peso_profesor;
        }
    }

    if prefs.peso_franja > 0.0 {
        if let Some(ref preferidas) = prefs.preferidas_mask {
            let sub = cobertura_preferidas(grupos.as_slice(), preferidas);
            score += prefs.peso_franja * sub;
            peso_total += prefs.peso_franja;
        }
    }

    if prefs.peso_cupos > 0.0 {
        let avg = grupos.iter().map(|g| g.cupos as f32).sum::<f32>() / grupos.len() as f32;
        let sub = (avg / 30.0).min(1.0);
        score += prefs.peso_cupos * sub;
        peso_total += prefs.peso_cupos;
    }

    if prefs.peso_huecos > 0.0 {
        let gap = hueco_total_minutos(grupos.as_slice());
        let max_h = prefs.max_hueco.unwrap_or(180) as f32;
        let sub = (1.0 - (gap / max_h).min(1.0)).max(0.0);
        score += prefs.peso_huecos * sub;
        peso_total += prefs.peso_huecos;
    }

    if prefs.peso_balance > 0.0 {
        let mins = minutos_por_dia(grupos.as_slice());
        let mean = mins.iter().sum::<u32>() as f32 / mins.len() as f32;
        let var = mins
            .iter()
            .map(|&m| {
                let d = m as f32 - mean;
                d * d
            })
            .sum::<f32>()
            / mins.len() as f32;
        let sub = (1.0 - (var.sqrt() / 120.0).min(1.0)).max(0.0);
        score += prefs.peso_balance * sub;
        peso_total += prefs.peso_balance;
    }

    if prefs.peso_dia > 0.0 {
        let sab = minutos_en_dia(grupos.as_slice(), DiaSemana::Sabado);
        let sub = (1.0 - (sab as f32 / 600.0).min(1.0)).max(0.0);
        score += prefs.peso_dia * sub;
        peso_total += prefs.peso_dia;
    }

    if peso_total > 0.0 {
        score / peso_total
    } else {
        0.5
    }
}

fn minutos_en_dia(grupos: &[&GrupoPrecomp], dia: DiaSemana) -> u32 {
    let mut total = 0u32;
    for g in grupos {
        for s in &g.sesiones {
            if s.dia == dia {
                total += s.duracion_minutos as u32;
            }
        }
    }
    total
}

fn minutos_por_dia(grupos: &[&GrupoPrecomp]) -> [u32; 6] {
    let mut m = [0u32; 6];
    for g in grupos {
        for s in &g.sesiones {
            let d = s.dia.indice_semana();
            if d < 6 {
                m[d as usize] += s.duracion_minutos as u32;
            }
        }
    }
    m
}

fn hueco_total_minutos(grupos: &[&GrupoPrecomp]) -> f32 {
    let mut total_gap = 0u32;
    for day in 0..6u32 {
        let mut intervalos: Vec<(u16, u16)> = Vec::new();
        for g in grupos {
            for s in &g.sesiones {
                if s.dia.indice_semana() == day {
                    intervalos.push((
                        s.hora_inicio_minutos,
                        s.hora_inicio_minutos.saturating_add(s.duracion_minutos),
                    ));
                }
            }
        }
        if intervalos.len() < 2 {
            continue;
        }
        intervalos.sort_by_key(|x| x.0);
        for w in intervalos.windows(2) {
            if w[1].0 > w[0].1 {
                total_gap += (w[1].0 - w[0].1) as u32;
            }
        }
    }
    total_gap as f32
}

fn construir_horario_resultado(materias: &[MateriaPrecomp], e: EntradaScore) -> HorarioResultado {
    let mut ocupado = BitSet::empty();
    let mut incluidas = std::collections::HashSet::new();

    for (mi, sm) in &e.seleccion {
        incluidas.insert(*mi);
        match sm {
            SelMateria::Uno(gi) => {
                if let GruposPrep::Unificado(grupos) = &materias[*mi].grupos {
                    if let Some(g) = grupos.get(*gi) {
                        ocupado = ocupado.union(&g.mask);
                    }
                }
            }
            SelMateria::PorComponente(pairs) => {
                if let GruposPrep::PorComponente(buckets) = &materias[*mi].grupos {
                    for (bi, gi) in pairs {
                        if let Some((_, gs)) = buckets.get(*bi) {
                            if let Some(g) = gs.get(*gi) {
                                ocupado = ocupado.union(&g.mask);
                            }
                        }
                    }
                }
            }
        }
    }

    let mut materias_omitidas = Vec::new();
    let mut notas = Vec::new();

    for (mi, m) in materias.iter().enumerate() {
        if incluidas.contains(&mi) {
            continue;
        }

        let compatible = match &m.grupos {
            GruposPrep::Unificado(grupos) => grupos.iter().any(|g| grupo_es_viable(g, &ocupado)),
            GruposPrep::PorComponente(buckets) => {
                !producto_componentes_valido(buckets, &ocupado).is_empty()
            }
        };

        let motivo = if compatible {
            "No incluida en esta combinación (hay grupos compatibles con el resto)".into()
        } else {
            "Excluida por conflicto de horarios o restricciones con las materias seleccionadas"
                .into()
        };

        notas.push(format!("{} ({}): {}", m.codigo, m.nombre, motivo));
        materias_omitidas.push(MateriaOmitida {
            codigo: m.codigo,
            nombre: m.nombre.clone(),
            motivo,
        });
    }

    if !materias_omitidas.is_empty() {
        notas.insert(
            0,
            format!(
                "Incluye {}/{} materia(s) optimizables.",
                incluidas.len(),
                materias.len()
            ),
        );
    }

    let mut seleccion = Vec::new();
    for (mi, sm) in &e.seleccion {
        let m = &materias[*mi];
        match sm {
            SelMateria::Uno(gi) => {
                if let GruposPrep::Unificado(grupos) = &m.grupos {
                    if let Some(g) = grupos.get(*gi) {
                        seleccion.push(SeleccionGrupo {
                            codigo: m.codigo,
                            nombre: m.nombre.clone(),
                            grupo: g.grupo_num,
                            creditos: g.creditos,
                            componente: None,
                        });
                    }
                }
            }
            SelMateria::PorComponente(pairs) => {
                if let GruposPrep::PorComponente(buckets) = &m.grupos {
                    let base = seleccion.len();
                    for (bi, gi) in pairs {
                        if let Some((comp, gs)) = buckets.get(*bi) {
                            if let Some(g) = gs.get(*gi) {
                                seleccion.push(SeleccionGrupo {
                                    codigo: m.codigo,
                                    nombre: m.nombre.clone(),
                                    grupo: g.grupo_num,
                                    creditos: 0,
                                    componente: Some(comp.clone()),
                                });
                            }
                        }
                    }
                    if let Some(entry) = seleccion.get_mut(base) {
                        entry.creditos = m.creditos;
                    }
                }
            }
        }
    }

    HorarioResultado {
        score: e.score,
        seleccion,
        notas,
        materias_omitidas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Grupo, ModoGruposMateria, TipoComponente};

    fn materia_demo(codigo: u32, grupo_a: (u16, u16), grupo_b: (u16, u16)) -> Materia {
        Materia {
            codigo,
            nombre: format!("Mat {codigo}"),
            creditos: 3,
            prioridad: None,
            orden_lista: None,
            grupos: vec![
                Grupo {
                    numero: 1,
                    cupos_disponibles: 10,
                    sesiones: vec![SesionClase {
                        componente: TipoComponente::Teorica,
                        dia: DiaSemana::Lunes,
                        hora_inicio_minutos: grupo_a.0,
                        duracion_minutos: grupo_a.1,
                        profesor: "PROFE A".into(),
                        salon: "101".into(),
                    }],
                    componente: None,
                },
                Grupo {
                    numero: 2,
                    cupos_disponibles: 10,
                    sesiones: vec![SesionClase {
                        componente: TipoComponente::Teorica,
                        dia: DiaSemana::Martes,
                        hora_inicio_minutos: grupo_b.0,
                        duracion_minutos: grupo_b.1,
                        profesor: "PROFE B".into(),
                        salon: "102".into(),
                    }],
                    componente: None,
                },
            ],
            modo_grupos: ModoGruposMateria::Simple,
        }
    }

    #[test]
    fn encuentra_combinacion_sin_colision() {
        let m1 = materia_demo(1, (540, 120), (540, 120));
        let m2 = materia_demo(2, (780, 120), (780, 120));
        let r = optimizar(
            &[m1, m2],
            Preferencias {
                top_k: Some(10),
                ..Default::default()
            },
        );
        assert!(r.error.is_none());
        assert!(!r.horarios.is_empty());
        assert_eq!(r.horarios[0].seleccion.len(), 2);
    }

    #[test]
    fn excluye_materia_sin_grupos_validos_y_continua() {
        let bloqueada = Materia {
            codigo: 2015174,
            nombre: "Bloqueada".into(),
            creditos: 3,
            prioridad: None,
            orden_lista: None,
            grupos: vec![Grupo {
                numero: 1,
                cupos_disponibles: 0,
                sesiones: vec![SesionClase {
                    componente: TipoComponente::Teorica,
                    dia: DiaSemana::Lunes,
                    hora_inicio_minutos: 540,
                    duracion_minutos: 120,
                    profesor: "X".into(),
                    salon: "1".into(),
                }],
                componente: None,
            }],
            modo_grupos: ModoGruposMateria::Simple,
        };
        let ok = materia_demo(2, (780, 120), (900, 120));
        let r = optimizar(
            &[bloqueada, ok],
            Preferencias {
                top_k: Some(5),
                requerir_cupo: Some(true),
                ..Default::default()
            },
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(!r.horarios.is_empty());
        assert_eq!(r.materias_excluidas.len(), 1);
        assert_eq!(r.materias_excluidas[0].codigo, 2015174);
        assert_eq!(r.horarios[0].seleccion.len(), 1);
        assert_eq!(r.horarios[0].seleccion[0].codigo, 2);
    }
}
