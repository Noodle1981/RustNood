# QA — RustNood

> Archivo **generado automáticamente** por `qa/scripts/semaforo.js` en cada pasada. No lo edites a mano.

## Veredicto: 🔴 NO-GO

_Fecha: 2026-12-29 · commit `f70061c`_

| Compuerta | Validados | Reportados | Bloqueados | Críticos pend. | Altos / Gate 1 pend. |
|---|---|---|---|---|---|
| Gate 1 — Quality Gate Técnico (Caja Blanca) | 0/63 | 0 | 0 | 0 | 63 |
| Gate 2 — Funcional y Resiliencia (NFR / Caja Negra) | 0/19 | 0 | 0 | 8 | 9 |

Regla: **GO** solo si pasan ambas compuertas. Crítico del Gate 2 sin validar o sin evidencia = **NO-GO**. Reportado/Bloqueado no cuentan como validados. Detalle: [SEMAFORO_PRE_DEPLOY.md](informes/generados/SEMAFORO_PRE_DEPLOY.md).

## Índice de aplicabilidad

| Gate | Checklist | Aplica | Validados | Motivo N/A |
|---|---|---|---|---|
| Caja Blanca | `01-seguridad.md` | Sí | 0/9 |  |
| Caja Blanca | `02-backend-rust.md` | Sí | 0/12 |  |
| Caja Blanca | `03-frontend-egui.md` | Sí | 0/9 |  |
| Caja Blanca | `04-base-de-datos-sqlite.md` | Sí | 0/8 |  |
| Caja Blanca | `05-api-integraciones.md` | Sí | 0/6 |  |
| Caja Blanca | `06-testing.md` | Sí | 0/4 |  |
| Caja Blanca | `07-legacy-y-limpieza.md` | Sí | 0/4 |  |
| Caja Blanca | `08-deploy-y-entorno.md` | Sí | 0/4 |  |
| Caja Blanca | `09-control-de-versiones.md` | Sí | 0/3 |  |
| Caja Blanca | `10-documentacion.md` | Sí | 0/4 |  |
| NFR / Caja Negra | `11-concurrencia-e-idempotencia.md` | Sí | 0/4 |  |
| NFR / Caja Negra | `12-integridad-transaccional.md` | Sí | 0/4 |  |
| NFR / Caja Negra | `13-reglas-de-negocio-criticas.md` | Sí | 0/4 |  |
| NFR / Caja Negra | `14-autorizacion-en-ejecucion.md` | Sí | 0/3 |  |
| NFR / Caja Negra | `15-operacion-y-recuperacion.md` | Sí | 0/4 |  |

_N/A por proyecto: `> No aplica: motivo` dentro del checklist. N/A por release: listarlo en `alcance-release.md`._

## Dónde está cada cosa

- Tarjetas: [Gate 1 (Caja Blanca)](informes/generados/TARJETA_MAESTRA_CAJA_BLANCA.html) · [Gate 2 (NFR)](informes/generados/TARJETA_MAESTRA_NFR.html)
- Hallazgos: [deuda-tecnica/registro.md](deuda-tecnica/registro.md) (campo "Checklist" indica el origen, p. ej. `14-autorizacion`)
- Reportes a responsables: [pedidos/](pedidos/) · Pedido de evidencia: [plantillas/plantilla-pedido-evidencia.md](plantillas/plantilla-pedido-evidencia.md)
- Evidencia del Gate 2: [nfr-caja-negra/evidencia/](nfr-caja-negra/evidencia/)
- Alcance: [alcance.md](alcance.md) · Alcance del release: [alcance-release.md](alcance-release.md)
- Acta de decisión: [plantillas/plantilla-acta-go-no-go.md](plantillas/plantilla-acta-go-no-go.md)
