use crate::ui::theme::Palette;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, StrokeKind};
use std::collections::VecDeque;

/// Calcula un techo limpio para la escala Y del gráfico (estilo Administrador de tareas).
pub fn nice_scale_max(values: &VecDeque<f64>, secondary: Option<&VecDeque<f64>>, min_ceil: f64) -> f64 {
    let mut peak = min_ceil;
    for &v in values {
        if v > peak {
            peak = v;
        }
    }
    if let Some(sec) = secondary {
        for &v in sec {
            if v > peak {
                peak = v;
            }
        }
    }
    let steps = [
        10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1024.0, 2048.0, 5120.0, 10240.0, 25600.0, 51200.0,
        102400.0,
    ];
    for s in steps {
        if peak <= s {
            return s;
        }
    }
    (peak / 1024.0).ceil() * 1024.0
}

/// Dibuja un mini gráfico sparkline (64x42 px) para las tarjetas de la columna izquierda.
pub fn draw_mini_sparkline(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    series: &VecDeque<f64>,
    max_val: f64,
    accent: Color32,
    palette: &Palette,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 0.0, palette.surface_bg);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);

    if series.len() < 2 {
        return;
    }

    let safe_max = max_val.max(1.0);
    let n = series.len() as f32;
    let step_x = rect.width() / (n - 1.0);
    let fill_color = accent.linear_multiply(0.16);

    let mut line_pts = Vec::with_capacity(series.len());
    for (i, &val) in series.iter().enumerate() {
        let ratio = (val / safe_max).clamp(0.0, 1.0) as f32;
        let x = rect.left() + i as f32 * step_x;
        let y = rect.bottom() - ratio * (rect.height() - 2.0) - 1.0;
        line_pts.push(Pos2::new(x, y));
    }

    // Relleno sutil bajo la curva
    let mut mesh = egui::Mesh::default();
    let base_y = rect.bottom() - 1.0;
    for i in 0..line_pts.len() - 1 {
        let a = line_pts[i];
        let b = line_pts[i + 1];
        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, fill_color);
        mesh.colored_vertex(b, fill_color);
        mesh.colored_vertex(Pos2::new(b.x, base_y), fill_color);
        mesh.colored_vertex(Pos2::new(a.x, base_y), fill_color);
        mesh.add_triangle(idx, idx + 1, idx + 2);
        mesh.add_triangle(idx, idx + 2, idx + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::line(line_pts, Stroke::new(1.2, accent)));
}

/// Gráfico principal estilo Administrador de tareas de Windows 11 (grilla 60s).
#[allow(clippy::too_many_arguments)]
pub fn draw_taskmgr_chart(
    ui: &mut egui::Ui,
    height: f32,
    top_left_label: &str,
    top_right_label: &str,
    primary: &VecDeque<f64>,
    secondary: Option<&VecDeque<f64>>,
    max_val: f64,
    accent: Color32,
    secondary_accent: Color32,
    palette: &Palette,
) {
    let available_w = ui.available_width().max(200.0);

    // Etiquetas superiores (ej. "Velocidad" ... "1 MB/s")
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(top_left_label)
                .size(11.5)
                .color(palette.text_secondary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(top_right_label)
                    .size(11.5)
                    .color(palette.text_secondary),
            );
        });
    });

    let (rect, _) = ui.allocate_exact_size(egui::vec2(available_w, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 0.0, palette.surface_bg);

    // Grilla 10x6 tenue
    let grid_stroke = Stroke::new(1.0, palette.grid_line);
    for col in 1..10 {
        let x = rect.left() + rect.width() * (col as f32 / 10.0);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], grid_stroke);
    }
    for row in 1..6 {
        let y = rect.top() + rect.height() * (row as f32 / 6.0);
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid_stroke);
    }

    let safe_max = max_val.max(1.0);
    if primary.len() >= 2 {
        draw_filled_series(&painter, rect, primary, safe_max, accent, accent.linear_multiply(0.18));
    }
    if let Some(sec) = secondary {
        if sec.len() >= 2 {
            draw_dashed_series(&painter, rect, sec, safe_max, secondary_accent);
        }
    }

    // Marco exterior de 1px en el color de acento
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);

    // Etiquetas inferiores ("60 segundos" ... "0")
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("60 segundos")
                .font(FontId::proportional(11.0))
                .color(palette.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new("0")
                    .font(FontId::proportional(11.0))
                    .color(palette.text_muted),
            );
        });
    });
}

fn draw_filled_series(
    painter: &egui::Painter,
    rect: Rect,
    series: &VecDeque<f64>,
    safe_max: f64,
    line_color: Color32,
    fill_color: Color32,
) {
    let n = series.len() as f32;
    let step_x = rect.width() / (n - 1.0);
    let mut pts = Vec::with_capacity(series.len());

    for (i, &val) in series.iter().enumerate() {
        let ratio = (val / safe_max).clamp(0.0, 1.0) as f32;
        let x = rect.left() + i as f32 * step_x;
        let y = rect.bottom() - ratio * (rect.height() - 2.0) - 1.0;
        pts.push(Pos2::new(x, y));
    }

    let mut mesh = egui::Mesh::default();
    let base_y = rect.bottom() - 1.0;
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b = pts[i + 1];
        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, fill_color);
        mesh.colored_vertex(b, fill_color);
        mesh.colored_vertex(Pos2::new(b.x, base_y), fill_color);
        mesh.colored_vertex(Pos2::new(a.x, base_y), fill_color);
        mesh.add_triangle(idx, idx + 1, idx + 2);
        mesh.add_triangle(idx, idx + 2, idx + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::line(pts, Stroke::new(1.5, line_color)));
}

fn draw_dashed_series(
    painter: &egui::Painter,
    rect: Rect,
    series: &VecDeque<f64>,
    safe_max: f64,
    color: Color32,
) {
    let n = series.len() as f32;
    let step_x = rect.width() / (n - 1.0);
    let stroke = Stroke::new(1.4, color);

    let mut prev: Option<Pos2> = None;
    for (i, &val) in series.iter().enumerate() {
        let ratio = (val / safe_max).clamp(0.0, 1.0) as f32;
        let curr = Pos2::new(
            rect.left() + i as f32 * step_x,
            rect.bottom() - ratio * (rect.height() - 2.0) - 1.0,
        );
        if let Some(p) = prev {
            // Segmento punteado alternado para distinguir Envío (TX) sobre Recepción (RX)
            if i % 2 == 0 {
                painter.line_segment([p, curr], stroke);
            }
        }
        prev = Some(curr);
    }
}
