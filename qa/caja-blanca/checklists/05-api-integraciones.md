# 05 — Integraciones Externas y Contrato `agent_bridge`

> Gate 1 (Caja Blanca) — RustNood es una aplicación nativa sin servidor HTTP propio; este checklist audita las integraciones salientes opt-in y el contrato JSONL.

## Integraciones Salientes Opt-in (ISP y GeoIP)
- [x] **Timeouts explícitos en todas las llamadas HTTP**: Confirmar en `src/monitor/network.rs` y `src/monitor/ip_intel.rs` que `ureq::Agent` configura `timeout_global` (≤ 5 s) y nunca bloquea el hilo principal.
- [x] **Fallback y diagnóstico visible de ISP**: Verificar que `fetch_public_isp_blocking` intenta `https://ipwho.is/` con fallback a `https://ipapi.co/json/` y propaga `public_isp_error` a la UI cuando hay proxy o bloqueo corporativo.
- [x] **Rate-limit estricto en GeoIP**: Confirmar en `src/monitor/ip_intel.rs` que las consultas públicas respetan mínimo 1 segundo entre peticiones (`1 req/s`) y excluyen IPs privadas/CGNAT/loopback.

## Contrato `agent_bridge` (Fase 2 — Agente IA)
- [x] **Retrocompatibilidad de `SecurityEvent`**: Confirmar uso de `#[serde(default)]` en campos nuevos (`alert_key`, `occurrences`, `service_name`, `advice`, `firewall_protected`) para no romper consumidores JSONL previos.
- [x] **Test de serialización round-trip**: Verificar prueba unitaria `security_event_roundtrip_json` en `src/agent_bridge/schema.rs`.
- [x] **OpenAPI / Scalar**: *No aplica actualmente* (RustNood no expone API HTTP propia; si en Fase 2 expone una API local para el Agente IA, se documentará con OpenAPI + Scalar).
