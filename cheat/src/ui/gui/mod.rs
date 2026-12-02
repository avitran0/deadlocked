use std::time::Duration;

use egui::{Align, Ui};
use shared::Data;

use crate::{
    config::{aim::WeaponConfig, write_config},
    message::{GameMessage, GameStatus, RadarMessage},
    ui::{
        app::{App, AppState},
        color::Colors,
        gui::{
            aimbot::AimbotTab,
            helpers::{open_url, text_settings_popup},
        },
        window_context::WindowContext,
    },
    update::UpdateStatus,
};

pub mod aimbot;
mod application;
mod config;
mod grenade;
mod helpers;
mod hitmarker;
mod hud;
mod player;
mod radar;
mod r#unsafe;

#[derive(PartialEq)]
pub enum Tab {
    Aimbot,
    Player,
    Hud,
    Hitmarker,
    Grenades,
    Unsafe,
    Radar,
    Config,
    Application,
}

impl AppState {
    pub fn send_config_game(&self) {
        self.send_message_game(GameMessage::Config(Box::new(self.config.clone())));
        self.save();
    }

    pub fn send_grenades_game(&self) {
        self.send_message_game(GameMessage::Grenades(Box::new(
            self.grenade_ui.grenades.clone(),
        )));
    }

    pub fn send_message_game(&self, message: GameMessage) {
        if self.channel_game.send(message).is_err() {
            std::process::exit(1);
        }
    }

    pub fn send_config_radar(&self) {
        self.send_message_radar(RadarMessage::Config {
            config: self.config.radar.clone(),
            uuid: self.config_files.app_config.radar_uuid,
        });
        self.save();
    }

    pub fn send_message_radar(&self, message: RadarMessage) {
        if self.channel_radar.send(message).is_err() {
            std::process::exit(1);
        }
    }

    fn save(&self) {
        write_config(&self.config, &self.config_files.current);
    }

    pub(crate) fn gui(&mut self, ui: &mut Ui) {
        ui.ctx().set_pixels_per_point(self.gui_state.display_scale);
        egui::Panel::left("sidebar")
            .resizable(false)
            .show(ui, |ui| {
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Aimbot, "Aimbot");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Player, "Player");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Hud, "Hud");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Hitmarker, "Hitmarker");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Grenades, "Grenades");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Unsafe, "Unsafe");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Radar, "Radar");
                ui.selectable_value(&mut self.gui_state.current_tab, Tab::Config, "Config");
                ui.selectable_value(
                    &mut self.gui_state.current_tab,
                    Tab::Application,
                    "Application",
                );

                ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                    ui.label(concat!("v", env!("CARGO_PKG_VERSION")));

                    if ui.button("Report Issue").clicked() {
                        open_url("https://github.com/avitran0/deadlocked/issues");
                    }

                    ui.label(egui::RichText::new(format!("{}", self.game_status)).color(
                        match self.game_status {
                            GameStatus::Working => Colors::GREEN,
                            GameStatus::NotStarted => Colors::YELLOW,
                        },
                    ));

                    let frame_avg = if self.frame_times.is_empty() {
                        0.0f32
                    } else {
                        let frame_sum =
                            self.frame_times.iter().sum::<Duration>().as_secs_f32() * 1000.0;
                        frame_sum / self.frame_times.len() as f32
                    };
                    ui.label(format!("{frame_avg:.1} ms"));
                });
            });

        egui::CentralPanel::default().show(ui, |ui| match self.gui_state.current_tab {
            Tab::Aimbot => self.aimbot_settings(ui),
            Tab::Player => self.player_settings(ui),
            Tab::Hud => self.hud_settings(ui),
            Tab::Hitmarker => self.hitmarker_settings(ui),
            Tab::Grenades => self.grenade_settings(ui),
            Tab::Unsafe => self.unsafe_settings(ui),
            Tab::Radar => self.radar_settings(ui),
            Tab::Config => self.config_settings(ui),
            Tab::Application => self.application_settings(ui),
        });

        self.render_text_popups(ui);

        self.render_error_popup(ui);

        if self.popups.update {
            let mut close = false;
            egui::Window::new("Update Available")
                .id(egui::Id::unique("update_popup"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    if let UpdateStatus::Available { version, url } = &self.update_status {
                        ui.label(
                            egui::RichText::new(format!("Update {version} available!"))
                                .color(Colors::YELLOW)
                                .size(18.0),
                        );
                        ui.separator();
                        ui.label("A new version of deadlocked is ready to download.");
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Download").clicked() {
                                open_url(url);
                            }
                            if ui.button("Dismiss").clicked() {
                                close = true;
                            }
                        });
                    }
                });
            if close {
                self.popups.update = false;
            }
        }

        if self.popups.debug {
            let mut close = false;
            egui::Window::new("Debug Mode Warning")
                .id(egui::Id::unique("debug_mode_warning_popup"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(egui::RichText::new("Debug mode is enabled").color(Colors::YELLOW));
                    ui.label("You should run it in release mode instead.");
                    ui.separator();
                    if ui.button("Continue").clicked() {
                        close = true;
                    }
                });
            if close {
                self.popups.debug = false;
            }
        }

        if self.popups.omarchy {
            let mut close = false;
            egui::Window::new("Omarchy Warning")
                .id(egui::Id::unique("omarchy_warning_popup"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(
                        egui::RichText::new(
                            "Warning: Omarchy is part of the normalization of fascism in open source.",
                        )
                        .color(Colors::YELLOW)
                        .size(18.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        "DHH's Linux distribution is backed by the Omacom Foundation and a network of wealthy tech executives and companies. The article documents the white-nationalist and far-right politics behind that funding.",
                    );
                    ui.add_space(8.0);
                    ui.label("I would greatly suggest picking another distro.");
                    ui.add_space(8.0);
                    ui.label("Read the article for the full context:");
                    if ui
                        .link("Normalized Fascism in Open Source: $12 Million Given to DHH")
                        .clicked()
                    {
                        open_url(
                            "https://brennan.day/normalized-fascism-in-open-source-12-million-given-to-dhh/",
                        );
                    }
                    ui.separator();
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            if close {
                self.popups.omarchy = false;
            }
        }
    }

    fn weapon_config(&mut self) -> &mut WeaponConfig {
        if self.gui_state.aimbot_tab == AimbotTab::Weapon {
            self.config
                .aim
                .weapons
                .get_mut(&self.gui_state.aimbot_weapon)
                .unwrap()
        } else {
            &mut self.config.aim.global
        }
    }

    fn render_error_popup(&mut self, ui: &mut Ui) {
        let Some(error) = self.popups.errors.first() else {
            return;
        };

        let mut dismiss = false;
        egui::Window::new(&error.title)
            .id(egui::Id::unique("error_popup"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .max_width(480.0)
            .show(ui.ctx(), |ui| {
                ui.label(&error.message);
                if let Some(details) = &error.details {
                    egui::CollapsingHeader::new("Details")
                        .id_salt(("error_details", &error.id))
                        .show(ui, |ui| {
                            ui.monospace(details);
                        });
                }
                if !error.fixes.is_empty() {
                    egui::CollapsingHeader::new("Suggestions")
                        .id_salt(("error_suggestions", &error.id))
                        .show(ui, |ui| {
                            for fix in &error.fixes {
                                ui.label(format!("\u{2022} {fix}"));
                            }
                        });
                }
                let remaining = self.popups.errors.len() - 1;
                ui.horizontal(|ui| {
                    if ui.button("Dismiss").clicked() {
                        dismiss = true;
                    }
                    if remaining > 0 {
                        ui.label(format!("{remaining} more"));
                    }
                });
            });
        if dismiss {
            self.popups.errors.remove(0);
        }
    }

    fn render_text_popups(&mut self, ui: &mut Ui) {
        let text = &mut self.config.hud.overlay_text;
        let mut changed = false;
        changed |= text_settings_popup(
            ui,
            "Status Text",
            &mut text.status_text,
            &mut self.popups.text,
            "status_text",
        );
        changed |= text_settings_popup(
            ui,
            "Player Name",
            &mut text.player_name,
            &mut self.popups.text,
            "player_name",
        );
        changed |= text_settings_popup(
            ui,
            "Player Armor Tags",
            &mut text.player_armor_tags,
            &mut self.popups.text,
            "player_armor_tags",
        );
        changed |= text_settings_popup(
            ui,
            "Player Tool Tags",
            &mut text.player_tool_tags,
            &mut self.popups.text,
            "player_tool_tags",
        );
        changed |= text_settings_popup(
            ui,
            "Weapon Icon",
            &mut text.weapon_icon,
            &mut self.popups.text,
            "weapon_icon",
        );
        changed |= text_settings_popup(
            ui,
            "Ammo",
            &mut text.ammo_text,
            &mut self.popups.text,
            "ammo_text",
        );
        changed |= text_settings_popup(
            ui,
            "Weapon Name",
            &mut text.weapon_name,
            &mut self.popups.text,
            "weapon_name",
        );
        changed |= text_settings_popup(
            ui,
            "Bomb Timer",
            &mut text.bomb_timer,
            &mut self.popups.text,
            "bomb_timer",
        );
        changed |= text_settings_popup(
            ui,
            "Grenade Name",
            &mut text.grenade_name,
            &mut self.popups.text,
            "grenade_name",
        );
        changed |= text_settings_popup(
            ui,
            "Grenade Lineup",
            &mut text.grenade_lineup,
            &mut self.popups.text,
            "grenade_lineup",
        );
        changed |= text_settings_popup(
            ui,
            "Keybind List",
            &mut text.keybind_list,
            &mut self.popups.text,
            "keybind_list",
        );
        changed |= text_settings_popup(
            ui,
            "Spectator List",
            &mut text.spectator_list,
            &mut self.popups.text,
            "spectator_list",
        );
        if changed {
            self.send_config_game();
        }
    }
}

impl App {
    pub(crate) fn update_overlay_window(overlay: &WindowContext, data: &Data) {
        use winit::dpi::PhysicalPosition;
        let position =
            PhysicalPosition::new(data.window_position.x as i32, data.window_position.y as i32);
        if !match overlay.window().outer_position() {
            Ok(pos) => pos == position,
            Err(_) => false,
        } {
            overlay.window().set_outer_position(position);
        }

        let size = winit::dpi::PhysicalSize::new(
            data.window_size.x.max(1.0) as u32,
            data.window_size.y.max(1.0) as u32,
        );
        if overlay.window().inner_size() != size {
            let _ = overlay.window().request_inner_size(size);
        }
    }
}
