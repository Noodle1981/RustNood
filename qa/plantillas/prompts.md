# Prompts listos para pegar al agente

> Esta plantilla es genérica y trabaja con **dos compuertas**:
> - **Gate 1 — Caja Blanca:** `qa/caja-blanca/checklists/01…10` (código, arquitectura, seguridad estática, entorno).
> - **Gate 2 — NFR / Caja Negra:** `qa/nfr-caja-negra/checklists/11…15` (concurrencia, idempotencia, integridad, negocio, autorización, recuperación — exige `Evidencia:` real).

## Auditoría completa (Gate 1 + Gate 2)
> Ejecutá **obligatoriamente** una nueva pasada con `node qa/scripts/nueva-pasada.js` (reset total a `0%` en ambas compuertas) y aplicá el protocolo `qa/protocolo-pre-deploy.md` sobre `HEAD`. Usá las skills instaladas en `qa/skills/` para recorrer `qa/caja-blanca/checklists/01…10` (con evidencia `archivo:línea`) y `qa/nfr-caja-negra/checklists/11…15` (ejecutando `node qa/scripts/correr-pruebas.js` solo contra el entorno de pruebas declarado en `qa/alcance-release.md`; nunca producción). **No arrastres `[x]` de pasadas anteriores** sin re-verificar en `HEAD` y **mantené los enunciados de los checklists como criterios neutros** (cierres, fechas y commits van solo en `qa/deuda-tecnica/registro.md`). Compará contra `qa/deuda-tecnica/registro.md`, registrá nuevos hallazgos con columnas `Gate` y `Checklist`, regenerá las tarjetas y corré `node qa/scripts/semaforo.js`. No modifiques código del repo salvo pedido explícito.

## Solo Gate 1 (Caja Blanca)
> Ejecutá **obligatoriamente** `node qa/scripts/nueva-pasada.js --gate=blanca` (reset total a `0%`), corré `node qa/scripts/analizar-complejidad.js` y auditá `qa/caja-blanca/checklists/01…10` desde cero aplicando las skills de `qa/skills/`. **No arrastres `[x]` previos** sin re-verificar en `HEAD` ni escribas `"resuelto en <sha>"` dentro del enunciado del checklist. Marcá `[x]` únicamente ítems 100% verificados en esta pasada, registrá desvíos y cierres en `qa/deuda-tecnica/registro.md` (`AUD-NNN`, Gate `1`, Checklist de origen) y regenerá las tarjetas y el semáforo.

## Solo Gate 2 (NFR / Caja Negra)
> Ejecutá **obligatoriamente** `node qa/scripts/nueva-pasada.js --gate=nfr` (reset total a `0%`, limpiando `Evidencia:` y `Estado: Sin verificar`), corré `node qa/scripts/correr-pruebas.js` contra el entorno de pruebas de `qa/alcance-release.md` y recorré `qa/nfr-caja-negra/checklists/11…15` desde cero. **No arrastres `[x]` ni evidencias viejas**. Marcá `[x]` **únicamente** con `Evidencia:` completa de esta pasada y `Estado: Verificado`. Si un ítem depende de acceso a BD o infraestructura que no tenés, generá un pedido con `qa/plantillas/plantilla-pedido-evidencia.md` y dejalo en `Estado: Reportado`.

## Re-auditoría / Cierre tras correcciones
> Resolvé/verificá los pendientes indicados (o el commit `<sha>`). Al cerrar un ítem que tenga un `AUD-NNN` abierto en `qa/deuda-tecnica/registro.md`, pasalo automáticamente a `Resuelto` con la fecha de cierre. Re-verificá tests y build, actualizá el checklist correspondiente, regenerá las tarjetas (`node qa/scripts/generar-tarjetas-checklists.js --sin-metricas`) y corré `node qa/scripts/semaforo.js` para actualizar `qa/README.md` y `SEMAFORO_PRE_DEPLOY.md`.

## Solo seguridad
> Aplicá las skills de seguridad de `qa/skills/` al código de entrada HTTP, autenticación/autorización y capa de datos del proyecto. Reportá solo hallazgos de confianza alta con evidencia `archivo:línea` y ruta de datos desde la entrada controlable por el atacante.

## Solo base de datos
> Aplicá la skill de base de datos de `qa/skills/` a la capa de servicios y repositorios: consultas sin paginación, `SELECT *`, problemas N+1, SQL crudo no parametrizado e índices faltantes.

## Documentación (OpenAPI + Scalar)
> Recorré `qa/caja-blanca/checklists/10-documentacion.md` y listá cada desfase entre `README.md`, `docs/`, la especificación OpenAPI / Scalar, `.env.example` y el código real.

## Feedback funcional
> Registrá el feedback recibido en `qa/feedback/registro-feedback.md` (`FB-NNN`, origen, texto original, criterio de aceptación) y agregalo al `PEDIDO_DE_CAMBIOS` vigente.
