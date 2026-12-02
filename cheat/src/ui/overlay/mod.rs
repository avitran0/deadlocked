use std::sync::Arc;

use egui::{Painter, Ui};
use egui_glow::glow;
use shared::Data;

use crate::ui::app::AppState;

mod box_geometry;
mod bvh;
mod entity;
mod geometry;
mod grenade;
mod helpers;
mod hud;
pub mod model;
mod models;
mod opengl;
mod player;
mod player_models;
mod player_sound;

impl AppState {
    pub fn overlay(&mut self, ui: &mut Ui, glow: &Arc<glow::Context>) {
        ui.ctx().set_pixels_per_point(1.0);
        let painter = ui.layer_painter(egui::LayerId::background());

        self.update_state();
        self.ensure_model_renderer(glow);

        let data_arc = self.data.clone();
        let data_guard = data_arc.lock();
        let data = &*data_guard;
        self.handle_bvh(data);

        self.draw_world(&painter, data, glow);
        self.draw_hud(&painter, data);
    }

    fn update_state(&mut self) {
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
    }

    fn ensure_model_renderer(&mut self, glow: &Arc<glow::Context>) {
        if self.model_renderer.is_some() {
            return;
        }
        match model::ModelRenderer::new(glow.clone()) {
            Ok(renderer) => self.model_renderer = Some(Arc::new(renderer)),
            Err(error) => utils::error!("failed to initialize model renderer: {error}"),
        }
    }

    fn draw_world(&self, painter: &Painter, data: &Data, glow: &Arc<glow::Context>) {
        self.overlay_debug(painter, data);
        self.draw_bvh_visualizer(painter, data, glow);
        self.draw_player_models(painter, data);

        if data.esp_active {
            for player in &data.players {
                self.draw_player(painter, player, data);
            }
            if self.config.player.show_friendlies {
                for player in &data.friendlies {
                    self.draw_player(painter, player, data);
                }
            }
        }

        if self.config.hud.dropped_weapons || self.config.hud.grenade_trails.enabled {
            for entity in &data.entities {
                self.draw_entity(painter, entity, data);
            }
        }
    }

    fn draw_hud(&self, painter: &Painter, data: &Data) {
        self.draw_bomb_timer(painter, data);
        self.draw_fov_circle(painter, data);
        self.draw_sniper_crosshair(painter, data);
        self.draw_hitmarker(painter, data);
        self.draw_keybind_list(painter, data);
        self.draw_spectator_list(painter, data);
        self.draw_status_text(painter, data);
        self.grenade_manager(data, painter);
    }
}
