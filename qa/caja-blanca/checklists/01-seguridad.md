# 01 — Seguridad (Endpoint y Privacidad Institucional)

> Gate 1 (Caja Blanca) — RustNood (App nativa Rust + egui + SQLite).

## Filosofía 100 % Pasiva y Privacidad
- [ ] **Modo Institucional Estricto por defecto**: Verificar en `src/core/config.rs` y `src/main.rs` que `strict_institutional_mode` inicia en `true` y bloquea toda consulta HTTP externa (`ipwho.is`, `ipapi.co`) y el barrido activo `/24`.
- [ ] **Sin elevación obligatoria ni drivers de captura**: Confirmar que RustNood funciona sin permisos de Administrador/root y sin drivers Npcap/WinPcap (lectura de Firewall desde Registro `HKLM` y fallback TCP de latencia).
- [ ] **Cero secretos o credenciales en el repositorio**: Revisar `src/`, `Cargo.toml` y `qa/` para confirmar ausencia de API keys, tokens o rutas personales hardcodeadas.

## Integridad de Binarios y Detección
- [ ] **Validación de procesos del sistema Windows**: Confirmar en `src/guardian/ports_db.rs` que `check_windows_system_binary` escala a `Critical` si un binario llamado `svchost.exe`/`lsass.exe`/`services.exe` corre fuera de `C:\Windows\System32\`.
- [ ] **Detección de rutas sospechosas**: Verificar que ejecutables corriendo desde `\Downloads\`, `\Temp\`, `\AppData\Local\Temp\` o `/tmp/` escalan automáticamente a `RiskLevel::Critical`.
- [ ] **Verificación de alteración SHA-256**: Confirmar en `src/guardian/engine.rs` que un proceso confiable persistido dispara `EventKind::BinaryTampered` si cambia su hash `SHA-256` en disco.
- [ ] **Sin ejecución insegura de comandos del SO**: Verificar que `arp -a` en `src/monitor/lan_scanner.rs` no concatena entrada del usuario y usa `CREATE_NO_WINDOW` en Windows; y que `firewall_advisor.rs` solo genera comandos `netsh` como texto para copiar (nunca los ejecuta).

## Seguridad en Rust y SQLite
- [ ] **Cero código `unsafe` sin justificación**: Confirmar que el código propio en `src/` no introduce bloques `unsafe` innecesarios.
- [ ] **Consultas SQL parametrizadas al 100 %**: Verificar en `src/storage/db.rs` que todas las sentencias usan `params!` y jamás interpolan texto externo con `format!`.
