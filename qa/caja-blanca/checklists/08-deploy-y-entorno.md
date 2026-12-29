# 08 — Compilación, Empaquetado y Entorno (`.exe` Portable)

> Gate 1 (Caja Blanca) — Verificación del binario nativo sin incluir artefactos de QA.

- [x] **Aislamiento total de QA en el binario (obligatorio)**: Confirmar que `Cargo.toml` declara `exclude = ["qa/", ".agents/", "skills-lock.json", "reglas.md"]` y que ningún archivo de `src/` incrusta recursos de `qa/`.
- [ ] **Compilación Release limpia**: Ejecutar `cargo build --release` y verificar generación de `target/release/rustnood.exe` sin ventana de consola (`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`) con `lto = true`, `opt-level = "s"` y `strip = true`.
- [x] **Portabilidad SQLite `bundled`**: Confirmar que `rustnood.exe` no exige `sqlite3.dll` externa en la máquina destino gracias a `rusqlite` con feature `bundled`.
- [x] **Compatibilidad Windows y Linux**: Verificar compilación condicional `#[cfg(windows)]` / `#[cfg(not(windows))]` en `network.rs`, `firewall_advisor.rs`, `firewall_drops.rs` y `lan_scanner.rs`.
