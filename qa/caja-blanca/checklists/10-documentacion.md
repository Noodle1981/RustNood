# 10 — Documentación del Proyecto

> Gate 1 (Caja Blanca) — Alineación entre código real y `README.md`.

- [ ] **Actualizar `README.md` con los nuevos módulos**: Documentar la estructura real actual (`src/storage/db.rs`, `ports_db.rs`, `firewall_advisor.rs`, `ip_intel.rs`, `firewall_drops.rs`, `lan_scanner.rs`, `oui_db.rs`, `lan_view.rs`, `firewall_view.rs`).
- [ ] **Documentar modos de operación (Pasivo vs Activo Opt-in)**: Explicar en `README.md` qué funciona con Modo Institucional Estricto activado (ARP pasivo, Firewall en Registro, sockets) y qué se habilita al desactivarlo (ISP público, GeoIP `1 req/s`, escaneo `/24`).
- [ ] **Documentar flujo rápido de desarrollo**: Incluir en `README.md` el uso de `cargo check`, `cargo test`, `cargo run` y `cargo build --release`.
- [ ] **Documentar habilitación opcional de `pfirewall.log`**: Explicar el comando `netsh advfirewall set allprofiles logging droppedconnections enable` para ver intentos bloqueados en vivo.
