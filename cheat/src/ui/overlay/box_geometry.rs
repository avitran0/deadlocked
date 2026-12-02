use std::collections::HashMap;

use egui::{Painter, Pos2, Stroke, pos2};
use shared::{Data, PlayerData};

use crate::{
    config::text::TextPosition,
    math::{CYLINDER_SAMPLES, world_to_screen},
    ui::app::AppState,
};

impl AppState {
    pub(super) fn projected_world_bounds(
        &self,
        player: &PlayerData,
        data: &Data,
    ) -> Option<BoxCorners> {
        let min = player.collision_mins;
        let max = player.collision_maxs;
        if !min.is_finite() || !max.is_finite() || min.cmpgt(max).any() || min == max {
            return None;
        }
        const SAMPLES: usize = CYLINDER_SAMPLES;
        let center = (min + max) * 0.5;
        let radius = 0.5 * (max.x - min.x).abs().max((max.y - min.y).abs());
        let mut points = [Pos2::ZERO; CYLINDER_SAMPLES * 2];
        for layer in 0..2 {
            let z = if layer == 0 { min.z } else { max.z };
            for i in 0..SAMPLES {
                let angle = std::f32::consts::TAU * i as f32 / SAMPLES as f32;
                let local = glam::Vec3::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                    z,
                );
                points[layer * SAMPLES + i] =
                    world_to_screen(&player.collision_transform.transform_point3(local), data)?;
            }
        }
        let left = (0..SAMPLES).min_by(|a, b| {
            points[*a]
                .x
                .min(points[*a + SAMPLES].x)
                .partial_cmp(&points[*b].x.min(points[*b + SAMPLES].x))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        let right = (0..SAMPLES).max_by(|a, b| {
            points[*a]
                .x
                .max(points[*a + SAMPLES].x)
                .partial_cmp(&points[*b].x.max(points[*b + SAMPLES].x))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        Some(BoxCorners {
            tl: points[left + SAMPLES],
            tr: points[right + SAMPLES],
            bl: points[left],
            br: points[right],
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct BoxCorners {
    pub tl: Pos2,
    pub tr: Pos2,
    pub bl: Pos2,
    pub br: Pos2,
}

impl BoxCorners {
    pub fn from_points<K>(screen_bones: &HashMap<K, Pos2>) -> Option<Self> {
        let screen_positions: Vec<&Pos2> = screen_bones.values().collect();

        if screen_positions.len() < 2 {
            return None;
        }

        let min_x = screen_positions
            .iter()
            .map(|p| p.x)
            .reduce(f32::min)
            .unwrap();
        let max_x = screen_positions
            .iter()
            .map(|p| p.x)
            .reduce(f32::max)
            .unwrap();
        let min_y = screen_positions
            .iter()
            .map(|p| p.y)
            .reduce(f32::min)
            .unwrap();
        let max_y = screen_positions
            .iter()
            .map(|p| p.y)
            .reduce(f32::max)
            .unwrap();

        let margin_x = (max_x - min_x) * 0.1;
        let margin_y = (max_y - min_y) * 0.1;

        Some(Self {
            tl: pos2(min_x - margin_x, min_y - margin_y),
            tr: pos2(max_x + margin_x, min_y - margin_y),
            bl: pos2(min_x - margin_x, max_y + margin_y),
            br: pos2(max_x + margin_x, max_y + margin_y),
        })
    }

    pub fn draw_projected_gap(&self, painter: &Painter, stroke: Stroke) {
        let Self { tl, tr, bl, br } = *self;
        let width = (tr - tl).length();
        let height = (bl - tl).length();
        let gap = width.max(height) / 8.0;
        let corner = width.max(height) / 4.0 - 2.0;
        let mark = |point: Pos2, first: Pos2, second: Pos2| {
            painter.line(
                vec![
                    point + (first - point).normalized() * gap,
                    point,
                    point + (second - point).normalized() * corner,
                ],
                stroke,
            );
        };
        mark(tl, tr, bl);
        mark(tr, tl, br);
        mark(bl, br, tl);
        mark(br, bl, tr);
    }

    pub fn draw_gap(&self, painter: &Painter, stroke: Stroke) {
        let Self { tl, tr, bl, br } = *self;
        let gap_size = (tr.x - tl.x) / 8.0; // eighth of width
        let corner_length = (tr.x - tl.x) / 4.0 - 2.0; // quarter width minus small offset

        painter.line(
            vec![
                pos2(tl.x + gap_size, tl.y),
                tl,
                pos2(tl.x, tl.y + corner_length),
            ],
            stroke,
        );

        painter.line(
            vec![
                pos2(tr.x - gap_size, tr.y),
                tr,
                pos2(tr.x, tr.y + corner_length),
            ],
            stroke,
        );

        painter.line(
            vec![
                pos2(bl.x + gap_size, bl.y),
                bl,
                pos2(bl.x, bl.y - corner_length),
            ],
            stroke,
        );

        painter.line(
            vec![
                pos2(br.x - gap_size, br.y),
                br,
                pos2(br.x, br.y - corner_length),
            ],
            stroke,
        );
    }

    pub fn anchor(&self, position: TextPosition, pad: f32, offset: f32) -> Pos2 {
        let Self { tl, tr, bl, br } = *self;
        let top = pos2((tl.x + tr.x) / 2.0, tl.y);
        let bottom = pos2((bl.x + br.x) / 2.0, bl.y);
        let center = pos2((tl.x + br.x) / 2.0, (tl.y + bl.y) / 2.0);
        let center_left = pos2(tl.x, (tl.y + bl.y) / 2.0);
        let center_right = pos2(tr.x, (tr.y + br.y) / 2.0);
        match position {
            TextPosition::TopLeft => pos2(tl.x + pad, tl.y + offset),
            TextPosition::TopCenter => pos2(top.x, tl.y + offset),
            TextPosition::TopRight => pos2(tr.x + pad, tr.y + offset),
            TextPosition::CenterLeft => pos2(center_left.x + pad, center_left.y + offset),
            TextPosition::Center => pos2(center.x, center.y + offset),
            TextPosition::CenterRight => pos2(center_right.x + pad, center_right.y + offset),
            TextPosition::BottomLeft => pos2(bl.x + pad, bl.y + offset),
            TextPosition::BottomCenter => pos2(bottom.x, bl.y + offset),
            TextPosition::BottomRight => pos2(br.x + pad, bl.y + offset),
        }
    }
}
