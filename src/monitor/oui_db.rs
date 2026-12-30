/// Base offline compacta de prefijos MAC (OUI) para identificar fabricantes en la LAN sin consultas externas.
const OUI_TABLE: &[(&str, &str)] = &[
    // Apple
    ("00:03:93", "Apple"),
    ("00:1C:B3", "Apple"),
    ("04:0C:CE", "Apple"),
    ("28:CF:E9", "Apple"),
    ("3C:15:C2", "Apple"),
    ("A4:83:E7", "Apple"),
    ("AC:BC:32", "Apple"),
    ("D0:03:4B", "Apple"),
    ("F0:18:98", "Apple"),
    // Samsung
    ("00:16:32", "Samsung"),
    ("08:D4:2B", "Samsung"),
    ("1C:5A:3E", "Samsung"),
    ("34:23:BA", "Samsung"),
    ("50:01:BB", "Samsung"),
    ("78:47:1D", "Samsung"),
    ("94:35:0A", "Samsung"),
    ("B4:3A:28", "Samsung"),
    ("D0:22:BE", "Samsung"),
    // Xiaomi
    ("0C:1D:AF", "Xiaomi"),
    ("28:6C:07", "Xiaomi"),
    ("34:CE:00", "Xiaomi"),
    ("64:09:80", "Xiaomi"),
    ("78:11:DC", "Xiaomi"),
    ("9C:99:A0", "Xiaomi"),
    ("F8:A4:5F", "Xiaomi"),
    // Motorola
    ("14:30:C6", "Motorola"),
    ("40:78:6A", "Motorola"),
    ("90:68:C3", "Motorola"),
    ("E0:75:7D", "Motorola"),
    // TP-Link / Routers
    ("00:27:19", "TP-Link"),
    ("14:CC:20", "TP-Link"),
    ("50:C7:BF", "TP-Link"),
    ("60:32:B1", "TP-Link"),
    ("98:DA:C4", "TP-Link"),
    ("B0:BE:76", "TP-Link"),
    ("C0:25:E9", "TP-Link"),
    ("D8:07:B6", "TP-Link"),
    // Huawei / ZTE / FiberHome / Routers ISP
    ("00:E0:FC", "Huawei"),
    ("24:69:A5", "Huawei"),
    ("48:46:FB", "Huawei"),
    ("70:72:3C", "Huawei"),
    ("88:CE:FA", "Huawei"),
    ("00:19:C6", "ZTE"),
    ("2C:95:7F", "ZTE"),
    ("74:A7:8E", "ZTE"),
    ("00:0A:EB", "TP-Link"),
    ("00:1A:2B", "Ayecom / Router"),
    ("00:18:E7", "Cameo / D-Link"),
    ("1C:7E:E5", "D-Link"),
    ("20:4E:7F", "Netgear"),
    ("C0:56:27", "Linksys"),
    ("00:1B:63", "Cisco"),
    ("78:8A:20", "Ubiquiti"),
    ("F0:9F:C2", "Ubiquiti"),
    ("D4:CA:6D", "MikroTik"),
    ("4C:5E:0C", "MikroTik"),
    // Intel / Realtek / PCs
    ("00:1B:21", "Intel"),
    ("3C:A9:F4", "Intel"),
    ("48:51:B7", "Intel"),
    ("7C:B2:7D", "Intel"),
    ("A4:C4:94", "Intel"),
    ("D4:3D:7E", "Micro-Star (MSI)"),
    ("D8:5E:D3", "Gigabyte (PC)"),
    ("00:E0:4C", "Realtek"),
    ("52:54:00", "QEMU / KVM"),
    ("00:0C:29", "VMware"),
    ("00:50:56", "VMware"),
    ("00:15:5D", "Microsoft Hyper-V"),
    ("08:00:27", "VirtualBox"),
    // Impresoras
    ("00:17:A4", "HP"),
    ("3C:D9:2B", "HP"),
    ("94:57:A5", "HP"),
    ("00:1B:A9", "Brother"),
    ("30:05:5C", "Brother"),
    ("00:26:AB", "Epson"),
    ("AC:18:26", "Epson"),
    // Smart TV / IoT / Espressif
    ("24:0A:C4", "Espressif (IoT)"),
    ("30:AE:A4", "Espressif (IoT)"),
    ("A4:CF:12", "Espressif (IoT)"),
    ("B8:27:EB", "Raspberry Pi"),
    ("DC:A6:32", "Raspberry Pi"),
    ("E4:5F:01", "Raspberry Pi"),
    ("00:1E:75", "LG Electronics"),
    ("78:5D:C8", "LG Electronics"),
    ("00:13:A9", "Sony"),
    ("FC:F1:52", "Sony"),
    ("F4:F5:D8", "Google / Chromecast"),
];

pub fn normalize_mac(raw: &str) -> Option<String> {
    let hex: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if hex.len() != 12 {
        return None;
    }
    let formatted = format!(
        "{}:{}:{}:{}:{}:{}",
        &hex[0..2],
        &hex[2..4],
        &hex[4..6],
        &hex[6..8],
        &hex[8..10],
        &hex[10..12]
    );
    if formatted == "FF:FF:FF:FF:FF:FF" || formatted == "00:00:00:00:00:00" {
        return None;
    }
    Some(formatted)
}

pub fn lookup_vendor(mac: &str) -> Option<&'static str> {
    let norm = normalize_mac(mac)?;
    let prefix = &norm[0..8];
    OUI_TABLE
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, vendor)| *vendor)
}

/// Detecta si una dirección MAC es aleatoria/privada (bit U/L = 1, común en celulares modernos iOS/Android).
pub fn is_randomized_mac(mac: &str) -> bool {
    let Some(norm) = normalize_mac(mac) else {
        return false;
    };
    u8::from_str_radix(&norm[0..2], 16)
        .map(|first_octet| (first_octet & 0x02) != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_looks_up_vendor() {
        assert_eq!(
            normalize_mac("50-c7-bf-11-22-33").as_deref(),
            Some("50:C7:BF:11:22:33")
        );
        assert_eq!(lookup_vendor("50-c7-bf-11-22-33"), Some("TP-Link"));
        assert_eq!(normalize_mac("ff-ff-ff-ff-ff-ff"), None);
    }
}
