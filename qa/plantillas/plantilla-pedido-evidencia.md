# Pedido de evidencia al responsable — <AAAA-MM-DD>

> Úsalo cuando no tenés acceso a la base de datos, a la infraestructura o a los logs. Cada pedido se vincula a un ítem del checklist (estado `Reportado` hasta recibir respuesta) y la respuesta se adjunta en `qa/nfr-caja-negra/evidencia/`.

- **Proyecto / entorno:** <nombre> / <entorno de pruebas>
- **Dirigido a:** <responsable / rol>
- **Emitido por:** <QA>
- **Fecha límite de respuesta:** <fecha>

## Pedidos

| # | Ítem de checklist | Qué necesito (resultado esperado) | Cómo obtenerlo (solo lectura) | Estado |
|---|---|---|---|---|
| E-01 | `12-integridad-transaccional` · Rollback ante falla | Confirmar que no quedaron filas huérfanas tras forzar el error en `<operación>` el `<fecha/hora>` | Consulta de **solo lectura**, p. ej. `SELECT COUNT(*) FROM <tabla> WHERE <condición>;` (devolver el resultado y la captura) | ⬜ Pendiente |
| E-02 | `15-operacion-y-recuperacion` · Backup con restore probado | Evidencia fechada de un restore exitoso en otro entorno | Log o acta del restore | ⬜ Pendiente |
| E-03 | `11-concurrencia-e-idempotencia` · Carrera por cupo | Cantidad de registros del recurso `<X>` tras ejecutar la prueba `<test>` | Conteo por recurso (solo lectura) | ⬜ Pendiente |

## Reglas
- Solo consultas de **lectura**; nunca modificar datos de producción.
- Pedir datos anonimizados cuando haya información personal.
- Al recibir la respuesta: guardarla en `evidencia/`, completar `Evidencia:` del ítem y cambiar `Estado:` a `Verificado` (y tildar `[x]`) o registrar el hallazgo (`AUD-NNN`) si el resultado no es el esperado.
