// Gestor de zonas y plantillas estilo Windows 11, 1-a-1 con renderer/app.js.
use egui::{Pos2, Rect, Vec2};
use std::collections::HashSet;

pub const GAP: f32 = 6.0;
pub const EDGE: f32 = 30.0;
pub const EPS: f32 = 0.004;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    TwoCol,
    ThreeCol,
    TwoRow,
    TwoByTwo,
    BigL,
    Full,
}

pub const ALL_PRESETS: [LayoutPreset; 6] = [
    LayoutPreset::TwoCol,
    LayoutPreset::ThreeCol,
    LayoutPreset::TwoRow,
    LayoutPreset::TwoByTwo,
    LayoutPreset::BigL,
    LayoutPreset::Full,
];

impl LayoutPreset {
    pub fn i18n_key(self) -> &'static str {
        match self {
            LayoutPreset::TwoCol => "lay2col",
            LayoutPreset::ThreeCol => "lay3col",
            LayoutPreset::TwoRow => "lay2row",
            LayoutPreset::TwoByTwo => "lay2x2",
            LayoutPreset::BigL => "laybigL",
            LayoutPreset::Full => "layfull",
        }
    }

    pub fn zones(self) -> Vec<[f32; 4]> {
        match self {
            LayoutPreset::TwoCol => vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
            LayoutPreset::ThreeCol => vec![
                [0.0, 0.0, 1.0 / 3.0, 1.0],
                [1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0],
                [2.0 / 3.0, 0.0, 1.0 / 3.0, 1.0],
            ],
            LayoutPreset::TwoRow => vec![[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 0.5]],
            LayoutPreset::TwoByTwo => vec![
                [0.0, 0.0, 0.5, 0.5],
                [0.5, 0.0, 0.5, 0.5],
                [0.0, 0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5, 0.5],
            ],
            LayoutPreset::BigL => vec![
                [0.0, 0.0, 0.62, 1.0],
                [0.62, 0.0, 0.38, 0.5],
                [0.62, 0.5, 0.38, 0.5],
            ],
            LayoutPreset::Full => vec![[0.0, 0.0, 1.0, 1.0]],
        }
    }
}

pub fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

pub fn zone_rect(z: [f32; 4], desk: Rect) -> Rect {
    let min = Pos2::new(
        desk.min.x + z[0] * desk.width() + GAP / 2.0,
        desk.min.y + z[1] * desk.height() + GAP / 2.0,
    );
    let size = Vec2::new(
        (z[2] * desk.width() - GAP).max(80.0),
        (z[3] * desk.height() - GAP).max(60.0),
    );
    Rect::from_min_size(min, size)
}

pub fn grid_zones(n: usize) -> Vec<[f32; 4]> {
    if n == 0 {
        return Vec::new();
    }
    let cols = (n as f32).sqrt().ceil() as usize;
    let rows = (n + cols - 1) / cols;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let c = i % cols;
        let r = i / cols;
        let in_row = cols.min(n - r * cols);
        out.push([
            c as f32 / in_row as f32,
            r as f32 / rows as f32,
            1.0 / in_row as f32,
            1.0 / rows as f32,
        ]);
    }
    out
}

/// Parte la zona mas grande por su lado largo.
pub fn grow_zones(zones: &mut Vec<[f32; 4]>, desk: Rect) -> Option<usize> {
    if zones.is_empty() {
        return None;
    }
    let mut bi = 0;
    let mut best = -1.0f32;
    for (i, z) in zones.iter().enumerate() {
        let area = z[2] * desk.width() * z[3] * desk.height();
        if area > best {
            best = area;
            bi = i;
        }
    }
    let z = zones[bi];
    if z[2] * desk.width() >= z[3] * desk.height() {
        let w = z[2] / 2.0;
        zones[bi] = [z[0], z[1], w, z[3]];
        zones.push([z[0] + w, z[1], w, z[3]]);
    } else {
        let h = z[3] / 2.0;
        zones[bi] = [z[0], z[1], z[2], h];
        zones.push([z[0], z[1] + h, z[2], h]);
    }
    Some(zones.len() - 1)
}

pub fn edge_target(pos: Pos2, desk: Rect) -> Option<(LayoutPreset, usize)> {
    let px = pos.x - desk.min.x;
    let py = pos.y - desk.min.y;
    let w = desk.width();
    let h = desk.height();
    let left = px < EDGE;
    let right = px > w - EDGE;
    let top = py < EDGE;
    let bottom = py > h - EDGE;
    let upper = py < h * 0.3;
    let lower = py > h * 0.7;

    if left && upper {
        return Some((LayoutPreset::TwoByTwo, 0));
    }
    if right && upper {
        return Some((LayoutPreset::TwoByTwo, 1));
    }
    if left && lower {
        return Some((LayoutPreset::TwoByTwo, 2));
    }
    if right && lower {
        return Some((LayoutPreset::TwoByTwo, 3));
    }
    if left {
        return Some((LayoutPreset::TwoCol, 0));
    }
    if right {
        return Some((LayoutPreset::TwoCol, 1));
    }
    if top {
        return Some((LayoutPreset::Full, 0));
    }
    if bottom {
        return Some((LayoutPreset::TwoRow, 1));
    }
    None
}

#[derive(Debug, Clone)]
pub struct Divider {
    pub vertical: bool,
    pub at: f32,
    pub span_start: f32,
    pub span_end: f32,
    pub before: Vec<usize>,
    pub after: Vec<usize>,
    pub rect: Rect,
}

pub fn compute_dividers(zones: &[[f32; 4]], used: &HashSet<usize>, desk: Rect) -> Vec<Divider> {
    if zones.is_empty() || used.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for vertical in [true, false] {
        let key = if vertical { 0 } else { 1 };
        let size = if vertical { 2 } else { 3 };
        let ok = if vertical { 1 } else { 0 };
        let os = if vertical { 3 } else { 2 };

        let mut coords: Vec<i32> = Vec::new();
        for (i, z) in zones.iter().enumerate() {
            if used.contains(&i) && z[key] > EPS {
                let q = (z[key] * 10000.0).round() as i32;
                if !coords.contains(&q) {
                    coords.push(q);
                }
            }
        }
        for q in coords {
            let at = q as f32 / 10000.0;
            let mut before = Vec::new();
            let mut after = Vec::new();
            for (i, z) in zones.iter().enumerate() {
                if !used.contains(&i) {
                    continue;
                }
                if near(z[key], at) {
                    after.push(i);
                }
                if near(z[key] + z[size], at) {
                    before.push(i);
                }
            }
            if before.is_empty() || after.is_empty() {
                continue;
            }
            let mut a = f32::INFINITY;
            let mut b = f32::NEG_INFINITY;
            for &i in before.iter().chain(after.iter()) {
                a = a.min(zones[i][ok]);
                b = b.max(zones[i][ok] + zones[i][os]);
            }
            let rect = if vertical {
                Rect::from_min_size(
                    Pos2::new(desk.min.x + at * desk.width() - 3.0, desk.min.y + a * desk.height()),
                    Vec2::new(6.0, (b - a) * desk.height()),
                )
            } else {
                Rect::from_min_size(
                    Pos2::new(desk.min.x + a * desk.width(), desk.min.y + at * desk.height() - 3.0),
                    Vec2::new((b - a) * desk.width(), 6.0),
                )
            };
            out.push(Divider {
                vertical,
                at,
                span_start: a,
                span_end: b,
                before,
                after,
                rect,
            });
        }
    }
    out
}
