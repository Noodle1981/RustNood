# RustNood (MVP)

Guardián de red y analizador de tráfico en tiempo real, **100% pasivo a nivel de host**, escrito en Rust con interfaz gráfica nativa estilo **Administrador de tareas de Windows 11** (`egui` / `eframe`).

## Filosofía de Seguridad Institucional
- **Monitoreo estrictamente pasivo:** solo consulta sockets, interfaces, métricas RX/TX y procesos del propio equipo.
- **Sin escaneos activos**, sin barridos ARP y sin modo promiscuo (no requiere drivers Npcap/WinPcap).
- **Modo Institucional Estricto activado por defecto:** no realiza ninguna consulta HTTP externa (el lookup de ISP público es *opt-in*).
- **Sin privilegios obligatorios:** si ICMP raw no está disponible sin Administrador/root, la latencia hace *fallback* automático a handshake TCP (`1.1.1.1:443`).

## Estructura Modular
```text
src/
├── main.rs                 # Arranque GUI (eframe) o CLI (--headless) + runtime tokio
├── core/
│   ├── config.rs           # Umbrales, modo institucional estricto, ruta JSONL
│   └── models.rs           # NetworkHealth, ActiveConnection, MetricHistory, AppSnapshot
├── monitor/
│   ├── network.rs          # Interfaz activa, IP, gateway, DNS, throughput RX/TX, ISP opt-in
│   ├── latency.rs          # Ping ICMP (surge-ping) con fallback TCP
│   └── connections.rs      # Cruce netstat2 + sysinfo + cache lazy de SHA-256
├── guardian/
│   ├── rules.rs            # Novedades (whitelist sesión), exposición 0.0.0.0/::, exfiltración
│   └── engine.rs           # Warmup, cooldown/deduplicación y emisión de eventos
├── agent_bridge/
│   ├── schema.rs           # Contrato SecurityEvent y futuro AgentVerdict (serde_json)
│   └── bus.rs              # Canal broadcast tokio + sink JSONL + buffer en memoria
└── ui/
    ├── theme.rs            # Paleta Fluent Light (default) / Dark y tipografía
    ├── icons.rs            # Iconos vectoriales nítidos dibujados con Painter
    ├── charts.rs           # Gráficos 60s con grilla y mini-sparklines
    └── app.rs              # Navegación lateral estilo Administrador de tareas
```

## Uso
```powershell
# Ejecutar interfaz gráfica (desarrollo)
cargo run

# Modo consola / servidor Linux (sin ventana)
cargo run -- --headless
cargo run -- --headless --ticks 5

# Compilar binario nativo ligero de producción (sin ventana de consola en Windows)
cargo build --release
```

Los eventos de seguridad se exportan continuamente en formato JSONL a `rustnood_events.jsonl` (listos para ser consumidos por el futuro Agente Investigador IA en Fase 2).

## Tests
```powershell
cargo test
```
