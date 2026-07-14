# Diagramas UML — KursLogic (vista pública)

Documentación visual **sin datos de infraestructura privada**. Para el detalle del
motor, ver también [`ALGORITMO.md`](../ALGORITMO.md).

> Renderizado: GitHub, VS Code (Mermaid) o [mermaid.live](https://mermaid.live).

---

## 1. Casos de uso (estudiante)

```mermaid
flowchart TB
    Estudiante((Estudiante))

    subgraph Sistema["«Sistema» KursLogic"]
        UC1[Seleccionar plan / materias]
        UC2[Configurar preferencias y bloqueos]
        UC3[Generar horarios]
        UC4[Comparar / guardar favoritos]
        UC5[Exportar respaldo]
    end

    Estudiante --> UC1
    Estudiante --> UC2
    Estudiante --> UC3
    Estudiante --> UC4
    Estudiante --> UC5

    UC3 -.->|«include»| UC1
    UC3 -.->|«include»| UC2
    UC4 -.->|«include»| UC3
```

---

## 2. Componentes (vista lógica)

```mermaid
flowchart TB
    subgraph Cliente["Navegador"]
        UI["«component» Frontend"]
        COMB["«component» combinador-wasm<br/>(este repositorio)"]
        UI --> COMB
    end

    subgraph Datos["Fuentes de datos (externas a este repo)"]
        CAT["Catálogo / oferta de grupos"]
        CUP["Cupos (opcional, en vivo)"]
    end

    CAT --> UI
    CUP -.-> UI
```

El **combinador** no habla con el SIA: solo recibe JSON ya resuelto.

---

## 3. Paquetes del motor WASM

```mermaid
flowchart LR
    LIB["lib.rs<br/>optimizar_horarios"]
    MOD["models.rs<br/>JSON in/out"]
    BIT["bitset.rs<br/>máscaras 5 min"]
    CORE["combinador.rs<br/>DFS + Top-K"]

    LIB --> CORE
    CORE --> BIT
    CORE --> MOD
    LIB --> MOD
```

---

## 4. Secuencia: generar horarios

```mermaid
sequenceDiagram
    actor E as Estudiante
    participant UI as Frontend
    participant W as combinador-wasm

    E->>UI: Materias + preferencias
    UI->>W: optimizar_horarios(JSON, JSON)
    Note over W: Preproceso BitSet<br/>DFS + poda<br/>Score + Top-K
    W-->>UI: ResultadoOptimizacion
    UI-->>E: Lista de horarios
```

---

## 5. Clases conceptuales del contrato JSON

```mermaid
classDiagram
    class Materia {
      +u32 codigo
      +String nombre
      +u8 creditos
      +Grupo[] grupos
      +prioridad?
      +orden_lista?
    }
    class Grupo {
      +u8 numero
      +u16 cupos_disponibles
      +SesionClase[] sesiones
    }
    class SesionClase {
      +TipoComponente componente
      +DiaSemana dia
      +u16 hora_inicio_minutos
      +u16 duracion_minutos
    }
    class Preferencias {
      +top_k?
      +pesos blandos
      +bloqueos duros
    }
    class ResultadoOptimizacion {
      +HorarioResultado[] horarios
      +nodos_explorados
      +soluciones_validas
    }

    Materia "1" *-- "*" Grupo
    Grupo "1" *-- "*" SesionClase
    Preferencias ..> ResultadoOptimizacion : alimentan
    Materia ..> ResultadoOptimizacion : alimentan
```

---

## 6. Actividad del DFS (simplificado)

```mermaid
flowchart TD
    A[Ordenar materias por fan-out] --> B[Nivel i: probar grupo]
    B --> C{¿Choque bitset?}
    C -->|sí| D[Poda / siguiente grupo]
    C -->|no| E{¿Última materia?}
    E -->|no| F[OR máscara y profundizar]
    F --> B
    E -->|sí| G{¿Pasa filtros duros?}
    G -->|no| D
    G -->|sí| H[Calcular score → heap Top-K]
    D --> B
```
