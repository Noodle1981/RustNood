# 14 — Privilegios del Sistema Operativo y Seguridad sin Admin

> Gate 2 (NFR / Caja Negra — Ejecución sin Elevación). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [x] **Ejecución completa como usuario estándar (sin Administrador)**: Abrir RustNood sin elevar privilegios y confirmar lectura de conexiones, perfiles y reglas del Firewall desde Registro (`HKLM`), tabla ARP pasiva y latencia (ICMP o fallback TCP).
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_13_and_14_firewall_non_admin_and_false_positive_reduction` (`ok`) + `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log` (49 reglas Allow, ARP pasivo 2 equipos, Ping ICMP 25–29 ms sin elevar)
  - Estado: Verificado
- [x] **Degradación elegante sin acceso a `pfirewall.log`**: Cuando `C:\Windows\System32\LogFiles\Firewall\pfirewall.log` no existe o devuelve `PermissionDenied`, la pestaña **Firewall** muestra la guía clara con el comando `netsh` copiable sin crashear ni bloquear la app.
  - Severidad: Alta
  - Evidencia: `nfr_tests::nfr_13_and_14_firewall_non_admin_and_false_positive_reduction` (`ok`, `FirewallDropTailer::poll()` devuelve `FileNotFound` sin pánico) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Procesos protegidos del kernel sin fallo**: Cuando `sysinfo` no puede leer la ruta `.exe` de procesos del sistema (`PID 4`, `lsass.exe`, `services.exe`), RustNood los muestra limpiamente sin panics ni falsos positivos de suplantación.
  - Severidad: Alta
  - Evidencia: `nfr_tests::nfr_13_and_14_firewall_non_admin_and_false_positive_reduction` (`ok`) + ejecución real sobre 150 sockets del sistema en `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log`
  - Estado: Verificado
