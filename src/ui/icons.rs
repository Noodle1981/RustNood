use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug)]
pub enum NavIcon {
    Hamburger,
    Processes,
    Performance,
    Lan,
    Firewall,
    Shield,
    Settings,
}

/// Dibuja iconos vectoriales nítidos estilo Windows 11 (1.45px stroke).
pub fn draw_nav_icon(painter: &Painter, rect: Rect, icon: NavIcon, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.45, color);
    let r = rect.width().min(rect.height()) * 0.36;

    match icon {
        NavIcon::Hamburger => {
            for dy in [-4.5_f32, 0.0, 4.5] {
                painter.line_segment(
                    [Pos2::new(c.x - 7.0, c.y + dy), Pos2::new(c.x + 7.0, c.y + dy)],
                    s,
                );
            }
        }
        NavIcon::Processes => {
            let box_rect = Rect::from_center_size(c, egui::vec2(14.0, 14.0));
            painter.rect_stroke(box_rect, 2.0, s, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(box_rect.left(), c.y - 1.5), Pos2::new(box_rect.right(), c.y - 1.5)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x - 1.5, c.y - 1.5), Pos2::new(c.x - 1.5, box_rect.bottom())],
                s,
            );
        }
        NavIcon::Performance => {
            let box_rect = Rect::from_center_size(c, egui::vec2(15.0, 13.0));
            painter.rect_stroke(box_rect, 2.0, s, StrokeKind::Inside);
            let pts = vec![
                Pos2::new(box_rect.left() + 2.0, c.y + 1.5),
                Pos2::new(c.x - 2.5, c.y + 1.5),
                Pos2::new(c.x - 0.5, c.y - 3.5),
                Pos2::new(c.x + 1.8, c.y + 3.2),
                Pos2::new(c.x + 3.6, c.y + 0.5),
                Pos2::new(box_rect.right() - 2.0, c.y + 0.5),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        NavIcon::Lan => {
            // Topología de red: nodo superior conectado a dos nodos inferiores
            let top = Pos2::new(c.x, c.y - 5.2);
            let left = Pos2::new(c.x - 5.5, c.y + 4.8);
            let right = Pos2::new(c.x + 5.5, c.y + 4.8);
            painter.line_segment([Pos2::new(top.x, top.y + 2.3), Pos2::new(c.x, c.y + 0.5)], s);
            painter.line_segment([Pos2::new(left.x, c.y + 0.5), Pos2::new(right.x, c.y + 0.5)], s);
            painter.line_segment([Pos2::new(left.x, c.y + 0.5), Pos2::new(left.x, left.y - 2.3)], s);
            painter.line_segment([Pos2::new(right.x, c.y + 0.5), Pos2::new(right.x, right.y - 2.3)], s);
            painter.circle_stroke(top, 2.3, s);
            painter.circle_stroke(left, 2.3, s);
            painter.circle_stroke(right, 2.3, s);
        }
        NavIcon::Firewall => {
            // Muro cortafuegos estilizado (3 filas de ladrillos)
            let wall = Rect::from_center_size(c, egui::vec2(15.0, 12.0));
            painter.rect_stroke(wall, 1.5, s, StrokeKind::Inside);
            let y1 = wall.top() + 4.0;
            let y2 = wall.top() + 8.0;
            painter.line_segment([Pos2::new(wall.left(), y1), Pos2::new(wall.right(), y1)], s);
            painter.line_segment([Pos2::new(wall.left(), y2), Pos2::new(wall.right(), y2)], s);
            painter.line_segment([Pos2::new(c.x, wall.top()), Pos2::new(c.x, y1)], s);
            painter.line_segment([Pos2::new(c.x - 3.5, y1), Pos2::new(c.x - 3.5, y2)], s);
            painter.line_segment([Pos2::new(c.x + 3.5, y1), Pos2::new(c.x + 3.5, y2)], s);
            painter.line_segment([Pos2::new(c.x, y2), Pos2::new(c.x, wall.bottom())], s);
        }
        NavIcon::Shield => {
            let top = c.y - r - 0.5;
            let bot = c.y + r + 0.5;
            let pts = vec![
                Pos2::new(c.x, top),
                Pos2::new(c.x + r, top + 2.4),
                Pos2::new(c.x + r - 1.0, c.y + 2.2),
                Pos2::new(c.x, bot),
                Pos2::new(c.x - r + 1.0, c.y + 2.2),
                Pos2::new(c.x - r, top + 2.4),
                Pos2::new(c.x, top),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment(
                [Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 2.0)],
                s,
            );
        }
        NavIcon::Settings => {
            painter.circle_stroke(c, 3.0, s);
            painter.circle_stroke(c, 5.8, s);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(c.x + ang.cos() * 5.6, c.y + ang.sin() * 5.6);
                let p2 = Pos2::new(c.x + ang.cos() * 7.8, c.y + ang.sin() * 7.8);
                painter.line_segment([p1, p2], s);
            }
        }
    }
}
