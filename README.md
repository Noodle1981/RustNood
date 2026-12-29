# RustNood

Guardián de red y analizador de tráfico en tiempo real, **100 % pasivo por defecto a nivel de host**, escrito en Rust con interfaz gráfica nativa estilo **Administrador de tareas de Windows 11** (`egui` / `eframe`) y persistencia embebida en **SQLite (`rusqlite` `bundled`)**.

## Filosofía de Seguridad Institucional
- **Modo Institucional Estricto activado por defecto (100 % pasivo):**
  - Solo consulta sockets locales, interfaces, métricas RX/TX, procesos, tabla ARP del SO y reglas del Firewall de Windows desde el Registro (`HKLM`) sin permisos de Administrador.
  - No realiza consultas HTTP externas ni barridos activos de red; sin drivers Npcap/WinPcap.
- **Modo Diagnóstico / Red Doméstica (opt-in desde Configuración):**
  - Al desactivar el Modo Institucional Estricto se habilitan el diagnóstico de **ISP público** (`ipwho.is` con fallback `ipapi.co`), el enriquecimiento asíncrono **GeoIP / ASN** (`1 req/s` con caché de 7 días en SQLite) y el **escaneo activo de subred `/24`** bajo demanda en la pestaña **Red Local (LAN)**.
- **Sin privilegios obligatorios:** si ICMP raw no está disponible sin Administrador/root, la latencia hace *fallback* automático a handshake TCP (`1.1.1.1:443`).

## Estructura Modular
```text
src/
├── main.rs                      # CLI (--headless, --ticks, --allow-isp) y arranque GUI/Tokio
├── core/
│   ├── config.rs                # Umbrales, modo institucional estricto, rutas DB y JSONL
│   ├── models.rs                # NetworkHealth, ActiveConnection, ConnDirection, MetricHistory
│   ├── lan_models.rs            # LanDevice, LanScanState, FirewallDropEvent, UiCommand
│   ├── engine_loop.rs           # Bucle principal Tokio, hidratación SQLite y snapshots
│   └── cmd_handler.rs           # Manejo de comandos de la UI y persistencia de eventos
├── storage/
│   ├── db.rs                    # SQLite (WAL + STRICT + PRAGMA user_version) y settings/whitelist
│   ├── records.rs               # Modelos de persistencia y DeviceTrust
│   └── repos.rs                 # Repositorios de known_devices, ip_intel_cache y security_events
├── monitor/
│   ├── network.rs               # Interfaz activa, IP, gateway, DNS, RX/TX e ISP opt-in con fallback
│   ├── latency.rs               # Ping ICMP (surge-ping) con fallback TCP:443
│   ├── connections.rs           # Cruce netstat2 + sysinfo, dirección Entrante/Saliente y SHA-256 lazy
│   ├── ip_intel.rs              # Worker asíncrono Reverse DNS + GeoIP (1 req/s) con caché SQLite
│   ├── firewall_drops.rs        # Lector incremental tipo tail de pfirewall.log / ufw.log
│   ├── arp.rs                   # Lectura pasiva de tabla ARP del sistema
│   ├── lan_scanner.rs           # Escaneo activo /24 bajo demanda y cruce con dispositivos registrados
│   └── oui_db.rs                # Base offline de fabricantes MAC (OUI)
├── guardian/
│   ├── ports_catalog.rs         # Catálogo de 45+ puertos y servicios conocidos
│   ├── ports_db.rs              # Heurística classify_port(), rutas sospechosas y validación System32
│   ├── firewall_advisor.rs      # Lectura nativa del Firewall (Registro Windows / UFW)
│   ├── firewall_recs.rs         # Recomendaciones accionables y detección de reglas huérfanas
│   └── engine.rs                # Deduplicación con estado (ActiveAlert), SHA-256 tamper y exfiltración
├── agent_bridge/
│   ├── schema.rs                # Contrato SecurityEvent y AgentVerdict (serde_json)
│   └── bus.rs                   # Canal broadcast tokio + sink JSONL + buffer en memoria
└── ui/
    ├── app.rs                   # Shell de navegación estilo Administrador de tareas
    ├── processes_view.rs        # Procesos agrupados desplegables, dirección y filtros
    ├── performance_view.rs      # Gráficos 60s, KPIs y diagnóstico ISP
    ├── lan_view.rs              # Gestión y registro de equipos LAN en SQLite
    ├── lan_topology.rs          # Mapa visual ISP -> Router -> Tu PC + Dispositivos
    ├── firewall_view.rs         # Perfiles, recomendaciones y ataques bloqueados
    ├── alerts_view.rs           # Feed deduplicado e inspector JSON
    ├── settings_view.rs         # Preferencias persistentes en SQLite
    ├── widgets.rs / charts.rs / icons.rs / theme.rs
```

## Flujo Rápido de Desarrollo y Compilación
```powershell
# Verificación rápida sin generar .exe (< 1-2s incremental)
cargo check

# Suite de pruebas unitarias (incluye SQLite en memoria)
cargo test

# Análisis estático
cargo clippy --all-targets

# Ejecutar interfaz gráfica en modo debug incremental (cambios rápidos)
cargo run

# Modo consola / servidor (sin ventana)
cargo run -- --headless --ticks 5

# Compilar binario nativo portable de producción (sin consola en Windows, sin archivos de QA)
cargo build --release
```

## Registro de Intentos Bloqueados del Firewall (`pfirewall.log`)
Windows trae desactivado por defecto el log de paquetes entrantes descartados. Si deseas visualizar ataques/escaneos frenados en vivo en la pestaña **Firewall**, habilítalo en una terminal como Administrador:

```powershell
netsh advfirewall set allprofiles logging droppedconnections enable
```

Los eventos de seguridad deduplicados se guardan en `rustnood.db` (SQLite) y en `rustnood_events.jsonl` (listos para el futuro Agente Investigador IA).
