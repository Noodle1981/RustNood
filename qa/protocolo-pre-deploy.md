# Protocolo Pre-Deploy (QA)

## Cuándo
Antes de cada deploy a **PRODUCCIÓN**. Para entornos de prueba/staging se aplica la versión corta (pasos 1, 2 y 5).

## Semáforo
- 🔴 **NO-GO:** algún hallazgo **Crítico** abierto (autenticación/RBAC, secretos, base de datos o build roto), o dependencias/lockfile sin verificar.
- 🟡 **GO con riesgos:** hay hallazgos **Altos** abiertos con plan y fecha, sin Críticos.
- 🟢 **GO:** solo Medios/Bajos.
- La seguridad crítica es **bloqueante automática** en producción.

## Pasos
1. **Fijar el commit** a evaluar (`git log -1 --format=%h`) y actualizar el repositorio (`git pull`).
1 bis. **Reset obligatorio de la nueva pasada:** ejecutar `node qa/scripts/nueva-pasada.js` (o `--gate=blanca` / `--gate=nfr` si aplica una sola compuerta) para arrancar desde **0%** (`[ ]`, con `Evidencia:` limpia y `Estado: Sin verificar` en Gate 2). No arrastrar `[x]` de auditorías anteriores.
2. **Auditar** con el agente y las skills personales (ver `plantillas/prompts.md`), recorriendo `caja-blanca/checklists/01…10` dentro del alcance definido en `alcance.md`.
3. **Comparar** contra `deuda-tecnica/registro.md`: Resuelto / Parcial / No resuelto / Nuevo / Regresión.
4. **Redactar** `informes/AUDITORIA_<fecha>_<sha>.md` (y su `.html` imprimible). Actualizar el registro.
5. **Emitir** `pedidos/PEDIDO_DE_CAMBIOS_<fecha>.md` con lo pendiente y entregarlo al equipo.
6. **Pruebas manuales** de los ítems de UI/flujo (`nfr-caja-negra/pruebas-manuales/`), siempre en un entorno de prueba aislado.
7. **Gate 2 (NFR / caja negra)**: recorrer `nfr-caja-negra/checklists/11…15` ejecutando `node qa/scripts/correr-pruebas.js` (pruebas automatizadas) y las pruebas manuales; cada ítem se tilda **solo con evidencia**. Lo que requiera base de datos o infraestructura se pide al responsable con `plantillas/plantilla-pedido-evidencia.md` (estado `Reportado`).
8. **Veredicto** y reporte de avance (`REPORTE_AVANCE`) a jefatura.

## Compuerta 2 en el semáforo
- El semaforo combinado (`node qa/scripts/semaforo.js`) exige pasar **ambas** compuertas.
- Ítem de severidad **Crítica** del Gate 2 sin validar (o tildado sin evidencia) = 🔴 **NO-GO**.
- Ítems **Altos** pendientes, o pendientes del Gate 1 = 🟡 **GO con riesgos**.
- `Reportado` y `Bloqueado` (a la espera de un responsable) **no cuentan como validados**.

## Reglas
- **Nunca arrastrar `[x]` ni asumir válido un archivo sin re-verificarlo en el commit actual (`HEAD`).**
- **Mantener los ítems de los checklists como criterios verificables neutros** (no escribir `"resuelto en <sha>"` dentro del enunciado del checklist); los cierres, fechas y commits van únicamente en `deuda-tecnica/registro.md`.
- Un ítem pasa a **Resuelto** solo si cumple su criterio de aceptación en el commit re-auditado.
- Las discrepancias se registran como **Discutido** o **Riesgo aceptado** (con nombre y fecha); nunca se borran.
- Nunca ejecutar pruebas que creen datos o llamen a servicios externos reales contra producción.
