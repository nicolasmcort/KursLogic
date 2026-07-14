# KursLogic

Motor de **combinación de horarios académicos** en **Rust → WebAssembly**, pensado
para estudiantes de la Universidad Nacional de Colombia.

> Sitio en producción: [kurslogic.com](https://kurslogic.com)  
> Licencia: [MIT](LICENSE)

Este repositorio público incluye el **corazón algorítmico** y documentación.
**No** incluye orquestador, scrapers del SIA, credenciales ni configuración de
infraestructura (ver [SECURITY.md](SECURITY.md)).

---

## ¿Qué hay aquí?

```text
KursLogic/
├── LICENSE
├── README.md
├── SECURITY.md
├── Cargo.toml                 # workspace mínimo
├── apps/combinador-wasm/      # DFS + bitsets + Top-K
├── docs/
│   ├── ALGORITMO.md           # explicación del motor
│   ├── ARQUITECTURA.md        # vista conceptual (sanitizada)
│   └── diagramas/
│       └── DIAGRAMAS_UML.md   # Mermaid
├── examples/                  # JSON de demo (sin datos reales)
└── brand/                     # isotipos / favicon
```

| Doc | Contenido |
|-----|-----------|
| [docs/ALGORITMO.md](docs/ALGORITMO.md) | Cómo se generan los horarios |
| [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md) | Capas cliente vs backend |
| [docs/diagramas/DIAGRAMAS_UML.md](docs/diagramas/DIAGRAMAS_UML.md) | UML Mermaid |

---

## Requisitos

- [Rust](https://rustup.rs/) (edición 2021+)
- Opcional: [`wasm-pack`](https://rustwasm.github.io/wasm-pack/) para build web

---

## Inicio rápido

```powershell
# Desde la raíz de este repo
cargo test -p sia_combinador_wasm
```

Compilar WASM para usarlo desde JS:

```powershell
wasm-pack build apps/combinador-wasm --target web --out-dir pkg --release
```

Entrada / salida: ver `examples/materias_demo.json`,
`examples/preferencias_demo.json` y `apps/combinador-wasm/src/models.rs`.

API expuesta a JavaScript:

```js
import init, { optimizar_horarios } from "./pkg/sia_combinador_wasm.js";
await init();
const resultJson = optimizar_horarios(materiasJson, preferenciasJson);
```

---

## Algoritmo (resumen)

1. Precomputar máscaras bitwise por grupo (slots de **5 minutos**).  
2. Ordenar materias por menor fan-out.  
3. DFS + backtracking: poda si hay choque `(ocupado & mask) != 0`.  
4. Score con preferencias blandas; conservar **Top-K**.

Detalle: [docs/ALGORITMO.md](docs/ALGORITMO.md).

---

## Marca

Isotipos en [`brand/`](brand/). KursLogic es una herramienta académica **no
oficial** de la Universidad Nacional de Colombia.

---

## Contribuciones

Issues y PRs orientados al motor, docs o ejemplos son bienvenidos. Mantén el
diff libre de secretos y de dependencias del monorepo privado de despliegue.

---

## Aviso académico

KursLogic / este software se ofrece “tal cual”, sin garantía de que los
horarios generados coincidan con la oferta oficial del SIA en un momento dado.
Verifica siempre en el portal institucional antes de matricular.
