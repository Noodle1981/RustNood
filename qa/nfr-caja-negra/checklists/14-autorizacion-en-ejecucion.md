# 14 — Privilegios del Sistema Operativo y Seguridad sin Admin

> Gate 2 (NFR / Caja Negra — Ejecución sin Elevación). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [ ] **Ejecución completa como usuario estándar (sin Administrador)**: Abrir RustNood sin elevar privilegios y confirmar lectura de conexiones, perfiles y reglas del Firewall desde Registro (`HKLM`), tabla ARP pasiva y latencia (ICMP o fallback TCP).
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Degradación elegante sin acceso a `pfirewall.log`**: Cuando `C:\Windows\System32\LogFiles\Firewall\pfirewall.log` no existe o devuelve `PermissionDenied`, la pestaña **Firewall** muestra la guía clara con el comando `netsh` copiable sin crashear ni bloquear la app.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Procesos protegidos del kernel sin fallo**: Cuando `sysinfo` no puede leer la ruta `.exe` de procesos del sistema (`PID 4`, `lsass.exe`, `services.exe`), RustNood los muestra limpiamente sin panics ni falsos positivos de suplantación.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
