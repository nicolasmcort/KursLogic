# Arquitectura (vista pública)

Documento **sanitizado**: describe el diseño conceptual de KursLogic sin IPs,
cuentas cloud, secretos ni scripts de despliegue.

La aplicación en producción para estudiantes UNAL está en [kurslogic.com](https://kurslogic.com).

---

## Capas

```mermaid
flowchart TB
  subgraph Browser["Navegador"]
    UI["UI React"]
    WASM["combinador-wasm<br/>(este repo)"]
    UI --> WASM
  end

  subgraph Edge["Edge / estáticos"]
    STATIC["UI + catálogos JSON"]
  end

  subgraph Backend["Backend de oferta (privado)"]
    API["API de catálogo / cupos / auth"]
  end

  UI -->|HTTP| STATIC
  UI -->|HTTP| API
  API -.->|datos académicos| UI
```

| Capa | Rol | ¿En este repo? |
|------|-----|----------------|
| **combinador-wasm** | Genera Top-K de horarios válidos | Sí |
| UI | Preferencias, rejilla, resultados | No (solo referencias) |
| Backend | Catálogo, oferta, cupos, sesión | No |

---

## Flujo de “Generar horarios”

1. El estudiante elige materias y preferencias en la UI.  
2. La UI arma JSON de materias (con grupos/sesiones) y preferencias.  
3. `optimizar_horarios` corre **en el hilo del cliente** (WASM).  
4. Se muestran los horarios del Top-K; el servidor no participa en la combinación.

Por eso el algoritmo puede abrirse en MIT sin publicar el raspado del SIA ni la
configuración del orquestador.

---

## Separación de seguridad

| Público (este repo) | Privado (no incluido) |
|---------------------|------------------------|
| Motor WASM + docs | Claves AWS / Cloudflare / Google client |
| Diagramas conceptuales | Endpoints e IPs de infraestructura |
| Ejemplos JSON sintéticos | Credenciales, `.pem`, env de producción |
| Marca KursLogic | Datos reales de estudiantes |

Si contribuyes, **no** abras PRs con secrets, `.env` reales o endpoints internos.
