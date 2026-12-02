use std::sync::Arc;

use egui::{Color32, PaintCallback, Painter, Pos2, Rect};
use egui_glow::CallbackFn;
use shared::Data;

use crate::{
    config::player::{DrawMode, VisibilityMode},
    ui::{app::AppState, overlay::model},
};

impl AppState {
    pub(super) fn draw_player_models(&self, painter: &Painter, data: &Data) {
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
}
