use egui::{Color32, Painter, Pos2, Stroke};
use shared::{Bones, Data, PlayerData};

use crate::{
    config::player::{
        BoxMode, DrawMode, SnaplineAnchor, SnaplineMode, SnaplineTarget, VisibilityMode,
    },
    math::{world_to_screen, world_to_screen_normalized},
    ui::{app::AppState, color::Colors},
};

impl AppState {
    pub fn draw_player(&self, painter: &Painter, player: &PlayerData, data: &Data) {
        match self.config.player.visibility {
            VisibilityMode::InvisibleOnly if player.visible => {
                return;
            }
            _ => {}
        }

        let sound_event = self.player_sounds.get(&player.steam_id);
        let sound_alpha = if self.config.player.sound.enabled {
            self.player_sound_alpha(player, sound_event, data)
        } else {
            None
        };

        let visible_only = self.config.player.visibility == VisibilityMode::VisibleOnly;
        if !visible_only || player.visible {
            self.player_box(painter, player, data, sound_alpha);
            self.player_tracers(painter, player, data, sound_alpha);
        }
        self.skeleton(painter, player, data, sound_alpha);
    }

    pub(super) fn player_color(color: i32) -> Color32 {
        match color {
            0 => Colors::BLUE,
            1 => Colors::GREEN,
            2 => Colors::YELLOW,
            3 => Colors::ORANGE,
            4 => Colors::PURPLE,
            _ => Colors::SUBTEXT,
        }
    }

    fn player_box(&self, painter: &Painter, player: &PlayerData, data: &Data, alpha: Option<f32>) {
        let alpha = match alpha {
            Some(alpha) => alpha.clamp(0.0, 1.0),
            None => 1.0,
        };
        let distance = data
            .local_player
            .position
            .distance(player.position)
            .max(1.0);

        let esp_scale = (500.0 / distance).clamp(0.4, 1.0);
        let line_width = self.config.hud.line_width * esp_scale;

        let health_color = self.health_color(
            player.health,
            player.max_health,
            self.config.player.box_visible_color.a(),
        );
        let mut color = match &self.config.player.draw_box {
            DrawMode::None => health_color,
            DrawMode::Health => health_color,
            DrawMode::Color => {
                if player.visible {
                    self.config.player.box_visible_color
                } else {
                    self.config.player.box_invisible_color
                }
            }
            DrawMode::PlayerColor => Self::player_color(player.color),
        };

        color = Self::alpha(color, alpha);

        let stroke = Stroke::new(line_width, color);

        let Some(corners) = self.projected_world_bounds(player, data) else {
            return;
        };

        if self.config.player.draw_box != DrawMode::None {
            if self.config.player.box_mode == BoxMode::Gap {
                corners.draw_projected_gap(painter, stroke);
            } else {
                painter.rect(
                    egui::Rect::from_min_max(corners.tl, corners.br),
                    0,
                    Color32::TRANSPARENT,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }

        let edge = corners.tl - corners.bl;
        let edge_length = edge.length();
        if edge_length > f32::EPSILON {
            let direction = edge / edge_length;
            let outward = egui::vec2(direction.y, -direction.x);
            let mut offset = outward * line_width * 2.0;
            let draw_bar = |offset: egui::Vec2, fraction: f32, color: Color32| {
                let start = corners.bl + offset;
                painter.line_segment(
                    [start, start + edge * fraction.clamp(0.0, 1.0)],
                    Stroke::new(line_width, Self::alpha(color, alpha)),
                );
            };
            if self.config.player.health_bar {
                draw_bar(
                    offset,
                    player.health.max(0) as f32 / player.max_health.max(1) as f32,
                    health_color,
                );
                offset += outward * line_width * 2.0;
            }
            if self.config.player.armor_bar && player.armor > 0 {
                draw_bar(offset, player.armor as f32 / 100.0, Color32::BLUE);
            }
        }

        let pad = 4.0 * esp_scale;
        let mut offset = 0.0;

        if self.config.player.player_name {
            let cat = &self.config.hud.overlay_text.player_name;
            let fs = cat.font_size * esp_scale;
            let color = if cat.use_player_color {
                Self::player_color(player.color)
            } else {
                cat.color
            };
            let anchor = corners.anchor(cat.position, pad, offset);
            self.text_sized(
                painter,
                &player.name,
                anchor,
                cat.align.to_align2(),
                Self::alpha(color, alpha),
                fs,
            );
            offset += fs;
        }

        if self.config.player.tool_tags {
            let cat = &self.config.hud.overlay_text.player_tool_tags;
            let fs = cat.font_size * esp_scale;
            let color = if cat.use_player_color {
                Self::player_color(player.color)
            } else {
                cat.color
            };
            let anchor = corners.anchor(cat.position, pad, offset);
            if player.has_defuser {
                self.text_sized(
                    painter,
                    "\u{e00f}",
                    anchor,
                    cat.align.to_align2(),
                    Self::alpha(color, alpha),
                    fs,
                );
                offset += fs;
            }
            if player.has_bomb {
                let anchor = corners.anchor(cat.position, pad, offset);
                self.text_sized(
                    painter,
                    "\u{e01e}",
                    anchor,
                    cat.align.to_align2(),
                    Self::alpha(color, alpha),
                    fs,
                );
                offset += fs;
            }
        }

        if self.config.player.armor_tags {
            let cat = &self.config.hud.overlay_text.player_armor_tags;
            let fs = cat.font_size * esp_scale;
            let color = if cat.use_player_color {
                Self::player_color(player.color)
            } else {
                cat.color
            };

            let anchor = corners.anchor(cat.position, pad, offset);

            if player.has_helmet {
                self.text_sized(
                    painter,
                    "\u{e017}",
                    anchor,
                    cat.align.to_align2(),
                    Self::alpha(color, alpha),
                    fs,
                );
            } else if player.armor > 0 {
                self.text_sized(
                    painter,
                    "\u{e03f}",
                    anchor,
                    cat.align.to_align2(),
                    Self::alpha(color, alpha),
                    fs,
                );
            }
        }

        if self.config.player.weapon_icon {
            let icon_cat = &self.config.hud.overlay_text.weapon_icon;
            let ammo_cat = &self.config.hud.overlay_text.ammo_text;
            let ifs = icon_cat.font_size * esp_scale;
            let afs = ammo_cat.font_size * esp_scale;
            let icon_color = if icon_cat.use_player_color {
                Self::player_color(player.color)
            } else {
                icon_cat.color
            };
            let ammo_color = if ammo_cat.use_player_color {
                Self::player_color(player.color)
            } else {
                ammo_cat.color
            };
            let icon_anchor = corners.anchor(icon_cat.position, 0.0, 0.0);
            self.text_sized(
                painter,
                player.weapon.to_icon().to_string(),
                icon_anchor,
                icon_cat.align.to_align2(),
                Self::alpha(icon_color, alpha),
                ifs,
            );
            if player.ammo.0 >= 0 {
                let ammo_anchor = corners.anchor(ammo_cat.position, 0.0, afs);
                self.text_sized(
                    painter,
                    format!("{}/{}", player.ammo.0, player.ammo.1),
                    ammo_anchor,
                    ammo_cat.align.to_align2(),
                    Self::alpha(ammo_color, alpha),
                    afs,
                );
            }
        }
    }

    fn player_tracers(
        &self,
        painter: &Painter,
        player: &PlayerData,
        data: &Data,
        alpha: Option<f32>,
    ) {
        let mode = &self.config.player.snaplines;

        let alpha_col = (alpha.unwrap_or(1.0) * 255.0) as u8;

        let color: Color32 = match mode {
            SnaplineMode::None => return,
            SnaplineMode::Color => self.config.player.snapline_color,
            SnaplineMode::PlayerColor => Self::player_color(player.color),
            SnaplineMode::Distance => {
                const MAX_DIST: f32 = 3000.0;
                let dist: u8 = (data
                    .local_player
                    .position
                    .distance(player.position)
                    .min(MAX_DIST)
                    / MAX_DIST
                    * 255.0) as u8;
                Color32::from_rgba_unmultiplied(255 - dist, dist, 0, alpha_col)
            }
            SnaplineMode::Health => {
                let h: u8 = ((player.health as f32 / player.max_health as f32) * 255.0) as u8;
                Color32::from_rgba_unmultiplied(255 - h, h, 0, alpha_col)
            }
        };

        let stroke = Stroke::new(self.config.hud.line_width, color);

        let target_pos = match self.config.player.snapline_target {
            SnaplineTarget::Position => player.position,
            SnaplineTarget::Head => player.head,
        };

        let y_value = match self.config.player.snapline_anchor {
            SnaplineAnchor::Center => 50.0,
            SnaplineAnchor::Bottom => 100.0,
        };

        let origin = Pos2::new(
            data.window_size.x / 2.0,
            data.window_size.y / 100.0 * y_value,
        );

        let snapline_radius = self.config.player.snapline_radius_gap;
        let target = world_to_screen_normalized(&target_pos, data);

        let direction = target - origin;
        let distance = direction.length();

        let (anchor, target) = match self.config.player.snapline_anchor {
            SnaplineAnchor::Center => {
                let anchor = if distance > snapline_radius {
                    origin + direction * (snapline_radius / distance)
                } else {
                    target
                };

                (anchor, target)
            }
            SnaplineAnchor::Bottom => {
                let target = if distance > snapline_radius {
                    target - direction * (snapline_radius / distance)
                } else {
                    origin
                };

                (origin, target)
            }
        };
        let points = vec![anchor, target];
        painter.line(points, stroke);
    }

    fn skeleton(&self, painter: &Painter, player: &PlayerData, data: &Data, alpha: Option<f32>) {
        let distance = data
            .local_player
            .position
            .distance(player.position)
            .max(1.0);
        let esp_scale = (500.0 / distance).clamp(0.25, 1.0);

        let mut color = match &self.config.player.draw_skeleton {
            DrawMode::None => return,
            DrawMode::Health => self.health_color(
                player.health,
                player.max_health,
                self.config.player.skeleton_color.a(),
            ),
            DrawMode::Color => self.config.player.skeleton_color,
            DrawMode::PlayerColor => Self::player_color(player.color),
        };
        if let Some(alpha) = alpha {
            color = Self::alpha(color, alpha);
        }
        let stroke = Stroke::new(self.config.hud.line_width * esp_scale, color);

        let visible_only = self.config.player.visibility == VisibilityMode::VisibleOnly;
        for (a, b) in &Bones::CONNECTIONS {
            if visible_only
                && (!player
                    .skeleton
                    .get(a.u64() as usize)
                    .is_some_and(|bone| bone.visibility >= 0.5)
                    || !player
                        .skeleton
                        .get(b.u64() as usize)
                        .is_some_and(|bone| bone.visibility >= 0.5))
            {
                continue;
            }

            let Some(a) = player.bones.get(a) else {
                continue;
            };
            let Some(b) = player.bones.get(b) else {
                continue;
            };

            let Some(a) = world_to_screen(a, data) else {
                continue;
            };
            let Some(b) = world_to_screen(b, data) else {
                continue;
            };

            painter.line(vec![a, b], stroke);
        }

        // head circle
        if !self.config.player.head_circle {
            return;
        }
        if visible_only
            && ![Bones::Neck, Bones::Spine3, Bones::Head]
                .iter()
                .all(|bone| {
                    player
                        .skeleton
                        .get(bone.u64() as usize)
                        .is_some_and(|bone| bone.visibility >= 0.5)
                })
        {
            return;
        }
        let Some(neck) = player.bones.get(&Bones::Neck) else {
            return;
        };
        let Some(spine) = player.bones.get(&Bones::Spine3) else {
            return;
        };
        let Some(head) = player.bones.get(&Bones::Head) else {
            return;
        };

        let Some(neck) = world_to_screen(neck, data) else {
            return;
        };
        let Some(spine) = world_to_screen(spine, data) else {
            return;
        };
        let Some(head) = world_to_screen(head, data) else {
            return;
        };

        let radius = (spine.y - neck.y).abs() / 2.4;
        painter.circle_stroke(head, radius, stroke);
    }
}
