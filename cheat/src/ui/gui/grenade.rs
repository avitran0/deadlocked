use egui::Ui;

use crate::{
    constants::cs2::GRENADES,
    ui::{
        app::AppState,
        color::Colors,
        grenades::{Grenade, write_grenades},
        gui::helpers::{checkbox, collapsing_open, drag, keybind, scroll},
    },
};

impl AppState {
    pub fn grenade_settings(&mut self, ui: &mut Ui) {
        scroll(ui, "hud", |ui| {
            let mut changed = false;

            collapsing_open(ui, "Lineup Alignment", |ui| {
                changed |= checkbox(ui, "Enabled", &mut self.config.aim.grenade_align.enabled);
                changed |= keybind(
                    ui,
                    "grenade_align_hotkey",
                    "Hotkey",
                    &mut self.config.aim.grenade_align.hotkey,
                );
                changed |= drag(
                    ui,
                    "FOV",
                    egui::DragValue::new(&mut self.config.aim.grenade_align.fov)
                        .range(0.1..=180.0)
                        .speed(0.1)
                        .max_decimals(1)
                        .suffix("°"),
                );
                changed |= drag(
                    ui,
                    "Smooth",
                    egui::DragValue::new(&mut self.config.aim.grenade_align.smooth)
                        .range(0.0..=50.0)
                        .speed(0.1)
                        .max_decimals(1),
                );
            });

            if changed {
                self.send_config_game();
            }

            if self.grenade_ui.current.is_some() {
                self.edit_grenade(ui);
            } else {
                self.record_grenade(ui);
            }

            // grenade list
            ui.collapsing("Grenade List", |ui| {
                self.grenade_list(ui);
            });
        });
    }

    fn grenade_list(&mut self, ui: &mut Ui) {
        let mut should_write = false;

        for (map, grenades) in self.grenade_ui.grenades.iter_mut() {
            let mut delete_grenade_index = None;

            ui.collapsing(map, |ui| {
                for (index, grenade) in grenades.iter().enumerate() {
                    let active = match &self.grenade_ui.current {
                        Some(grenade) => &grenade.0 == map && grenade.1 == index,
                        None => false,
                    };
                    ui.horizontal(|ui| {
                        if ui.selectable_label(active, &grenade.name).clicked() {
                            self.grenade_ui.current = match self.grenade_ui.current {
                                Some((ref g_map, ref g_index))
                                    if g_map == map && *g_index == index =>
                                {
                                    None
                                }
                                _ => Some((map.to_owned(), index)),
                            };
                        }
                        if ui.button("Delete").clicked() {
                            delete_grenade_index = Some(index);
                        }
                    });
                }
                if let Some(index) = delete_grenade_index {
                    grenades.remove(index);
                    should_write = true;
                }
            });
        }

        if should_write {
            write_grenades(&self.grenade_ui.grenades);
            self.send_grenades_game();
        }
    }

    fn record_grenade(&mut self, ui: &mut Ui) {
        collapsing_open(ui, "Add Grenade", |ui| {
            let data = self.data.lock();

            if !data.in_game {
                ui.label("Not in game.");
                return;
            }

            let grenade = if !GRENADES.contains(&data.local_player.weapon) {
                ui.colored_label(Colors::YELLOW, "Invalid Weapon");
                return;
            } else {
                &data.local_player.weapon
            };

            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.grenade_ui.new_grenade.name);
                ui.label("Name");
            });

            ui.horizontal(|ui| {
                ui.text_edit_multiline(&mut self.grenade_ui.new_grenade.description);
                ui.label("Instructions");
            });

            ui.checkbox(&mut self.grenade_ui.new_grenade.modifiers.jump, "Jump");
            ui.checkbox(&mut self.grenade_ui.new_grenade.modifiers.duck, "Duck");
            ui.checkbox(&mut self.grenade_ui.new_grenade.modifiers.run, "Run");

            if ui.button("Save").clicked() {
                let map = &data.map_name;
                let grenade_list = match self.grenade_ui.grenades.get_mut(map) {
                    Some(list) => list,
                    None => {
                        self.grenade_ui.grenades.insert(map.to_owned(), Vec::new());
                        self.grenade_ui.grenades.get_mut(map).unwrap()
                    }
                };

                let mut new_grenade = Grenade::new();
                std::mem::swap(&mut new_grenade, &mut self.grenade_ui.new_grenade);

                new_grenade.weapon = grenade.clone();
                new_grenade.position = data.local_player.position;
                new_grenade.view_angles = data.view_angles;

                grenade_list.push(new_grenade);
                write_grenades(&self.grenade_ui.grenades);
                self.send_grenades_game();
            }
        });
    }

    fn edit_grenade(&mut self, ui: &mut Ui) {
        collapsing_open(ui, "Edit Grenade", |ui| {
            let (map, index) = match &self.grenade_ui.current {
                Some(grenade) => grenade,
                None => return,
            };

            let Some(grenades) = self.grenade_ui.grenades.get_mut(map) else {
                return;
            };
            let Some(grenade) = grenades.get_mut(*index) else {
                return;
            };

            let mut changed = false;

            ui.horizontal(|ui| {
                changed |= ui.text_edit_singleline(&mut grenade.name).changed();
                ui.label("Name");
            });

            ui.horizontal(|ui| {
                changed |= ui.text_edit_multiline(&mut grenade.description).changed();
                ui.label("Description");
            });

            changed |= ui.checkbox(&mut grenade.modifiers.jump, "Jump").changed();
            changed |= ui.checkbox(&mut grenade.modifiers.duck, "Duck").changed();
            changed |= ui.checkbox(&mut grenade.modifiers.run, "Run").changed();

            if changed {
                write_grenades(&self.grenade_ui.grenades);
                self.send_grenades_game();
            }
        });
    }
}
