# Registro de Deuda Técnica (fuente de verdad)

Los IDs **no cambian** entre auditorías. Estados: Abierto · En progreso · Parcial · Resuelto · Discutido · Riesgo aceptado · Regresión.
Alcance vigente: ver `alcance.md` (y `alcance-release.md` para el release). Última actualización: 2026-12-29 · commit `f70061c`.

**Checklist** = archivo de origen del hallazgo, por su número (`01`–`10` Gate 1 · `11`–`15` Gate 2), p. ej. `03-frontend-egui`. Permite cruzar cada `AUD-NNN` / `FB-NNN` con el checklist exacto.

| ID | Sev. | Gate | Checklist | Área | Título | Regla | Detectado | Estado | Cierre | Tarea |
|---|---|---|---|---|---|---|---|---|---|---|
| AUD-001 | Alta | 1 | 03-frontend-egui | UI | `src/ui/app.rs` supera umbral crítico (1428 lín > 700) | Modularidad UI egui | 2026-12-29 | Resuelto | 2026-12-29 | Extraídos `widgets.rs`, `processes_view.rs`, `performance_view.rs`, `alerts_view.rs`, `settings_view.rs` y `lan_topology.rs` (`app.rs` = 338 lín, 0 críticos en `src/ui/`) |
| AUD-002 | Alta | 1 | 02-backend-rust | Motor | `src/main.rs` supera umbral crítico (791 lín > 550) | Separación de arranque y bucle Tokio | 2026-12-29 | Resuelto | 2026-12-29 | Extraído a `src/core/engine_loop.rs` y `src/core/cmd_handler.rs` (`main.rs` = 128 lín) |
| AUD-003 | Media | 1 | 04-base-de-datos-sqlite | Storage | `src/storage/db.rs` supera umbral crítico (666 lín > 650) | Repositorios cohesivos | 2026-12-29 | Resuelto | 2026-12-29 | Dividido en `db.rs`, `records.rs`, `repos.rs` y `db_tests.rs` (0 críticos en `src/storage/`) |
| AUD-004 | Media | 1 | 02-backend-rust | Guardián | `ports_db.rs` (613 lín) y `engine.rs` (593 lín) sobre umbral crítico | Complejidad modular | 2026-12-29 | Resuelto | 2026-12-29 | Separado en `ports_catalog.rs`, `ports_db.rs` (237 lín), `engine_tests.rs`, `firewall_recs.rs`, `arp.rs` y `lan_models.rs` (0 críticos) |
| AUD-005 | Baja | 1 | 07-legacy-y-limpieza | Limpieza | `src/guardian/rules.rs` legado y 10 warnings `dead_code` | Cero código muerto / clippy limpio | 2026-12-29 | Resuelto | 2026-12-29 | Eliminado `rules.rs` obsoleto y 0 warnings en `cargo clippy --all-targets -- -D warnings` |
| AUD-006 | Baja | 1 | 09-control-de-versiones | Git | Repositorio sin tags semánticos de versión (0 tags) | Etiquetado de releases | 2026-12-29 | Abierto | — | Crear tag `v0.2.0` al validar el release |

## Notas privadas para fases futuras (no se auditan hoy)
- Fase 2: Integración del Agente Investigador IA externo que consume `rustnood_events.jsonl` y devuelve `AgentVerdict`.
- Evaluar `cargo-audit` / `cargo-deny` en CI para auditoría automática de crates.

## Historial de auditorías
| # | Fecha | Commit | Alcance | Semáforo | Críticas | Altas | Medias | Bajas | Resueltas |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 2026-12-29 | `f70061c` | Setup inicial QA Desktop RustNood v0.2.0 | Pendiente de pasada | 0 | 2 | 2 | 2 | 0 |
