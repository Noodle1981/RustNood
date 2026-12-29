# 🤖 Guía y Prompt de QA para RustNood (Software Nativo Rust)

Este documento guía al equipo de desarrollo y a los asistentes de IA para trabajar con el sistema de calidad de **dos compuertas** adaptado a **RustNood** (Rust + `egui` + SQLite), sin empaquetar jamás ningún archivo de `qa/` en `rustnood.exe`.

---

## 💡 ¿Cómo se complementan las Tarjetas HTML y los Checklists Markdown?

* **Tableros visuales:** abrí en tu navegador **`qa/informes/generados/TARJETA_MAESTRA_CAJA_BLANCA.html`** (Gate 1 — código y arquitectura Rust/SQLite) y **`qa/informes/generados/TARJETA_MAESTRA_NFR.html`** (Gate 2 — resiliencia, privilegios y persistencia). El veredicto combinado vive en **`qa/README.md`**.
* **Fuente de verdad para la IA:** `qa/caja-blanca/checklists/` (`01`–`10`) y `qa/nfr-caja-negra/checklists/` (`11`–`15`).

---

## 📋 Prompt para pasarle a tu Asistente de IA

```markdown
Actuá como desarrollador senior en Rust de este proyecto: RustNood (Stack: Rust 1.101 + Tokio + egui/eframe 0.38 + SQLite rusqlite bundled + winreg).

Tu objetivo es resolver los requerimientos de QA asignados.

### 1. FUENTE DE VERDAD
Leé el archivo de checklist correspondiente en:
- **Gate 1 — Caja Blanca (`qa/caja-blanca/checklists/`):**
  - `01-seguridad.md`
  - `02-backend-rust.md`
  - `03-frontend-egui.md`
  - `04-base-de-datos-sqlite.md`
  - `05-api-integraciones.md`
  - `06-testing.md`
  - `07-legacy-y-limpieza.md`
  - `08-deploy-y-entorno.md`
  - `09-control-de-versiones.md`
  - `10-documentacion.md`
- **Gate 2 — NFR / Caja Negra (`qa/nfr-caja-negra/checklists/`):**
  - `11-concurrencia-e-idempotencia.md`
  - `12-integridad-transaccional.md`
  - `13-reglas-de-negocio-criticas.md`
  - `14-autorizacion-en-ejecucion.md`
  - `15-operacion-y-recuperacion.md`

### 2. TAREA A RESOLVER
Quiero que resuelvas el/los siguiente(s) punto(s):
👉 [ESCRIBÍ ACÁ EL ÍTEM, `AUD-NNN` O CHECKLIST QUE QUERÉS RESOLVER]

### 3. REGLAS ESTRICTAS DE IMPLEMENTACIÓN
1. **Rust idiomático y seguro:** Cero `unwrap()`/`expect()` en producción, cero `unsafe` innecesario, preferir `&str`/`Cow` frente a `.clone()` en bucles calientes.
2. **Persistencia encapsulada en SQLite:** Todo acceso SQL vive exclusivamente en `src/storage/` usando `rusqlite` parametrizado (`params!`), `WAL`, `STRICT` y `busy_timeout`.
3. **Modularidad UI (`egui`) y Motor (`Tokio`):** Evitar archivos monolíticos (`src/ui/` < 450 lín, `src/monitor`/`guardian` < 350 lín); cero I/O bloqueante en el hilo gráfico.
4. **Verificación obligatoria:** Correr `cargo test`, `cargo clippy --all-targets` y `cargo run -- --headless --ticks 3`.

### 4. CIERRE Y ACTUALIZACIÓN
1. Mostrame un resumen conciso de los archivos modificados y la solución aplicada.
2. Tildá `- [x]` únicamente lo verificado en el commit actual (en Gate 2 exigí `Evidencia:` real y `Estado: Verificado`).
3. Si el ítem tenía un `AUD-NNN` abierto en `qa/deuda-tecnica/registro.md`, pasalo a **`Resuelto`** con fecha.
4. Ejecutá `node qa/scripts/analizar-complejidad.js`, `node qa/scripts/generar-tarjetas-checklists.js --sin-metricas` y `node qa/scripts/semaforo.js`.
```
