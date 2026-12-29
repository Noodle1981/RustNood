use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use surge_ping::{Client, Config, PingIdentifier, PingSequence};
use tokio::net::TcpStream;

/// Medidor de latencia con ICMP (surge-ping) y fallback automático a handshake TCP.
/// Funciona sin privilegios de Administrador/root ni cuando ICMP está bloqueado.
pub struct LatencyProbe {
    target_ip: IpAddr,
    icmp_client: Option<Client>,
    seq: u16,
    ident: u16,
}

impl LatencyProbe {
    pub fn new(target: &str) -> Self {
        let target_ip: IpAddr = target
            .parse()
            .unwrap_or(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)));

        // Si el SO bloquea ICMP raw sin privilegios, guardamos None y usamos fallback TCP.
        let icmp_client = Client::new(&Config::default()).ok();
        let ident = (std::process::id() & 0xFFFF) as u16;

        Self {
            target_ip,
            icmp_client,
            seq: 0,
            ident,
        }
    }

    pub async fn measure(&mut self) -> (Option<f64>, String) {
        if let Some(client) = &self.icmp_client {
            self.seq = self.seq.wrapping_add(1);
            let mut pinger = client
                .pinger(self.target_ip, PingIdentifier(self.ident))
                .await;
            pinger.timeout(Duration::from_millis(1200));
            let payload = [0u8; 32];
            if let Ok((_, rtt)) = pinger.ping(PingSequence(self.seq), &payload).await {
                return (Some(rtt.as_secs_f64() * 1000.0), "ICMP".to_string());
            }
        }

        // Fallback seguro: tiempo de handshake TCP contra puerto 443.
        let addr = SocketAddr::new(self.target_ip, 443);
        let start = Instant::now();
        match tokio::time::timeout(Duration::from_millis(1500), TcpStream::connect(addr)).await {
            Ok(Ok(_stream)) => {
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                (Some(ms), "TCP".to_string())
            }
            _ => (None, "Sin respuesta".to_string()),
        }
    }
}
