use crate::core::models::{AppSnapshot, LanDevice};
use crate::storage::db::DeviceTrust;
use crate::ui::theme::Palette;
use crate::ui::widgets::truncate_chars;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind};

/// Dibuja el mapa visual `Internet / ISP ➔ Router ➔ Tu PC + Dispositivos LAN`
/// y devuelve el dispositivo seleccionado si el usuario hizo clic en un nodo.
pub fn draw_topology_canvas(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    selected_device_id: Option<&str>,
    p: &Palette,
) -> Option<LanDevice> {
    let mut clicked_device = None;
    let canvas_h = 165.0;
    let avail_w = ui.available_width().max(520.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(avail_w, canvas_h), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 6.0, p.row_alt);
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);

    let top_y = rect.top() + 36.0;
    let isp_pos = Pos2::new(rect.left() + 115.0, top_y);
    let gw_pos = Pos2::new(rect.center().x, top_y);
    let self_pos = Pos2::new(rect.right() - 125.0, top_y);

    painter.line_segment(
        [Pos2::new(isp_pos.x + 88.0, top_y), Pos2::new(gw_pos.x - 88.0, top_y)],
        Stroke::new(2.0, p.accent_blue.linear_multiply(0.7)),
    );
    painter.line_segment(
        [Pos2::new(gw_pos.x + 88.0, top_y), Pos2::new(self_pos.x - 88.0, top_y)],
        Stroke::new(2.0, p.accent_green.linear_multiply(0.7)),
    );

    let isp_sub = match (&snap.network.public_isp, &snap.network.public_ip) {
        (Some(isp), Some(ip)) => format!("{} ({})", truncate_chars(isp, 16), ip),
        _ if snap.strict_mode => "Modo estricto (pasivo)".to_string(),
        _ => "Sin consulta ISP".to_string(),
    };
    draw_topo_box(&painter, isp_pos, "Internet / ISP", &isp_sub, p.accent_blue, p);

    let gw_label = snap
        .lan
        .devices
        .iter()
        .find(|d| d.is_gateway)
        .map(|d| d.display_name())
        .unwrap_or_else(|| "Router / Gateway".to_string());
    draw_topo_box(
        &painter,
        gw_pos,
        &truncate_chars(&gw_label, 20),
        &snap.network.gateway_ip,
        p.accent_purple,
        p,
    );

    draw_topo_box(
        &painter,
        self_pos,
        "Tu PC (RustNood)",
        &snap.network.local_ip,
        p.accent_green,
        p,
    );

    let peers: Vec<&LanDevice> = snap
        .lan
        .devices
        .iter()
        .filter(|d| !d.is_gateway && !d.is_local_host && d.online)
        .take(6)
        .collect();

    let bot_y = rect.top() + 120.0;
    if peers.is_empty() {
        painter.text(
            Pos2::new(rect.center().x, bot_y),
            egui::Align2::CENTER_CENTER,
            "Presioná 'Actualizar ARP' o 'Escanear subred /24' para dibujar los dispositivos de tu red local",
            egui::FontId::proportional(11.5),
            p.text_muted,
        );
        return None;
    }

    let count = peers.len();
    let span_w = (avail_w - 60.0).max(200.0);
    let step = span_w / (count as f32);

    for (i, dev) in peers.iter().enumerate() {
        let nx = rect.left() + 30.0 + step * (i as f32 + 0.5);
        let node_pos = Pos2::new(nx, bot_y);

        painter.line_segment(
            [Pos2::new(gw_pos.x, top_y + 22.0), Pos2::new(node_pos.x, bot_y - 20.0)],
            Stroke::new(1.2, p.border),
        );

        let accent = match dev.trust_state {
            DeviceTrust::Trusted => p.accent_green,
            DeviceTrust::Unknown => p.accent_amber,
            DeviceTrust::Watch => p.accent_red,
        };
        let box_rect =
            Rect::from_center_size(node_pos, egui::vec2(138.0_f32.min(step - 10.0), 40.0));
        let is_sel = selected_device_id == Some(dev.device_id.as_str());
        painter.rect_filled(
            box_rect,
            5.0,
            if is_sel { p.card_selected } else { p.surface_bg },
        );
        painter.rect_stroke(
            box_rect,
            5.0,
            Stroke::new(if is_sel { 1.6 } else { 1.0 }, accent),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(box_rect.center().x, box_rect.top() + 13.0),
            egui::Align2::CENTER_CENTER,
            truncate_chars(&dev.display_name(), 16),
            egui::FontId::proportional(11.0),
            p.text_primary,
        );
        painter.text(
            Pos2::new(box_rect.center().x, box_rect.top() + 28.0),
            egui::Align2::CENTER_CENTER,
            &dev.ip,
            egui::FontId::monospace(10.0),
            p.text_secondary,
        );

        let resp = ui.interact(
            box_rect,
            ui.scope_id().with(("topo_node", &dev.device_id)),
            egui::Sense::click(),
        );
        if resp.clicked() {
            clicked_device = Some((*dev).clone());
        }
    }

    clicked_device
}

fn draw_topo_box(
    painter: &egui::Painter,
    center: Pos2,
    title: &str,
    subtitle: &str,
    accent: Color32,
    p: &Palette,
) {
    let r = Rect::from_center_size(center, egui::vec2(174.0, 44.0));
    painter.rect_filled(r, 6.0, p.surface_bg);
    painter.rect_stroke(r, 6.0, Stroke::new(1.4, accent), StrokeKind::Inside);
    painter.text(
        Pos2::new(r.center().x, r.top() + 14.0),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(12.0),
        p.text_primary,
    );
    painter.text(
        Pos2::new(r.center().x, r.top() + 30.0),
        egui::Align2::CENTER_CENTER,
        subtitle,
        egui::FontId::monospace(10.2),
        p.text_secondary,
    );
}
