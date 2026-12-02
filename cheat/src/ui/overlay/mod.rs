use std::sync::Arc;

use egui::{Align2, Color32, PaintCallback, Painter, Pos2, Rect, Shape, Stroke, Ui, pos2};
use egui_glow::{CallbackFn, glow};
use glam::{Vec3, vec3};
use shared::{Data, Weapon};

use crate::{
    config::{
        aim::AimbotConfig,
        player::{DrawMode, VisibilityMode},
    },
    math::world_to_screen,
    ui::{app::AppState, grenades::Grenade},
};

mod bvh;
mod entity;
mod hud;
pub mod model;
mod models;
mod opengl;
mod player;

impl AppState {
    fn aimbot_config(&self, weapon: &Weapon) -> &AimbotConfig {
        if let Some(weapon_config) = self.config.aim.weapons.get(weapon)
            && weapon_config.aimbot.enable_override
        {
            return &weapon_config.aimbot;
        }
        &self.config.aim.global.aimbot
    }

    pub fn overlay(&mut self, ui: &mut Ui, glow: &Arc<glow::Context>) {
        ui.ctx().set_pixels_per_point(1.0);
        let painter = ui.layer_painter(egui::LayerId::background());

        self.update_trails();
        self.update_player_sounds();
        let (in_game, hit_sequence, kill_sequence) = {
            let data = self.data.lock();
            (data.in_game, data.hit_sequence, data.kill_sequence)
        };
        self.hitmarker.update(
            &self.config.hud.hitmarker,
            in_game,
            hit_sequence,
            kill_sequence,
        );
        let data_arc = self.data.clone();
        let data_guard = data_arc.lock();
        let data = &*data_guard;
        self.handle_bvh(data);

        if self.model_renderer.is_none() {
            match model::ModelRenderer::new(glow.clone()) {
                Ok(renderer) => self.model_renderer = Some(Arc::new(renderer)),
                Err(error) => utils::error!("failed to initialize model renderer: {error}"),
            }
        }

        self.overlay_debug(&painter, data);
        self.draw_bvh_visualizer(&painter, data, glow);
        self.draw_player_models(&painter, data);

        for player in &data.players {
            if data.esp_active {
                self.draw_player(&painter, player, data);
            }
        }

        if self.config.player.show_friendlies {
            for player in &data.friendlies {
                if data.esp_active {
                    self.draw_player(&painter, player, data);
                }
            }
        }

        if self.config.hud.dropped_weapons || self.config.hud.grenade_trails.enabled {
            for entity in &data.entities {
                self.draw_entity(&painter, entity, data);
            }
        }

        self.draw_bomb_timer(&painter, data);
        self.draw_fov_circle(&painter, data);
        self.draw_sniper_crosshair(&painter, data);
        self.draw_hitmarker(&painter, data);
        self.draw_keybind_list(&painter, data);
        self.draw_spectator_list(&painter, data);

        let mut status_offset = 0.0;
        if data.aimbot_active {
            let cat = &self.config.hud.overlay_text.status_text;
            self.text_sized(
                &painter,
                "aimbot active",
                hud::screen_anchor(
                    [data.window_size.x, data.window_size.y],
                    cat.position,
                    8.0,
                    8.0 + status_offset,
                ),
                cat.align.to_align2(),
                cat.color,
                cat.font_size,
            );
            status_offset += cat.font_size;
        }

        if data.triggerbot_active {
            let cat = &self.config.hud.overlay_text.status_text;
            self.text_sized(
                &painter,
                "trigger active",
                hud::screen_anchor(
                    [data.window_size.x, data.window_size.y],
                    cat.position,
                    8.0,
                    8.0 + status_offset,
                ),
                cat.align.to_align2(),
                cat.color,
                cat.font_size,
            );
            status_offset += cat.font_size;
        }

        if data.grenade_align_active {
            let cat = &self.config.hud.overlay_text.status_text;
            self.text_sized(
                &painter,
                "grenade align active",
                hud::screen_anchor(
                    [data.window_size.x, data.window_size.y],
                    cat.position,
                    8.0,
                    8.0 + status_offset,
                ),
                cat.align.to_align2(),
                cat.color,
                cat.font_size,
            );
        }

        self.grenade_manager(data, &painter);
    }

    fn draw_player_models(&self, painter: &Painter, data: &Data) {
        let Some(renderer) = self.model_renderer.as_ref() else {
            return;
        };
        if !data.esp_active || self.config.player.draw_model == DrawMode::None {
            return;
        }

        let view = data.view_matrix.to_cols_array();
        let window = data.window_size;
        let players = data.players.iter().chain(
            self.config
                .player
                .show_friendlies
                .then_some(data.friendlies.iter())
                .into_iter()
                .flatten(),
        );
        for player in players {
            match self.config.player.visibility {
                VisibilityMode::InvisibleOnly if player.visible => {
                    continue;
                }
                VisibilityMode::VisibleOnly
                    if !player.skeleton.iter().any(|bone| bone.visibility >= 0.5) =>
                {
                    continue;
                }
                _ => {}
            }

            let sound_event = self.player_sounds.get(&player.steam_id);
            let sound_alpha = if self.config.player.sound.enabled {
                self.player_sound_alpha(player, sound_event, data)
                    .unwrap_or(1.0)
            } else {
                1.0
            };
            if player.skeleton.is_empty() {
                continue;
            }
            let renderer = renderer.clone();
            let model_name = player.model_name.clone();
            let skeleton = player.skeleton.clone();
            let (visible, invisible) = match self.config.player.draw_model {
                DrawMode::None => (Color32::WHITE, Color32::WHITE),
                DrawMode::Color => (
                    self.config.player.model_visible_color,
                    self.config.player.model_invisible_color,
                ),
                DrawMode::Health => (
                    self.health_color(
                        player.health,
                        player.max_health,
                        self.config.player.model_visible_color.a(),
                    ),
                    self.health_color(
                        player.health,
                        player.max_health,
                        self.config.player.model_invisible_color.a(),
                    ),
                ),
                DrawMode::PlayerColor => {
                    let color = Self::player_color(player.color);
                    (
                        Color32::from_rgba_unmultiplied(
                            color.r(),
                            color.g(),
                            color.b(),
                            self.config.player.model_visible_color.a(),
                        ),
                        Color32::from_rgba_unmultiplied(
                            color.r(),
                            color.g(),
                            color.b(),
                            self.config.player.model_invisible_color.a(),
                        ),
                    )
                }
            };
            let alpha_color = |color: Color32, alpha: f32| {
                Color32::from_rgba_unmultiplied(
                    color.r(),
                    color.g(),
                    color.b(),
                    (color.a() as f32 * alpha) as u8,
                )
            };
            let visible = alpha_color(visible, sound_alpha);
            let invisible = alpha_color(invisible, sound_alpha);
            let mode = self.config.player.model_mode;
            let visible_only = self.config.player.visibility == VisibilityMode::VisibleOnly;
            let callback = CallbackFn::new(move |info, painter| {
                let viewport = info.viewport_in_pixels();
                renderer.render(
                    painter.gl(),
                    model::ModelRenderParams {
                        model_name: &model_name,
                        skeleton: &skeleton,
                        viewport: (
                            viewport.left_px,
                            viewport.from_bottom_px,
                            viewport.width_px,
                            viewport.height_px,
                        ),
                        view: &view,
                        model: &model::model_matrix(),
                        visible_color: visible.to_normalized_gamma_f32(),
                        invisible_color: invisible.to_normalized_gamma_f32(),
                        visible_only,
                        mode,
                    },
                );
            });
            painter.add(PaintCallback {
                rect: Rect::from_min_size(Pos2::ZERO, egui::vec2(window.x, window.y)),
                callback: Arc::new(callback),
            });
        }
    }

    fn grenade_manager(&self, data: &Data, painter: &Painter) {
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

    fn grenade_circle(&self, data: &Data, grenade: &Grenade, painter: &Painter) {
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

    fn grenade_indicator(&self, data: &Data, grenade: &Grenade, painter: &Painter) {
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

    fn health_color(&self, health: i32, max_health: i32, alpha: u8) -> Color32 {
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

    fn text_sized(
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

fn convex_hull(points: &[Vec3]) -> Vec<Vec3> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let mut sorted_points: Vec<Vec3> = points.iter().filter(|p| !p.is_nan()).copied().collect();
    sorted_points.sort_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut deduped: Vec<Vec3> = Vec::with_capacity(sorted_points.len());
    for point in sorted_points {
        let is_duplicate = deduped
            .last()
            .is_some_and(|last| point.x == last.x && point.y == last.y);
        if !is_duplicate {
            deduped.push(point);
        }
    }

    if deduped.len() <= 2 {
        return deduped;
    }

    let mut lower = Vec::new();
    for point in &deduped {
        while lower.len() >= 2
            && cross(&lower[lower.len() - 2], &lower[lower.len() - 1], point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }

    let mut upper = Vec::new();
    for point in deduped.iter().rev() {
        while upper.len() >= 2
            && cross(&upper[upper.len() - 2], &upper[upper.len() - 1], point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }

    upper.pop();
    lower.pop();

    lower.append(&mut upper);
    lower
}

fn cross(o: &Vec3, a: &Vec3, b: &Vec3) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}
