use egui::{Align, Button, Ui};

use crate::{
    config::{
        BASE_PATH, CONFIG_PATH, Config, application::write_app_config, available_configs,
        delete_config, parse_config, write_config,
    },
    ui::{
        app::AppState,
        color::Colors,
        grenades::read_grenades,
        gui::helpers::{collapsing_open, open_url, scroll},
    },
};

impl AppState {
    pub fn config_settings(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            let left = &mut cols[0];
            scroll(left, "config_left", |left| self.config_left(left));

            let right = &mut cols[1];

            collapsing_open(right, "Configs", |right| {
                if right.button("Refresh").clicked() {
                    self.config_files.available = available_configs();
                    self.grenade_ui.grenades = read_grenades();
                    self.send_grenades_game();
                }

                right.horizontal(|right| {
                    if right.button("+").clicked() && !self.config_files.new_name.is_empty() {
                        if !self.config_files.new_name.ends_with(".toml") {
                            self.config_files.new_name.push_str(".toml");
                        }
                        let path = CONFIG_PATH.join(&self.config_files.new_name);
                        write_config(&self.config, &path);
                        self.config_files.new_name.clear();
                        self.config_files.current = path;
                        self.config_files.app_config.config_name = self
                            .config_files
                            .current
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .into_owned();
                        write_app_config(&self.config_files.app_config);
                        self.config_files.available = available_configs();
                    }
                    right.text_edit_singleline(&mut self.config_files.new_name);
                });

                scroll(right, "config_right", |right| self.config_right(right));
            });
        });
    }

    fn config_left(&mut self, ui: &mut Ui) {
        collapsing_open(ui, "Config", |ui| {
            if ui.button("Reset").clicked() {
                self.config = Config::default();
                self.send_config_game();
                utils::info!("loaded default config");
            }

            if ui.button("Config Folder").clicked() {
                let url = format!("file://{}", BASE_PATH.display());
                open_url(&url);
            }
        });

        collapsing_open(ui, "Accent Color", |ui| {
            egui::ComboBox::new("accent_color", "Accent Color")
                .selected_text(
                    Colors::ACCENT_COLORS
                        .iter()
                        .find(|c| c.1 == self.config.accent_color)
                        .unwrap_or(&Colors::ACCENT_COLORS[5])
                        .0,
                )
                .show_ui(ui, |ui| {
                    for (name, color) in Colors::ACCENT_COLORS {
                        if ui
                            .add(
                                Button::selectable(color == self.config.accent_color, name)
                                    .fill(color),
                            )
                            .clicked()
                        {
                            self.config.accent_color = color;
                            ui.ctx()
                                .global_style_mut(|style| style.visuals.selection.bg_fill = color);
                            self.send_config_game();
                        }
                    }
                });
        });
    }

    fn config_right(&mut self, ui: &mut Ui) {
        let mut clicked_config = None;
        let mut delete = None;

        for config in &self.config_files.available {
            ui.horizontal(|ui| {
                if ui
                    .add(Button::selectable(
                        *config == self.config_files.current,
                        config.file_name().unwrap().to_str().unwrap(),
                    ))
                    .clicked()
                {
                    clicked_config = Some(config.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Delete").clicked() {
                        delete = Some(config.clone());
                    }
                });
            });
        }

        if let Some(config_path) = clicked_config {
            self.config = parse_config(&config_path);
            self.config_files.current = config_path;
            self.config_files.app_config.config_name = self
                .config_files
                .current
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            write_app_config(&self.config_files.app_config);
            self.send_config_game();
            ui.ctx().global_style_mut(|style| {
                style.visuals.selection.bg_fill = self.config.accent_color
            });
        }

        if let Some(config) = delete {
            delete_config(&config);
            self.config_files.available = available_configs();
            self.config_files.current = self.config_files.available[0].clone();
            self.config_files.app_config.config_name = self
                .config_files
                .current
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            write_app_config(&self.config_files.app_config);
            self.config = parse_config(&self.config_files.current);
        }
    }
}
