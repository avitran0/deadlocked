use egui::{Align2, Color32, Painter, Pos2, pos2};

use crate::ui::app::AppState;

impl AppState {
    pub(super) fn health_color(&self, health: i32, max_health: i32, alpha: u8) -> Color32 {
        let max_health = max_health.max(1);
        let health = health.clamp(0, max_health);
        let percent = health as f32 / max_health as f32;

        let (r, g) = if percent <= 0.5 {
            let factor = percent * 2.0;
            (255, (255.0 * factor) as u8)
        } else {
            let factor = 1.0 - (percent - 0.5) * 2.0;
            ((255.0 * factor) as u8, 255)
        };

        Color32::from_rgba_unmultiplied(r, g, 0, alpha)
    }

    pub(super) fn text_sized(
        &self,
        painter: &Painter,
        text: impl AsRef<str>,
        position: Pos2,
        align: Align2,
        color: Color32,
        font_size: f32,
    ) {
        use egui::FontId;

        let font = FontId::proportional(font_size);
        if self.config.hud.text_outline {
            for (pos, color) in outline(position, color) {
                painter.text(pos, align, text.as_ref(), font.clone(), color);
            }
        } else {
            painter.text(position, align, text.as_ref(), font, color);
        }
    }

    pub(super) fn alpha(color: Color32, alpha: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (alpha.clamp(0.0, 1.0) * 255.0) as u8,
        )
    }
}

const OUTLINE_WIDTH: f32 = 2.0;
fn outline(pos: Pos2, color: Color32) -> [(Pos2, Color32); 2] {
    let outline_color = Color32::from_rgba_unmultiplied(0, 0, 0, color.a());
    [
        (
            pos2(pos.x + OUTLINE_WIDTH, pos.y + OUTLINE_WIDTH),
            outline_color,
        ),
        (pos, color),
    ]
}
