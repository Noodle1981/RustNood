# 12 — Integridad de Datos y Persistencia (`rustnood.db`)

> Gate 2 (NFR / Caja Negra — SQLite Embebido). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [x] **Persistencia de dispositivos LAN al reiniciar**: Registrar un alias personalizado (ej. "Router Principal") y estado `Confiable` en la pestaña **Red Local (LAN)**, cerrar RustNood y volver a abrirlo: el alias, tipo y confianza permanecen intactos.
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_12_persistence_across_restart_and_dhcp_change` (`ok`, cierre y reapertura real de SQLite en disco) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Preservación de alias ante cambio de IP (DHCP)**: Actualizar la IP de una MAC ya registrada mediante re-escaneo no borra ni sobrescribe `custom_name` ni `trust_state`.
  - Severidad: Alta
  - Evidencia: `nfr_tests::nfr_12_persistence_across_restart_and_dhcp_change` (`ok`, cambio `192.168.100.1 -> 192.168.100.254` conserva `"Router Principal"` y `Trusted`) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Persistencia de lista blanca y preferencias de UI**: Marcar un proceso como `Confiable`, cambiar tema (Claro/Oscuro) y flags de agrupación/filtro, reiniciar la app y confirmar que todo se restaura exactamente igual.
  - Severidad: Alta
  - Evidencia: `nfr_tests::nfr_12_persistence_across_restart_and_dhcp_change` (`ok`, restaura `theme=dark`, `group_processes=true` y `trusted_processes` tras reapertura) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Detección de alteración de binario (`SHA-256`)**: Si un ejecutable previamente guardado en `trusted_processes` cambia su contenido en disco, el Guardián emite alerta `Crítica` (`BinaryTampered`).
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_12_detects_real_disk_binary_sha256_tampering` (`ok`, alteración real de archivo en disco dispara `EventKind::BinaryTampered` `Critical`) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
