# Algoritmo de creación de horarios

KursLogic genera horarios **en el navegador** (Rust → WebAssembly). El servidor
solo entrega catálogo/oferta/cupos; **no combina** grupos.

Código fuente: [`apps/combinador-wasm`](../apps/combinador-wasm).

---

## Idea en una frase

Explorar combinaciones de grupos (DFS + backtracking), descartar choques con
máscaras de bits, y quedarse con el **Top-K** mejor puntuado según preferencias.

---

## Pipeline

```text
Materias JSON + Preferencias JSON
        │
        ▼
  Preproceso por grupo
  · BitSet semanal (slots de 5 min)
  · Descarte duro (vetos, días, bloqueos, cupo)
        │
        ▼
  Ordenar materias por menor fan-out
  (las más restrictivas primero → podar antes)
        │
        ▼
  DFS / backtracking
  · Si (ocupado & mask) != 0 → poda (choque)
  · Restricciones duras: huecos, min/máx créditos…
        │
        ▼
  Score blando (pesos configurables)
        │
        ▼
  Min-heap de tamaño K  →  Top-K horarios
```

---

## Detección de choques (`bitset.rs`)

| Concepto | Valor |
|----------|--------|
| Resolución | 1 bit = **5 minutos** |
| Día | Lun–Sáb |
| Slots/día | 288 |
| Colisión | `(A & B) != 0` palabra a palabra (`u64`) |

Cada grupo se convierte en una máscara fija. En el DFS, unir máscaras es un OR;
comprobar choque es un AND. El costo es **O(1)** respecto al número de sesiones
(todo va precomputado).

---

## Restricciones

### Duras (invalídan o podan)

- Solape de sesiones o con franjas bloqueadas por el estudiante  
- Días no permitidos  
- Profesores vetados  
- Cupo requerido (`requerir_cupo`)  
- Límites `min_materias` / `max_materias` / `min_creditos` / `max_creditos`  
- `max_hueco_minutos` entre clases del mismo día (si está definido)

### Blandas (solo afectan el score)

Pesos típicos 0–10:

| Peso | Qué favorece |
|------|----------------|
| `peso_profesor` | Favoritos / evita no preferidos |
| `peso_franja` | Mañana / tarde / noche |
| `peso_dia` | Distribución en la semana |
| `peso_huecos` | Menos huecos muertos |
| `peso_balance` | Carga más pareja entre días |
| `peso_cupos` | Grupos con más cupos |

El score final es un promedio ponderado de esos términos.

---

## Top-K y límites

- `top_k`: cuántos horarios devolver (p. ej. 10–100).  
- `max_nodos_explorados`: tope de nodos DFS para no congelar el navegador.  
- El heap guarda los mejores K; un candidato solo entra si mejora al peor del heap.

---

## API WASM

```text
optimizar_horarios(materias_json: string, preferencias_json: string) → string
```

Salida: JSON `ResultadoOptimizacion` con `horarios`, métricas de exploración y
mensajes de error / materias omitidas.

Ver contratos en [`models.rs`](../apps/combinador-wasm/src/models.rs) y los
JSON de [`examples/`](../examples/).

---

## Cómo probar sin UI

```powershell
cargo test -p sia_combinador_wasm
```

O compilar a WASM:

```powershell
wasm-pack build apps/combinador-wasm --target web --out-dir pkg --release
```

---

## Qué no incluye este documento

- Cómo se obtienen cupos del SIA (scraper / Lambda)  
- Orquestador, almacenamiento en nube o autenticación  

Esos componentes viven en el monorepo privado de despliegue y **no** se publican
aquí para no exponer infraestructura ni credenciales.
