# 06 — Testing y Calidad de Código (`cargo test` / `clippy`)

> Gate 1 (Caja Blanca) — Cobertura unitaria, pruebas en memoria SQLite y humo headless.

- [x] **Suite unitaria completa verde**: Ejecutar `cargo test` y confirmar 100 % de pruebas aprobadas (incluyendo `storage::db`, `guardian::ports_db`, `guardian::firewall_advisor`, `guardian::engine`, `monitor::connections`, `monitor::firewall_drops`, `monitor::lan_scanner`, `monitor::oui_db`).
- [x] **Pruebas SQLite aisladas en memoria**: Verificar que todos los tests de `src/storage/db.rs` usan `Connection::open_in_memory()` sin crear ni mutar `rustnood.db` en disco.
- [x] **Prueba de integración `--headless`**: Ejecutar `cargo run -- --headless --ticks 3` y confirmar que arranca sin errores, lee reglas del Firewall, descubre vecinos ARP y genera métricas reales.
- [x] **Análisis estático `cargo clippy`**: Ejecutar `cargo clippy --all-targets` y resolver o justificar los warnings de código muerto / rendimiento (`redundant_clone`, `large_enum_variant`, `needless_collect`).
