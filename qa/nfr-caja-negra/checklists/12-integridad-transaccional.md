# 12 — Integridad de Datos y Persistencia (`rustnood.db`)

> Gate 2 (NFR / Caja Negra — SQLite Embebido). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [ ] **Persistencia de dispositivos LAN al reiniciar**: Registrar un alias personalizado (ej. "Router Principal") y estado `Confiable` en la pestaña **Red Local (LAN)**, cerrar RustNood y volver a abrirlo: el alias, tipo y confianza permanecen intactos.
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Preservación de alias ante cambio de IP (DHCP)**: Actualizar la IP de una MAC ya registrada mediante re-escaneo no borra ni sobrescribe `custom_name` ni `trust_state`.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Persistencia de lista blanca y preferencias de UI**: Marcar un proceso como `Confiable`, cambiar tema (Claro/Oscuro) y flags de agrupación/filtro, reiniciar la app y confirmar que todo se restaura exactamente igual.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Detección de alteración de binario (`SHA-256`)**: Si un ejecutable previamente guardado en `trusted_processes` cambia su contenido en disco, el Guardián emite alerta `Crítica` (`BinaryTampered`).
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
