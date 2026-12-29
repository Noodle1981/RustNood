# Prompt Maestro de Auditoría QA Pre-Deploy (2 Compuertas)

> **Uso exclusivo del auditor:** Copiá y pegá el siguiente bloque en tu asistente de IA en la raíz del proyecto para ejecutar una auditoría completa de Gate 1 + Gate 2 y generar los informes ejecutivos.

---

```markdown
Ejecutá una AUDITORÍA INTEGRAL PRE-DEPLOY sobre el commit actual (`HEAD`) del proyecto {{PROYECTO}}, aplicando las skills de `qa/skills/`, las reglas arquitectónicas de complejidad, los 10 checklists de Gate 1 (`qa/caja-blanca/checklists/01..10`) y los 5 checklists de Gate 2 (`qa/nfr-caja-negra/checklists/11..15`).

### 1. REGLAS ARQUITECTÓNICAS (GATE 1 — CAJA BLANCA)
- Ejecutá `node qa/scripts/analizar-complejidad.js` para obtener el escaneo de código y reportar:
  a) Vistas monolíticas frontend que superen el umbral configurado (ej. > 500 líneas) y qué subcomponentes/partials extraer.
  b) Controladores/routers pesados (> 200 líneas) o con acceso directo a la base de datos.

### 2. APLICACIÓN DE SKILLS EN `qa/skills/`
{{SKILLS}}

### 3. RECORRIDO DE AMBAS COMPUERTAS
- **Paso obligatorio al iniciar toda nueva pasada:** ejecutar `node qa/scripts/nueva-pasada.js` (o `--gate=blanca` / `--gate=nfr` por separado) para destildar el 100% a `[ ]` y limpiar `Evidencia:` / `Estado: Sin verificar` en Gate 2. **Prohibido arrastrar `[x]` de auditorías anteriores** sin re-verificar o testear sobre `HEAD`.
- **Enunciados neutros:** conservar el texto de cada ítem del checklist como criterio verificable (no reescribirlo como `"resuelto en <sha>"`); los cierres, fechas y commits se registran únicamente en `qa/deuda-tecnica/registro.md`.
- **Gate 1 (`qa/caja-blanca/checklists/01..10`):** verificá cada ítem contra el código real actual, pruebas unitarias y build. Tildá `[x]` únicamente con evidencia verificada (`archivo:línea`) en esta pasada.
- **Gate 2 (`qa/nfr-caja-negra/checklists/11..15`):** ejecutá `node qa/scripts/correr-pruebas.js` solo contra el entorno de pruebas declarado en `qa/alcance-release.md`. Tildá `[x]` **únicamente** con `Evidencia:` real y `Estado: Verificado`. Un `skip` no es evidencia. Lo que requiera BD/infra sin acceso se pide con `qa/plantillas/plantilla-pedido-evidencia.md` (`Estado: Reportado`).

### 4. ENTREGABLES REQUERIDOS (SIN MODIFICAR CÓDIGO DEL REPO)
1. **Actualizar `qa/deuda-tecnica/registro.md`:** incorporá cada hallazgo nuevo con ID correlativo (`AUD-NNN`), severidad, **Gate** (`1` o `2`), **Checklist** de origen, área, evidencia exacta, riesgo y criterio de aceptación. Cuando un hallazgo se cierre, pasalo a **`Resuelto`** con la fecha de cierre (nunca borrar filas).
2. **Generar Informe Markdown y HTML (si corresponde):** creá `qa/informes/INFORME_DEPLOY_Y_AVANCE_<fecha>.md` y compilalo con `node qa/scripts/generar-informe-deploy.js`.
3. **Actualizar Tarjetas Maestras y Semáforo combinado:** ejecutá `node qa/scripts/generar-tarjetas-checklists.js --sin-metricas` y `node qa/scripts/semaforo.js` (actualiza `TARJETA_MAESTRA_CAJA_BLANCA.html`, `TARJETA_MAESTRA_NFR.html`, `SEMAFORO_PRE_DEPLOY.md` y `qa/README.md`).
4. **Emitir Pedido de Cambios (si hay pendientes):** creá `qa/pedidos/PEDIDO_DE_CAMBIOS_<fecha>.md` priorizado para el equipo.
```
