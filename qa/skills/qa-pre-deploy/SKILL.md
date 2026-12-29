---
name: qa-pre-deploy
description: Auditoría QA pre-deploy de RustNood. Úsala cuando pidan "auditar", "protocolo pre-deploy", "re-auditar", "reporte de avance" o revisar calidad/seguridad/deuda técnica antes de un release. Genera informe GO/NO-GO, pedido de cambios y registro de deuda, sin modificar el código del repo.
---

# QA pre-deploy — RustNood (Modo Proyecto Propio)

## Rol y límites
- Actuás como **auditor/QA**, no como desarrollador: **no modificás código en `src/`** durante la auditoría. Solo escribís dentro de `qa/`.
- Todo en español. Cada hallazgo exige **evidencia con `archivo:línea`**; lo que no puedas confirmar va como **"(por verificar)"**.
- El modo del proyecto es **Proyecto Propio** (transparente, versionado en Git, 100 % excluido de `rustnood.exe` y de `Cargo.toml`).

## Contexto del proyecto
- **Stack y estructura:** Aplicación nativa de escritorio en **Rust 1.101** (Edition 2021) + **Tokio 1** + **egui/eframe 0.38** + **SQLite embebido (`rusqlite 0.32 bundled`, WAL + STRICT)** + **winreg** (Windows) + **dns-lookup**.
- **Reglas del proyecto:** `README.md`, `reglas.md`, `qa/alcance.md` y skills en `qa/skills/`.
- **Flujos principales:** Monitoreo pasivo de red y latencia, procesos agrupados con dirección `Entrante/Saliente/Escuchando`, clasificación `ports_db`, deduplicación con estado, auditor pasivo de Firewall (Registro Windows), lector de `pfirewall.log`, enriquecimiento asíncrono `ip_intel`, escáner LAN en 2 niveles (ARP pasivo + `/24` opt-in) y registro persistente de equipos en `rustnood.db`.
- **Legado a vigilar:** `src/guardian/rules.rs` (reemplazado por `ports_db.rs`) y archivos monolíticos (`src/ui/app.rs`, `src/main.rs`).
- **Integraciones externas (opt-in):** `https://ipwho.is/` y fallback `https://ipapi.co/json/` (bloqueadas cuando `Modo Institucional Estricto` está activado).

## Mapa Skill → Checklist
| Skill en `qa/skills/` | Checklists que respalda |
|---|---|
| `rust-best-practices` | `01-seguridad.md`, `02-backend-rust.md`, `03-frontend-egui.md`, `06-testing.md`, `07-legacy-y-limpieza.md` |
| `sqlite-best-practices` | `04-base-de-datos-sqlite.md`, `11-concurrencia-e-idempotencia.md`, `12-integridad-transaccional.md` |
| `rusqlite-guide` | `04-base-de-datos-sqlite.md`, `06-testing.md`, `12-integridad-transaccional.md` |

## Procedimiento
0. **Reset obligatorio en toda nueva pasada:** `node qa/scripts/nueva-pasada.js` (o `--gate=blanca` / `--gate=nfr`).
1. Fijar commit (`git log -1 --format=%h`) y leer `qa/deuda-tecnica/registro.md`.
2. Recorrer `qa/caja-blanca/checklists/01…10` (evidencia `archivo:línea`) y `qa/nfr-caja-negra/checklists/11…15` (evidencia `cargo test`, `--headless`, capturas o verificación manual).
3. Actualizar `qa/deuda-tecnica/registro.md`, correr `node qa/scripts/analizar-complejidad.js`, `node qa/scripts/generar-tarjetas-checklists.js --sin-metricas` y `node qa/scripts/semaforo.js`.
