# 07 — Código Muerto, Legado y Limpieza

> Gate 1 (Caja Blanca) — Limpieza de warnings, módulos obsoletos y artefactos temporales.

- [ ] **Eliminar código legado de `src/guardian/rules.rs`**: `exposed_port_severity` y `exposed_port_reason` fueron reemplazados por `ports_db.rs` y generan warnings `dead_code`; eliminar el módulo obsoleto o integrarlo limpiamente.
- [ ] **Resolver los 10 warnings del compilador**: Limpiar campos/métodos sin uso reportados por `rustc` (`LanDevice::{first_seen, last_seen}`, `ActiveAlert::first_seen`, `PortIntel::description`, `ExposureKind::label`, `SecurityStatus::label`, `Storage::get_setting`) mostrándolos en la UI o eliminándolos si son redundantes.
- [ ] **Limpieza de `reglas.md`**: Revisar si las notas de diseño ya implementadas en `reglas.md` deben archivarse en `docs/` o resumirse en `README.md`.
- [ ] **Sin archivos temporales versionados**: Confirmar que `rustnood.db*`, `rustnood_events.jsonl` y `/target/` permanecen ignorados en `.gitignore`.
