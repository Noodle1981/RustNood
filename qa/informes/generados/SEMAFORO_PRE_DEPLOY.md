# Semáforo Pre-Deploy — 🟡 CONDICIONAL

_Generado: 2026-12-29 · commit ed6db60_

| Compuerta | Puntos | Validados | Reportados | Bloqueados | Críticos pend. | Altos / Gate 1 pend. |
|---|---|---|---|---|---|---|
| Gate 1 — Quality Gate Técnico (Caja Blanca) | 63 | 61 | 0 | 0 | 0 | 2 |
| Gate 2 — Funcional y Resiliencia (NFR / Caja Negra) | 19 | 16 | 0 | 0 | 0 | 2 |

## Gate 1 — Quality Gate Técnico (Caja Blanca)

**🟡 Pendientes Gate 1 (CONDICIONAL) (2):**
- 08-deploy-y-entorno.md → Compilación Release limpia
- 09-control-de-versiones.md → Etiquetar releases con Git tags (0 tags actuales)

## Gate 2 — Funcional y Resiliencia (NFR / Caja Negra)

**🟡 Pendientes de severidad Alta (CONDICIONAL) (2):**
- 11-concurrencia-e-idempotencia.md → Escaneo LAN `/24` no congela la UI ni duplica tareas
- 15-operacion-y-recuperacion.md → Resiliencia sin conexión a Internet o tras proxy corporativo

**ℹ Advertencias Media/Baja (1):**
- 15-operacion-y-recuperacion.md → Estabilidad y bajo consumo en ejecución prolongada
