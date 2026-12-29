# Prompt Maestro de Auditoría QA Pre-Deploy (2 Compuertas — RustNood)

```markdown
Ejecutá una AUDITORÍA INTEGRAL PRE-DEPLOY sobre el commit actual (`HEAD`) del proyecto RustNood, aplicando las skills de `qa/skills/`, las reglas arquitectónicas de complejidad, los 10 checklists de Gate 1 (`qa/caja-blanca/checklists/01..10`) y los 5 checklists de Gate 2 (`qa/nfr-caja-negra/checklists/11..15`).

### 1. REGLAS ARQUITECTÓNICAS (GATE 1 — CAJA BLANCA)
- Ejecutá `node qa/scripts/analizar-complejidad.js` para auditar:
  a) Vistas `egui` en `src/ui/` que superen 450 líneas (crítico > 700) y qué submódulos extraer.
  b) Módulos del motor (`src/main.rs`, `src/monitor/`, `src/guardian/`) que superen 350 líneas (crítico > 550) o accedan directo a SQL fuera de `src/storage/`.
  c) Capa `src/storage/` (> 400 líneas).

### 2. APLICACIÓN DE SKILLS EN `qa/skills/`
- `qa/skills/rust-best-practices/SKILL.md`
- `qa/skills/sqlite-best-practices/SKILL.md`
- `qa/skills/rusqlite-guide/SKILL.md`
- `qa/skills/qa-pre-deploy/SKILL.md`

### 3. RECORRIDO DE AMBAS COMPUERTAS
- Reset limpio antes de empezar: `node qa/scripts/nueva-pasada.js`.
- Gate 1 (`01..10`): verificar contra código real, `cargo test`, `cargo clippy` y `cargo build --release`.
- Gate 2 (`11..15`): exigir `Evidencia:` real (`cargo test`, `--headless --ticks 3`, captura/verificación manual) y `Estado: Verificado`.

### 4. ENTREGABLES REQUERIDOS
1. Actualizar `qa/deuda-tecnica/registro.md` (`AUD-NNN`).
2. Ejecutar `node qa/scripts/generar-tarjetas-checklists.js --sin-metricas` y `node qa/scripts/semaforo.js`.
```
