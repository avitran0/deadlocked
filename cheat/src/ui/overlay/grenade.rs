use egui::{Color32, Painter, Pos2, Shape, Stroke};
use glam::{Vec3, vec3};
use shared::Data;

use crate::{
    math::world_to_screen,
    ui::{app::AppState, grenades::Grenade, overlay::hud},
};

impl AppState {
    pub(super) fn grenade_manager(&self, data: &Data, painter: &Painter) {
        let position = data.local_player.position;
        let map = &data.map_name;

        let Some(grenades) = self.grenade_ui.grenades.get(map) else {
            return;
        };

        let player_weapon = &data.local_player.weapon;
        for grenade in grenades {
            if !grenade.matches(player_weapon) {
                continue;
            }
            let distance = (position - grenade.position).length();
            if distance > 500.0 {
                continue;
            }
            self.grenade_circle(data, grenade, painter);

            if distance > 24.0 {
                continue;
            }
            self.grenade_indicator(data, grenade, painter);
        }
    }

    pub(super) fn grenade_circle(&self, data: &Data, grenade: &Grenade, painter: &Painter) {
        let Some(center_screen) = world_to_screen(&grenade.position, data) else {
            return;
        };
        let center = &grenade.position;

        // player hitbox width and length
        const WIDTH: f32 = 24.0;
        const HALF_WIDTH: f32 = WIDTH / 2.0;

        const V1: Vec3 = vec3(WIDTH, HALF_WIDTH, 0.0);
        const V2: Vec3 = vec3(HALF_WIDTH, WIDTH, 0.0);
        const V3: Vec3 = vec3(-HALF_WIDTH, WIDTH, 0.0);
        const V4: Vec3 = vec3(-WIDTH, HALF_WIDTH, 0.0);

        let points: Vec<Pos2> = [
            center + V1,
            center + V2,
            center + V3,
            center + V4,
            center - V1,
            center - V2,
            center - V3,
            center - V4,
        ]
        .iter()
        .filter_map(|p| world_to_screen(p, data))
        .collect();

        let shape = Shape::convex_polygon(
            points,
            Color32::from_rgba_unmultiplied(0, 255, 0, 127),
            Stroke::NONE,
        );
        painter.add(shape);

        painter.circle_filled(
            center_screen,
            WIDTH / 8.0,
            Color32::from_rgba_unmultiplied(255, 0, 0, 127),
        );
    }

    pub(super) fn grenade_indicator(&self, data: &Data, grenade: &Grenade, painter: &Painter) {
        let position = grenade.position + (data.local_player.head - data.local_player.position);
        let view_angles = grenade.view_angles;

        let pitch = view_angles.x.to_radians();
        let yaw = view_angles.y.to_radians();

        let forward = vec3(
            pitch.cos() * yaw.cos(),
            pitch.cos() * yaw.sin(),
            -pitch.sin(),
        )
        .normalize();

        const CROSS_DISTANCE: f32 = 1000.0;
        let center = position + forward * CROSS_DISTANCE;

        const WORLD_UP: Vec3 = vec3(0.0, 0.0, 1.0);
        const CROSS_SIZE: f32 = 24.0;

        let right = forward.cross(WORLD_UP).normalize();
        let up = right.cross(forward).normalize();

        let v1 = center + right * CROSS_SIZE + up * CROSS_SIZE;
        let v2 = center + right * CROSS_SIZE - up * CROSS_SIZE;
        let v3 = center - right * CROSS_SIZE + up * CROSS_SIZE;
        let v4 = center - right * CROSS_SIZE - up * CROSS_SIZE;

        let stroke = Stroke::new(
            self.config.hud.line_width,
            self.config.hud.overlay_text.grenade_lineup.color,
        );
        let stroke_bg = Stroke::new(self.config.hud.line_width * 2.0, Color32::BLACK);

        let Some(v1) = world_to_screen(&v1, data) else {
            return;
        };
        let Some(v2) = world_to_screen(&v2, data) else {
            return;
        };
        let Some(v3) = world_to_screen(&v3, data) else {
            return;
        };
        let Some(v4) = world_to_screen(&v4, data) else {
            return;
        };

        painter.line_segment([v1, v4], stroke_bg);
        painter.line_segment([v2, v3], stroke_bg);

        painter.line_segment([v1, v4], stroke);
        painter.line_segment([v2, v3], stroke);

        let text_center = center - up * CROSS_SIZE;
        if let Some(screen) = world_to_screen(&text_center, data) {
            let cat = &self.config.hud.overlay_text.grenade_lineup;
            let anchor = hud::point_anchor(screen, cat.position, cat.font_size * 0.3);
            let align = cat.align.to_align2();
            self.text_sized(
                painter,
                &grenade.name,
                anchor,
                align,
                cat.color,
                cat.font_size,
            );
            let mut offset = cat.font_size;
            self.text_sized(
                painter,
                format!("{}", grenade.weapon),
                anchor + egui::vec2(0.0, offset),
                align,
                cat.color,
                cat.font_size,
            );
            offset += cat.font_size;
            let text = match (
                grenade.modifiers.duck,
                grenade.modifiers.jump,
                grenade.modifiers.run,
            ) {
                (false, false, false) => "",
                (true, false, false) => "Duck",
                (true, true, false) => "Duck/Jump",
                (true, true, true) => "Duck/Jump/Run",
                (true, false, true) => "Duck/Run",
                (false, true, false) => "Jump",
                (false, true, true) => "Jump/Run",
                (false, false, true) => "Run",
            };
            if !text.is_empty() {
                self.text_sized(
                    painter,
                    text,
                    anchor + egui::vec2(0.0, offset),
                    align,
                    cat.color,
                    cat.font_size,
                );
                offset += cat.font_size;
            }
            if !grenade.description.is_empty() {
                self.text_sized(
                    painter,
                    &grenade.description,
                    anchor + egui::vec2(0.0, offset),
                    align,
                    cat.color,
                    cat.font_size,
                );
            }
        }
    }
}
