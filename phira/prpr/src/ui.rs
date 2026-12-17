//! UI utilities.
prpr_l10n::tl_file!("scene" ttl);
mod billboard;
pub use billboard::{BillBoard, Message, MessageHandle, MessageKind};

mod chart_info;
pub use chart_info::*;

mod dialog;
pub use dialog::Dialog;

mod scroll;
use inputbox::{InputBox, InputMode};
pub use scroll::*;

mod offset_analysis;
pub use offset_analysis::*;

mod shading;
pub use shading::*;

mod shadow;
pub use shadow::*;

mod text;
pub use text::{DrawText, TextPainter};

pub use glyph_brush::ab_glyph::FontArc;

use crate::{
    core::{Matrix, Point, Vector},
    ext::{get_viewport, nalgebra_to_glm, semi_black, semi_white, source_of_image, RectExt, SafeTexture, ScaleType},
    judge::Judge,
    scene::{request_input, return_input, show_error, take_input},
};
use core::f32;
use lyon::{
    lyon_tessellation::{
        BuffersBuilder, FillOptions, FillTessellator, FillVertex, FillVertexConstructor, StrokeOptions, StrokeTessellator, StrokeVertex,
        StrokeVertexConstructor, VertexBuffers,
    },
    math as lm,
    path::{LineCap, Path, PathEvent},
};
use macroquad::prelude::*;
use miniquad::PassAction;
use sasa::{AudioManager, PlaySfxParams, Sfx};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    ops::{Deref, DerefMut, Range},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

pub static PREFER_REDUCED_MOTION: AtomicBool = AtomicBool::new(false);
pub static UI_SFX_VOLUME: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

#[derive(Default, Clone, Copy)]
pub struct Gravity(u8);

impl Gravity {
    pub const LEFT: u8 = 0;
    pub const HCENTER: u8 = 1;
    pub const RIGHT: u8 = 2;
    pub const TOP: u8 = 0;
    pub const VCENTER: u8 = 4;
    pub const BOTTOM: u8 = 8;

    pub const BEGIN: u8 = Self::LEFT | Self::TOP;
    pub const CENTER: u8 = Self::HCENTER | Self::VCENTER;
    pub const END: u8 = Self::RIGHT | Self::BOTTOM;

    fn value(mode: u8) -> f32 {
        match mode {
            0 => 0.,
            1 => 0.5,
            2 => 1.,
            _ => unreachable!(),
        }
    }

    pub fn offset(&self, total: (f32, f32), content: (f32, f32)) -> (f32, f32) {
        (Self::value(self.0 & 3) * (total.0 - content.0), Self::value((self.0 >> 2) & 3) * (total.1 - content.1))
    }

    pub fn from_point(&self, point: (f32, f32), content: (f32, f32)) -> (f32, f32) {
        (point.0 - content.0 * Self::value(self.0 & 3), point.1 - content.1 * Self::value((self.0 >> 2) & 3))
    }
}

impl From<u8> for Gravity {
    fn from(val: u8) -> Self {
        Self(val)
    }
}

struct ShadedConstructor<T: Shading>(Matrix, pub T, f32);
impl<T: Shading> FillVertexConstructor<Vertex> for ShadedConstructor<T> {
    fn new_vertex(&mut self, vertex: FillVertex) -> Vertex {
        let pos = vertex.position();
        self.1.new_vertex(&self.0, &Point::new(pos.x, pos.y), self.2)
    }
}
impl<T: Shading> StrokeVertexConstructor<Vertex> for ShadedConstructor<T> {
    fn new_vertex(&mut self, vertex: StrokeVertex) -> Vertex {
        let pos = vertex.position();
        self.1.new_vertex(&self.0, &Point::new(pos.x, pos.y), self.2)
    }
}

pub struct VertexBuilder<T: Shading> {
    matrix: Matrix,
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    shading: T,
    alpha: f32,
}

impl<T: Shading> VertexBuilder<T> {
    fn new(matrix: Matrix, shading: T, alpha: f32) -> Self {
        Self {
            matrix,
            vertices: Vec::new(),
            indices: Vec::new(),
            shading,
            alpha,
        }
    }

    pub fn add(&mut self, x: f32, y: f32) {
        self.vertices.push(self.shading.new_vertex(&self.matrix, &Point::new(x, y), self.alpha));
    }

    pub fn triangle(&mut self, x: u16, y: u16, z: u16) {
        self.indices.push(x);
        self.indices.push(y);
        self.indices.push(z);
    }

    pub fn commit(&self) {
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(self.shading.texture());
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&self.vertices, &self.indices);
    }
}

#[derive(Default)]
pub struct LongTouchState {
    start: Option<(Vec2, f32)>,
}
impl LongTouchState {
    pub fn reset(&mut self) {
        self.start = None;
    }
}

#[derive(Clone, Copy)]
pub struct RectButton {
    pts: Option<[Vec2; 4]>,
    id: Option<u64>,
}

impl Default for RectButton {
    fn default() -> Self {
        Self::new()
    }
}

impl RectButton {
    pub fn new() -> Self {
        Self { pts: None, id: None }
    }

    pub fn touching(&self) -> bool {
        self.id.is_some()
    }

    pub fn cancel(&mut self) {
        self.id = None;
    }

    pub fn contains(&self, pos: Vec2) -> bool {
        if let Some([a, b, c, d]) = self.pts {
            let abp = (b - a).perp_dot(pos - a);
            let bcp = (c - b).perp_dot(pos - b);
            let cdp = (d - c).perp_dot(pos - c);
            let dap = (a - d).perp_dot(pos - d);
            (abp >= 0. && bcp >= 0. && cdp >= 0. && dap >= 0.) || (abp <= 0. && bcp <= 0. && cdp <= 0. && dap <= 0.)
        } else {
            false
        }
    }

    pub fn set(&mut self, ui: &mut Ui, rect: Rect) {
        let mat = nalgebra_to_glm(&ui.transform) * ui.gl_transform;
        let tr = |x: f32, y: f32| {
            let pos = mat * vec4(x, y, 0., 1.);
            pos.xy() / pos.w
        };
        self.pts = Some([
            tr(rect.x, rect.y),
            tr(rect.right(), rect.y),
            tr(rect.right(), rect.bottom()),
            tr(rect.x, rect.bottom()),
        ]);
    }

    pub fn touch(&mut self, touch: &Touch) -> bool {
        let inside = self.contains(touch.position);
        match touch.phase {
            TouchPhase::Started => {
                if inside {
                    self.id = Some(touch.id);
                }
            }
            TouchPhase::Moved | TouchPhase::Stationary => {
                if self.id == Some(touch.id) && !inside {
                    self.id = None;
                }
            }
            TouchPhase::Cancelled => {
                self.id = None;
            }
            TouchPhase::Ended => {
                if self.id.take() == Some(touch.id) && inside {
                    return true;
                }
            }
        }
        false
    }

    pub fn long_touch(&mut self, touch: &Touch, t: f32, state: &mut LongTouchState) -> bool {
        match touch.phase {
            TouchPhase::Started => {
                if self.id == Some(touch.id) {
                    state.start = Some((touch.position, t));
                }
            }
            TouchPhase::Moved | TouchPhase::Stationary => {
                if self.id == Some(touch.id) {
                    if let Some((start_pos, start_time)) = state.start {
                        if (touch.position - start_pos).length() > 0.02 {
                            state.reset();
                        } else if t > start_time + 0.5 {
                            state.reset();
                            return true;
                        }
                    }
                }
            }
            TouchPhase::Cancelled => {
                if self.id == Some(touch.id) {
                    state.reset();
                }
            }
            TouchPhase::Ended => {
                if self.id.take() == Some(touch.id) {
                    state.reset();
                }
            }
        }
        false
    }

    pub fn update_long_touch(&self, t: f32, state: &mut LongTouchState) -> bool {
        if self.id.is_some() {
            if let Some((_, start_time)) = state.start {
                if t > start_time + 0.5 {
                    state.reset();
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Clone)]
pub struct DRectButton {
    pub inner: RectButton,
    last_touching: bool,
    start_time: Option<f32>,
    from_p: f32,
    toggle_val: Option<f32>,
    toggle_from: f32,
    toggle_target: bool,
    toggle_start: Option<f32>,
    pub config: ShadowConfig,
    delta: f32,
    play_sound: bool,
}
impl Default for DRectButton {
    fn default() -> Self {
        Self::new()
    }
}
impl DRectButton {
    pub const TIME: f32 = 0.22;
    const PRESS_IN_TIME: f32 = 0.11;
    const PRESS_OUT_TIME: f32 = 0.24;
    const TOGGLE_TIME: f32 = 0.22;

    pub fn new() -> Self {
        Self {
            inner: RectButton::new(),
            last_touching: false,
            start_time: None,
            from_p: 1.,
            toggle_val: None,
            toggle_from: 0.,
            toggle_target: false,
            toggle_start: None,
            config: ShadowConfig::default(),
            delta: -0.006,
            play_sound: true,
        }
    }

    pub fn build(&mut self, ui: &mut Ui, t: f32, r: Rect, f: impl FnOnce(&mut Ui, Path)) {
        self.inner.set(ui, r);
        let ct = r.center();
        let ct = Vector::new(ct.x, ct.y);
        if PREFER_REDUCED_MOTION.load(Ordering::Relaxed) {
            f(ui, r.rounded(self.config.radius));
            return;
        }
        let press = 1. - self.progress(t);
        ui.with(
            Matrix::new_translation(&-ct)
                .append_scaling(1. - press * 0.036)
                .append_translation(&ct),
            |ui| {
                f(ui, r.rounded(self.config.radius));
            },
        );
    }

    pub fn invalidate(&mut self) {
        self.inner.pts = None;
    }

    pub fn render_shadow(&mut self, ui: &mut Ui, r: Rect, t: f32, f: impl FnOnce(&mut Ui, Path)) {
        let p = self.progress(t);
        let config = ShadowConfig {
            elevation: self.config.elevation * p,
            radius: self.config.radius,
            ..self.config
        };
        ui.scope(|ui| {
            ui.dy((1. - p) * 0.003);
            self.build(ui, t, r, |ui, path| {
                rounded_rect_shadow(ui, r, &config);
                f(ui, path);
            });
        });
    }

    pub fn render_text<'a>(&mut self, ui: &mut Ui, r: Rect, t: f32, text: impl Into<Cow<'a, str>>, size: f32, chosen: bool) {
        let oh = r.h;
        let press = 1. - self.progress(t);
        let rad = self.config.radius.min(r.h * 0.5);
        self.build(ui, t, r, |ui, _| {
            let path = r.rounded(rad);
            let ct = r.center();
            if chosen {
                let top_c = Color::new(0.24 + press * 0.06, 0.54 + press * 0.06, 0.99, 0.96);
                let bot_c = Color::new(0.11 + press * 0.05, 0.39 + press * 0.05, 0.94, 0.96);
                ui.fill_path(&path, (top_c, (r.x, r.y), bot_c, (r.x, r.bottom())));
                ui.stroke_path(&path, 0.0025, Color::new(0.75, 0.88, 1.0, 0.42 + press * 0.25));
            } else {
                ui.glass_card_path(r, &path, press);
            }
            ui.text(text)
                .pos(ct.x, ct.y)
                .anchor(0.5, 0.5)
                .no_baseline()
                .size(size * (1. - (1. - r.h / oh).powf(1.3)))
                .max_width(r.w - 0.02)
                .color(WHITE)
                .draw();
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_text_color<'a>(&mut self, ui: &mut Ui, r: Rect, t: f32, text: impl Into<Cow<'a, str>>, size: f32, chosen: bool, color: Color) {
        let oh = r.h;
        let press = 1. - self.progress(t);
        let rad = self.config.radius.min(r.h * 0.5);
        self.build(ui, t, r, |ui, _| {
            let path = r.rounded(rad);
            let ct = r.center();
            if chosen {
                let top_c = Color::new(0.24 + press * 0.06, 0.54 + press * 0.06, 0.99, 0.96);
                let bot_c = Color::new(0.11 + press * 0.05, 0.39 + press * 0.05, 0.94, 0.96);
                ui.fill_path(&path, (top_c, (r.x, r.y), bot_c, (r.x, r.bottom())));
                ui.stroke_path(&path, 0.0025, Color::new(0.75, 0.88, 1.0, 0.42 + press * 0.25));
            } else {
                ui.glass_card_path(r, &path, press);
            }
            ui.text(text)
                .pos(ct.x, ct.y)
                .anchor(0.5, 0.5)
                .no_baseline()
                .size(size * (1. - (1. - r.h / oh).powf(1.3)))
                .max_width(r.w - 0.02)
                .color(color)
                .draw();
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_text_left<'a>(&mut self, ui: &mut Ui, r: Rect, t: f32, alpha: f32, text: impl Into<Cow<'a, str>>, size: f32, chosen: bool) {
        let oh = r.h;
        let press = 1. - self.progress(t);
        let rad = self.config.radius.min(r.h * 0.5);
        self.build(ui, t, r, |ui, _| {
            let path = r.rounded(rad);
            if chosen {
                let top_c = Color::new(0.24 + press * 0.06, 0.54 + press * 0.06, 0.99, 0.96);
                let bot_c = Color::new(0.11 + press * 0.05, 0.39 + press * 0.05, 0.94, 0.96);
                ui.fill_path(&path, (top_c, (r.x, r.y), bot_c, (r.x, r.bottom())));
                ui.stroke_path(&path, 0.0025, Color::new(0.75, 0.88, 1.0, 0.42 + press * 0.25));
            } else {
                ui.glass_card_path(r, &path, press);
            }
            ui.text(text)
                .pos(r.x + 0.024, r.center().y)
                .anchor(0., 0.5)
                .max_width(r.w - 0.048)
                .no_baseline()
                .size(size * r.h / oh)
                .color(semi_white(alpha))
                .draw();
        });
    }

    #[inline]
    pub fn render_input<'a>(&mut self, ui: &mut Ui, r: Rect, t: f32, text: impl Into<Cow<'a, str>>, hint: impl Into<Cow<'a, str>>, size: f32) {
        let text = text.into();
        if text.trim().is_empty() {
            self.render_text_left(ui, r, t, 0.7, hint, size, false);
        } else {
            self.render_text_left(ui, r, t, 1., text, size, false);
        }
    }

    #[inline]
    pub fn no_sound(mut self) -> Self {
        self.play_sound = false;
        self
    }

    #[inline]
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.config.radius = radius;
        self
    }

    #[inline]
    pub fn with_elevation(mut self, elevation: f32) -> Self {
        self.config.elevation = elevation;
        self
    }

    #[inline]
    pub fn with_base(mut self, base: f32) -> Self {
        self.config.base = base;
        self
    }

    #[inline]
    pub fn with_delta(mut self, delta: f32) -> Self {
        self.delta = delta;
        self
    }

    fn eval_progress(&self, t: f32) -> f32 {
        let target = if self.last_touching { 0. } else { 1. };
        if PREFER_REDUCED_MOTION.load(Ordering::Relaxed) {
            return target;
        }
        let Some(start) = self.start_time else {
            return target;
        };
        let dur = if self.last_touching {
            Self::PRESS_IN_TIME
        } else {
            Self::PRESS_OUT_TIME
        };
        let raw = ((t - start) / dur).clamp(0., 1.);
        let eased = if self.last_touching {
            1. - (1. - raw).powi(3)
        } else {
            1. - (1. - raw).powi(4)
        };
        self.from_p + (target - self.from_p) * eased
    }

    pub fn progress(&mut self, t: f32) -> f32 {
        let dur = if self.last_touching {
            Self::PRESS_IN_TIME
        } else {
            Self::PRESS_OUT_TIME
        };
        if self.start_time.is_some_and(|it| t >= it + dur) || PREFER_REDUCED_MOTION.load(Ordering::Relaxed) {
            self.start_time = None;
            self.from_p = if self.last_touching { 0. } else { 1. };
        }
        self.eval_progress(t)
    }

    /// Renders a smoothly animated HarmonyOS capsule Toggle switch with
    /// spring-eased knob glide, press stretch, and track color crossfade.
    pub fn render_toggle(&mut self, ui: &mut Ui, r: Rect, t: f32, on: bool) {
        let on_f = if on { 1. } else { 0. };
        let val = if PREFER_REDUCED_MOTION.load(Ordering::Relaxed) {
            self.toggle_val = Some(on_f);
            self.toggle_target = on;
            self.toggle_start = None;
            on_f
        } else {
            match self.toggle_val {
                None => {
                    self.toggle_val = Some(on_f);
                    self.toggle_from = on_f;
                    self.toggle_target = on;
                    self.toggle_start = None;
                    on_f
                }
                Some(cur) => {
                    if self.toggle_target != on {
                        self.toggle_from = cur;
                        self.toggle_target = on;
                        self.toggle_start = Some(t);
                    }
                    let next = if let Some(st) = self.toggle_start {
                        let raw = ((t - st) / Self::TOGGLE_TIME).clamp(0., 1.);
                        if raw >= 1. {
                            self.toggle_start = None;
                            on_f
                        } else {
                            let eased = 1. - (1. - raw).powi(3);
                            self.toggle_from + (on_f - self.toggle_from) * eased
                        }
                    } else {
                        on_f
                    };
                    self.toggle_val = Some(next);
                    next
                }
            }
        };

        let track_w = 0.132;
        let track_h = 0.066;
        let track = Rect::new(r.right() - track_w, r.center().y - track_h * 0.5, track_w, track_h);
        let rad = track_h * 0.5;
        self.config.radius = rad;
        let press = 1. - self.progress(t);
        self.build(ui, t, track, |ui, path| {
            // Interpolate track color between translucent dark glass (off) and HarmonyOS Blue (on)
            let top_c = Color::new(
                0.24 * val + (1. - val) * (0.20 + press * 0.06) + press * 0.05 * val,
                0.55 * val + (1. - val) * (0.24 + press * 0.06) + press * 0.05 * val,
                1.00 * val + (1. - val) * (0.32 + press * 0.08),
                0.52 + 0.46 * val + press * 0.06,
            );
            let bot_c = Color::new(
                0.11 * val + (1. - val) * (0.12 + press * 0.04) + press * 0.04 * val,
                0.40 * val + (1. - val) * (0.15 + press * 0.04) + press * 0.04 * val,
                0.95 * val + (1. - val) * (0.21 + press * 0.06),
                0.62 + 0.36 * val + press * 0.05,
            );
            ui.fill_path(&path, (top_c, (track.x, track.y), bot_c, (track.x, track.bottom())));
            let rim = Color::new(
                0.78 + 0.22 * (1. - val),
                0.90 + 0.10 * (1. - val),
                1.0,
                0.26 + 0.24 * val + press * 0.18,
            );
            ui.stroke_path(&path, 0.0022, rim);

            let knob_r = track_h * 0.39;
            let stretch = press * 0.011;
            let min_cx = track.x + track_h * 0.5;
            let max_cx = track.right() - track_h * 0.5;
            let knob_cx = min_cx + (max_cx - min_cx) * val;
            let knob_cy = track.center().y;
            let knob_rect = Rect::new(
                knob_cx - knob_r - stretch * (1. - val * 0.5),
                knob_cy - knob_r,
                knob_r * 2. + stretch * 1.5,
                knob_r * 2.,
            );
            rounded_rect_shadow(
                ui,
                knob_rect,
                &ShadowConfig {
                    radius: knob_r,
                    elevation: 0.005,
                    base: 0.35,
                },
            );
            ui.fill_path(&knob_rect.rounded(knob_r), WHITE);
        });
    }

    pub fn touch(&mut self, touch: &Touch, t: f32) -> bool {
        let res = self.inner.touch(touch);
        let touching = self.inner.touching();
        if self.last_touching != touching {
            self.from_p = self.eval_progress(t);
            self.last_touching = touching;
            self.start_time = Some(t);
        }
        if res && self.play_sound {
            button_hit();
        }
        res
    }

    pub fn long_touch(&mut self, touch: &Touch, t: f32, state: &mut LongTouchState) -> bool {
        if self.inner.long_touch(touch, t, state) {
            self.from_p = self.eval_progress(t);
            self.last_touching = false;
            self.start_time = Some(t);
            if self.play_sound {
                button_hit();
            }
            true
        } else {
            false
        }
    }

    pub fn update_long_touch(&mut self, t: f32, state: &mut LongTouchState) -> bool {
        if self.inner.update_long_touch(t, state) {
            self.from_p = self.eval_progress(t);
            self.last_touching = false;
            self.start_time = Some(t);
            if self.play_sound {
                button_hit();
            }
            true
        } else {
            false
        }
    }
}

pub struct Slider {
    range: Range<f32>,
    step: f32,

    btn_dec: DRectButton,
    btn_inc: DRectButton,

    touch: Option<(u64, f32, bool)>,
    rect: Rect,
    pos: f32,
}

impl Slider {
    const RADIUS: f32 = 0.028;
    const THRESHOLD: f32 = 0.05;

    pub fn new(range: Range<f32>, step: f32) -> Self {
        Self {
            range,
            step,

            btn_dec: DRectButton::new().with_delta(-0.002),
            btn_inc: DRectButton::new().with_delta(-0.002),

            touch: None,
            rect: Rect::default(),
            pos: f32::INFINITY,
        }
    }

    pub fn touch(&mut self, touch: &Touch, t: f32, dst: &mut f32) -> Option<bool> {
        if self.btn_dec.touch(touch, t) {
            *dst = (*dst - self.step).max(self.range.start);
            return Some(true);
        }
        if self.btn_inc.touch(touch, t) {
            *dst = (*dst + self.step).min(self.range.end);
            return Some(true);
        }
        if let Some((id, start_pos, unlocked)) = &mut self.touch {
            if touch.id == *id {
                match touch.phase {
                    TouchPhase::Started | TouchPhase::Moved | TouchPhase::Stationary => {
                        if (touch.position.x - *start_pos).abs() >= Self::THRESHOLD {
                            *unlocked = true;
                        }
                        if *unlocked {
                            let p = (touch.position.x - self.rect.x) / self.rect.w;
                            let p = p.clamp(0., 1.);
                            let p = self.range.start + (self.range.end - self.range.start) * p;
                            *dst = (p / self.step).round() * self.step;
                            return Some(true);
                        }
                    }
                    TouchPhase::Cancelled | TouchPhase::Ended => {
                        self.touch = None;
                    }
                }
                return Some(false);
            }
        } else if touch.phase == TouchPhase::Started {
            let pos = (self.pos, self.rect.center().y);
            if (touch.position.x - pos.0).hypot(touch.position.y - pos.1) <= Self::RADIUS {
                self.touch = Some((touch.id, touch.position.x, false));
                return Some(false);
            }
        }
        None
    }

    pub fn render(&mut self, ui: &mut Ui, mut r: Rect, t: f32, p: f32, text: String) {
        r.x -= 0.1;
        r.x -= r.w * 0.2;
        r.w *= 1.2;
        let pad = 0.04;
        let size = 0.026;
        let cy = r.center().y;
        self.btn_dec.config.radius = size;
        self.btn_inc.config.radius = size;
        self.btn_dec
            .render_text(ui, Rect::new(r.x - pad - size, cy, 0., 0.).feather(size), t, "-", 0.65, false);
        self.btn_inc
            .render_text(ui, Rect::new(r.right() + pad + size, cy, 0., 0.).feather(size), t, "+", 0.65, false);
        self.rect = ui.rect_to_global(r);
        ui.text(text)
            .pos(r.x - (pad + size) * 2., cy)
            .anchor(1., 0.5)
            .no_baseline()
            .size(0.56)
            .color(semi_white(0.92))
            .draw();
        let p = ((p - self.range.start) / (self.range.end - self.range.start)).clamp(0., 1.);
        let pos = (r.x + r.w * p, cy);
        self.pos = ui.to_global(pos).0;
        use lyon::math::point;
        ui.stroke_options = ui.stroke_options.with_line_cap(LineCap::Round);
        ui.stroke_path(
            &{
                let mut p = Path::builder();
                p.begin(point(r.x, cy));
                p.line_to(point(r.right(), cy));
                p.end(false);
                p.build()
            },
            0.014,
            semi_white(0.18),
        );
        if p > 0.001 {
            ui.stroke_path(
                &{
                    let mut p = Path::builder();
                    p.begin(point(r.x, cy));
                    p.line_to(point(pos.0, cy));
                    p.end(false);
                    p.build()
                },
                0.014,
                ui.accent(),
            );
        }
        ui.stroke_options = ui.stroke_options.with_line_cap(LineCap::Square);
        rounded_rect_shadow(
            ui,
            Rect::new(pos.0, pos.1, 0., 0.).feather(Self::RADIUS),
            &ShadowConfig {
                radius: Self::RADIUS,
                elevation: 0.008,
                base: 0.5,
            },
        );
        ui.fill_circle(pos.0, pos.1, Self::RADIUS, WHITE);
        ui.stroke_circle(pos.0, pos.1, Self::RADIUS, 0.003, Color::new(0.45, 0.72, 1.0, 0.45));
    }
}

thread_local! {
    static STATE: RefCell<HashMap<String, Option<u64>>> = RefCell::new(HashMap::new());
}

pub struct InputParams<'a> {
    pub changed: Option<&'a mut bool>,
    pub mode: InputMode,
    pub length: f32,
}

impl From<()> for InputParams<'_> {
    fn from(_: ()) -> Self {
        Self {
            changed: None,
            mode: InputMode::Text,
            length: 0.3,
        }
    }
}

impl From<InputMode> for InputParams<'_> {
    fn from(mode: InputMode) -> Self {
        Self { mode, ..().into() }
    }
}

impl From<f32> for InputParams<'_> {
    fn from(length: f32) -> Self {
        Self { length, ..().into() }
    }
}

impl<'a> From<(f32, &'a mut bool)> for InputParams<'a> {
    fn from((length, changed): (f32, &'a mut bool)) -> Self {
        Self {
            changed: Some(changed),
            mode: InputMode::Text,
            length,
        }
    }
}

pub struct Ui<'a> {
    pub top: f32,
    pub viewport: (i32, i32, i32, i32),

    pub text_painter: &'a mut TextPainter,

    pub transform: Matrix,
    pub gl_transform: Mat4,
    scissor: Option<(i32, i32, i32, i32)>,
    touches: Option<Vec<Touch>>,

    vertex_buffers: VertexBuffers<Vertex, u16>,
    fill_tess: FillTessellator,
    fill_options: FillOptions,
    stroke_tess: StrokeTessellator,
    pub stroke_options: StrokeOptions,

    pub alpha: f32,
}

impl<'a> Ui<'a> {
    pub fn new(text_painter: &'a mut TextPainter, viewport: Option<(i32, i32, i32, i32)>) -> Self {
        unsafe { get_internal_gl() }.quad_context.begin_default_pass(PassAction::Clear {
            depth: None,
            stencil: Some(0),
            color: None,
        });
        let viewport = viewport.unwrap_or_else(|| (0, 0, screen_width() as i32, screen_height() as i32));
        Self {
            top: viewport.3 as f32 / viewport.2 as f32,
            viewport,

            text_painter,

            transform: Matrix::identity(),
            gl_transform: Mat4::IDENTITY,
            scissor: None,
            touches: None,

            vertex_buffers: VertexBuffers::new(),
            fill_tess: FillTessellator::new(),
            fill_options: FillOptions::default(),
            stroke_tess: StrokeTessellator::new(),
            stroke_options: StrokeOptions::default(),

            alpha: 1.,
        }
    }

    pub fn camera(&self) -> Camera2D {
        Camera2D {
            zoom: vec2(1., -self.viewport.2 as f32 / self.viewport.3 as f32),
            viewport: Some(self.viewport),
            ..Default::default()
        }
    }

    pub fn ensure_touches(&mut self) -> &mut Vec<Touch> {
        if self.touches.is_none() {
            self.touches = Some(Judge::get_touches());
        }
        self.touches.as_mut().unwrap()
    }

    pub(crate) fn set_touches(&mut self, touches: Option<Vec<Touch>>) {
        self.touches = touches;
    }

    pub fn builder<T: IntoShading>(&self, shading: T) -> VertexBuilder<T::Target> {
        VertexBuilder::new(self.transform, shading.into_shading(), self.alpha)
    }

    pub fn fill_rect(&mut self, rect: Rect, shading: impl IntoShading) {
        let mut b = self.builder(shading);
        b.add(rect.x, rect.y);
        b.add(rect.x + rect.w, rect.y);
        b.add(rect.x, rect.y + rect.h);
        b.add(rect.x + rect.w, rect.y + rect.h);
        b.triangle(0, 1, 2);
        b.triangle(1, 2, 3);
        b.commit();
    }

    fn set_tolerance(&mut self) {
        let tol = 0.15 / (self.transform.transform_vector(&Vector::new(1., 0.)).norm() * screen_width() / 2.);
        self.fill_options.tolerance = tol;
        self.stroke_options.tolerance = tol;
    }

    fn draw_lyon<T: Shading>(&mut self, shading: T, f: impl FnOnce(&mut Self, ShadedConstructor<T>)) {
        self.set_tolerance();
        let shaded = ShadedConstructor(self.transform, shading.into_shading(), self.alpha);
        let tex = shaded.1.texture();
        f(self, shaded);
        self.emit_lyon(tex);
    }

    pub fn fill_path(&mut self, path: impl IntoIterator<Item = PathEvent>, shading: impl IntoShading) {
        self.draw_lyon(shading.into_shading(), |this, shaded| {
            this.fill_tess
                .tessellate(path, &this.fill_options, &mut BuffersBuilder::new(&mut this.vertex_buffers, shaded))
                .unwrap();
        });
    }

    pub fn fill_circle(&mut self, x: f32, y: f32, radius: f32, shading: impl IntoShading) {
        self.draw_lyon(shading.into_shading(), |this, shaded| {
            this.fill_tess
                .tessellate_circle(lm::point(x, y), radius, &this.fill_options, &mut BuffersBuilder::new(&mut this.vertex_buffers, shaded))
                .unwrap();
        });
    }

    pub fn stroke_circle(&mut self, x: f32, y: f32, radius: f32, width: f32, shading: impl IntoShading) {
        self.draw_lyon(shading.into_shading(), |this, shaded| {
            this.stroke_options.line_width = width;
            this.stroke_tess
                .tessellate_circle(lm::point(x, y), radius, &this.stroke_options, &mut BuffersBuilder::new(&mut this.vertex_buffers, shaded))
                .unwrap();
        });
    }

    pub fn stroke_path(&mut self, path: &Path, width: f32, shading: impl IntoShading) {
        self.draw_lyon(shading.into_shading(), |this, shaded| {
            this.stroke_options.line_width = width;
            this.stroke_tess
                .tessellate_path(path, &this.stroke_options, &mut BuffersBuilder::new(&mut this.vertex_buffers, shaded))
                .unwrap();
        });
    }

    fn emit_lyon(&mut self, texture: Option<Texture2D>) {
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(texture);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&std::mem::take(&mut self.vertex_buffers.vertices), &std::mem::take(&mut self.vertex_buffers.indices));
    }

    pub fn screen_rect(&self) -> Rect {
        Rect::new(-1., -self.top, 2., self.top * 2.)
    }

    pub fn dialog_rect() -> Rect {
        let hw = 0.45;
        let hh = 0.34;
        Rect::new(-hw, -hh, hw * 2., hh * 2.)
    }

    pub fn rect_to_global(&self, rect: Rect) -> Rect {
        let pt = self.to_global((rect.x, rect.y));
        let vec = self.vec_to_global((rect.w, rect.h));
        Rect::new(pt.0, pt.1, vec.0, vec.1)
    }

    pub fn vec_to_global(&self, vec: (f32, f32)) -> (f32, f32) {
        let r = self.transform.transform_vector(&Vector::new(vec.0, vec.1));
        (r.x, r.y)
    }

    pub fn to_global(&self, pt: (f32, f32)) -> (f32, f32) {
        let r = self.transform.transform_point(&Point::new(pt.0, pt.1));
        (r.x, r.y)
    }

    pub fn to_local(&self, pt: (f32, f32)) -> (f32, f32) {
        let r = self.transform.try_inverse().unwrap().transform_point(&Point::new(pt.0, pt.1));
        (r.x, r.y)
    }

    pub fn dx(&mut self, x: f32) {
        self.transform.append_translation_mut(&Vector::new(x, 0.));
    }

    pub fn dy(&mut self, y: f32) {
        self.transform.append_translation_mut(&Vector::new(0., y));
    }

    #[inline]
    pub fn alpha<R>(&mut self, alpha: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.alpha;
        self.alpha = old * alpha;
        let res = f(self);
        self.alpha = old;
        res
    }

    #[inline]
    pub fn with<R>(&mut self, transform: Matrix, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.transform;
        self.transform = old * transform;
        let res = f(self);
        self.transform = old;
        res
    }

    #[inline]
    pub fn scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.transform;
        let res = f(self);
        self.transform = old;
        res
    }

    #[inline]
    pub fn abs_scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.transform;
        self.transform = Matrix::identity();
        let res = f(self);
        self.transform = old;
        res
    }

    #[inline]
    pub fn with_gl<R>(&mut self, transform: Mat4, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.gl_transform;
        // self.gl_transform = old * transform;
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.push_model_matrix(transform);
        let res = f(self);
        self.gl_transform = old;
        unsafe { get_internal_gl() }.flush();
        gl.pop_model_matrix();
        res
    }

    #[inline]
    pub fn apply<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(nalgebra_to_glm(&self.transform));
        let res = f(self);
        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        res
    }

    pub fn scissor<R>(&mut self, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
        let igl = unsafe { get_internal_gl() };
        let gl = igl.quad_gl;
        let rect = self.rect_to_global(rect);
        let vp = get_viewport();
        let pt = (
            vp.0 as f32 + (rect.x + 1.) / 2. * vp.2 as f32,
            (screen_height() - (vp.1 + vp.3) as f32) + (rect.y * vp.2 as f32 / vp.3 as f32 + 1.) / 2. * vp.3 as f32,
        );

        let old = self.scissor;
        self.scissor = {
            let mut l = pt.0 as i32;
            let mut t = pt.1 as i32;
            let mut r = (pt.0 + rect.w * vp.2 as f32 / 2.) as i32;
            let mut b = (pt.1 + rect.h * vp.2 as f32 / 2.) as i32;
            if let Some((l0, t0, w0, h0)) = old {
                l = l.max(l0);
                t = t.max(t0);
                r = r.min(l0 + w0);
                b = b.min(t0 + h0);
            }
            Some((l, t, r - l, b - t))
        };

        gl.scissor(self.scissor);
        let res = f(self);
        self.scissor = old;
        gl.scissor(old);
        res
    }

    pub fn text<'s, 'ui>(&'ui mut self, text: impl Into<Cow<'s, str>>) -> DrawText<'a, 's, 'ui> {
        DrawText::new(self, text.into())
    }

    fn clicked(&mut self, rect: Rect, entry: &mut Option<u64>) -> bool {
        let rect = self.rect_to_global(rect);
        let mut exists = false;
        let mut any = false;
        let old_entry = *entry;
        let mut res = false;
        self.ensure_touches().retain(|touch| {
            exists = exists || old_entry == Some(touch.id);
            if !rect.contains(touch.position) {
                return true;
            }
            any = true;
            match touch.phase {
                TouchPhase::Started => {
                    *entry = Some(touch.id);
                    false
                }
                TouchPhase::Moved | TouchPhase::Stationary => {
                    if *entry != Some(touch.id) {
                        *entry = None;
                        true
                    } else {
                        false
                    }
                }
                TouchPhase::Cancelled => {
                    *entry = None;
                    true
                }
                TouchPhase::Ended => {
                    if entry.take() == Some(touch.id) {
                        res = true;
                        false
                    } else {
                        true
                    }
                }
            }
        });
        if res {
            return true;
        }
        if !any && exists {
            *entry = None;
        }
        false
    }

    pub fn accent(&self) -> Color {
        Color::from_hex_rgb(0x317af7)
    }

    pub fn background(&self) -> Color {
        Color::new(0.10, 0.12, 0.17, 0.90)
    }

    /// Renders a HarmonyOS 7 inspired frosted optical glass surface with subtle
    /// top specular sheen and luminous edge highlight.
    pub fn glass_card_path(&mut self, r: Rect, path: &Path, glow: f32) {
        let g = glow.clamp(0., 1.);
        let top_c = Color::new(0.16 + g * 0.08, 0.20 + g * 0.09, 0.28 + g * 0.11, 0.58 + g * 0.10);
        let bot_c = Color::new(0.08 + g * 0.04, 0.10 + g * 0.05, 0.15 + g * 0.06, 0.74 + g * 0.08);
        self.fill_path(path, (top_c, (r.x, r.y), bot_c, (r.x, r.bottom())));
        let sheen_top = Color::new(0.75, 0.88, 1.0, 0.08 + g * 0.08);
        let sheen_mid = Color::new(0.75, 0.88, 1.0, 0.0);
        self.fill_path(path, (sheen_top, (r.x, r.y), sheen_mid, (r.x, r.y + r.h * 0.45)));
        let rim_top = Color::new(0.82, 0.91, 1.0, 0.24 + g * 0.26);
        let rim_bot = Color::new(0.65, 0.78, 0.95, 0.08 + g * 0.14);
        self.stroke_path(path, 0.0024, (rim_top, (r.x, r.y), rim_bot, (r.x, r.bottom())));
    }

    pub fn glass_panel(&mut self, r: Rect, radius: f32, glow: f32) {
        let path = r.rounded(radius);
        self.glass_card_path(r, &path, glow);
    }

    pub fn glass_tint_path(&mut self, r: Rect, path: &Path, tint: Color, glow: f32) {
        self.glass_card_path(r, path, glow);
        let top_tint = Color::new(tint.r, tint.g, tint.b, 0.18 + glow * 0.10);
        let bot_tint = Color::new(tint.r, tint.g, tint.b, 0.02);
        self.fill_path(path, (top_tint, (r.x, r.y), bot_tint, (r.x, r.bottom())));
    }

    /// Renders a HarmonyOS 7 frosted optical glass modal container with soft
    /// elevation shadow, deep translucent gradient, top specular sheen, and
    /// luminous edge highlight.
    pub fn glass_modal(&mut self, r: Rect, radius: f32) {
        let path = r.rounded(radius);
        rounded_rect_shadow(
            self,
            r,
            &ShadowConfig {
                radius,
                elevation: 0.018,
                base: 0.55,
            },
        );
        self.fill_path(
            &path,
            (
                Color::new(0.13, 0.16, 0.23, 0.94),
                (r.x, r.y),
                Color::new(0.08, 0.10, 0.15, 0.96),
                (r.x, r.bottom()),
            ),
        );
        self.fill_path(
            &path,
            (
                Color::new(0.76, 0.89, 1.0, 0.09),
                (r.x, r.y),
                Color::new(0.76, 0.89, 1.0, 0.0),
                (r.x, r.y + r.h * 0.34),
            ),
        );
        self.stroke_path(
            &path,
            0.0028,
            (
                Color::new(0.82, 0.91, 1.0, 0.34),
                (r.x, r.y),
                Color::new(0.60, 0.72, 0.90, 0.10),
                (r.x, r.bottom()),
            ),
        );
    }

    /// Renders a HarmonyOS Brand Blue glowing primary capsule surface.
    pub fn accent_capsule_path(&mut self, r: Rect, path: &Path, glow: f32) {
        let g = glow.clamp(0., 1.);
        let top_c = Color::new(0.24 + g * 0.07, 0.55 + g * 0.07, 1.0, 0.96);
        let bot_c = Color::new(0.11 + g * 0.05, 0.39 + g * 0.05, 0.94, 0.96);
        self.fill_path(path, (top_c, (r.x, r.y), bot_c, (r.x, r.bottom())));
        self.stroke_path(path, 0.0025, Color::new(0.80, 0.92, 1.0, 0.45 + g * 0.25));
    }

    pub fn button(&mut self, id: &str, rect: Rect, text: impl Into<String>) -> bool {
        let text = text.into();
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            let entry = state.entry(id.to_owned()).or_default();
            let glow = if entry.is_some() { 0.85 } else { 0.0 };
            self.glass_panel(rect, (rect.h * 0.5).min(0.024), glow);
            let ct = rect.center();
            self.text(text)
                .pos(ct.x, ct.y)
                .anchor(0.5, 0.5)
                .max_width(rect.w - 0.02)
                .size(0.42)
                .color(WHITE)
                .no_baseline()
                .draw();
            self.clicked(rect, entry)
        })
    }

    pub fn checkbox(&mut self, text: impl Into<String>, value: &mut bool) -> Rect {
        let text = text.into();
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            let entry = state.entry(format!("chkbox#{text}")).or_default();
            let w = 0.08;
            let s = 0.025;
            let text = self.text(text).pos(w, 0.).size(0.47).no_baseline().draw();
            let r = Rect::new(w / 2. - s, text.center().y - s, s * 2., s * 2.);
            let path = r.rounded(0.014);
            let glow = if entry.is_some() { 0.8 } else { 0.0 };
            if *value {
                self.accent_capsule_path(r, &path, glow);
                let inner = r.feather(-0.014);
                self.fill_path(&inner.rounded(inner.h * 0.5), WHITE);
            } else {
                self.glass_card_path(r, &path, glow);
            }
            let r = Rect::new(r.x, r.y, text.right() - r.x, (text.bottom() - r.y).max(w));
            if self.clicked(r, entry) {
                *value ^= true;
            }
            r
        })
    }

    pub fn input<'b>(&mut self, label: impl Into<String>, value: &mut String, params: impl Into<InputParams<'b>>) -> Rect {
        let label = label.into();
        let params = params.into();
        let id = format!("input#{label}");
        let r = self.text(label).anchor(1., 0.).size(0.47).draw();
        let lf = r.x;
        let r = Rect::new(0.02, r.y - 0.01, params.length, r.h + 0.02);
        if if params.mode == InputMode::Password {
            self.button(&id, r, "*".repeat(value.chars().count()))
        } else {
            self.button(&id, r, value.lines().next().unwrap_or_default())
        } {
            request_input(&id, InputBox::new().default_text(value.as_str()).mode(params.mode));
        }
        if let Some((its_id, text)) = take_input() {
            if its_id == id {
                if let Some(changed) = params.changed {
                    *changed = true;
                }
                *value = text;
            } else {
                return_input(its_id, text);
            }
        }
        Rect::new(lf, r.y, r.right() - lf, r.h)
    }

    pub fn slider(&mut self, text: impl Into<String>, range: Range<f32>, step: f32, value: &mut f32, length: Option<f32>) -> Rect {
        let text = text.into();
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            let entry = state.entry(text.clone()).or_default();

            let len = length.unwrap_or(0.3);
            let s = 0.005;
            let tr = self.text(format!("{text}: {value:.3}")).size(0.4).draw();
            let cy = tr.h + 0.032;
            let r = Rect::new(0., cy - s, len, s * 2.);
            self.fill_path(&r.rounded(s), semi_white(0.20));
            let p = (*value - range.start) / (range.end - range.start);
            let p = p.clamp(0., 1.);
            if p > 0.001 {
                let fill_r = Rect::new(0., cy - s, (len * p).max(s * 2.), s * 2.);
                self.fill_path(&fill_r.rounded(s), self.accent());
            }
            self.fill_circle(len * p, cy, 0.017, WHITE);
            self.stroke_circle(len * p, cy, 0.017, 0.0025, Color::new(0.45, 0.72, 1.0, 0.55));
            let r = r.feather(0.016 - s);
            let r = self.rect_to_global(r);
            self.ensure_touches();
            if let Some(id) = entry {
                if let Some(touch) = self.touches.as_ref().unwrap().iter().rfind(|it| it.id == *id) {
                    let Vec2 { x, y } = touch.position;
                    let (x, _) = self.to_local((x, y));
                    let p = (x / len).clamp(0., 1.);
                    *value = range.start + (range.end - range.start) * p;
                    *value = (*value / step).round() * step;
                    if matches!(touch.phase, TouchPhase::Cancelled | TouchPhase::Ended) {
                        *entry = None;
                    }
                }
            } else if let Some(touch) = self.touches.as_ref().unwrap().iter().find(|it| r.contains(it.position)) {
                if touch.phase == TouchPhase::Started {
                    *entry = Some(touch.id);
                }
            }

            let s = 0.025;
            let mut x = len + 0.024;
            let r = Rect::new(x, cy - s, s * 2., s * 2.);
            self.glass_panel(r, s, 0.0);
            self.text("-")
                .pos(r.center().x, r.center().y)
                .anchor(0.5, 0.5)
                .size(0.4)
                .color(WHITE)
                .no_baseline()
                .draw();
            if self.clicked(r, state.entry(format!("{text}:-")).or_default()) {
                *value = (*value - step).max(range.start);
            }
            x += s * 2. + 0.012;
            let r = Rect::new(x, cy - s, s * 2., s * 2.);
            self.glass_panel(r, s, 0.0);
            self.text("+")
                .pos(r.center().x, r.center().y)
                .anchor(0.5, 0.5)
                .size(0.4)
                .color(WHITE)
                .no_baseline()
                .draw();
            if self.clicked(r, state.entry(format!("{text}:+")).or_default()) {
                *value = (*value + step).min(range.end);
            }

            Rect::new(0., 0., x + s * 2., cy + s)
        })
    }

    pub fn hgrids(&mut self, width: f32, height: f32, row_num: u32, count: u32, mut content: impl FnMut(&mut Self, u32)) -> (f32, f32) {
        let mut sh = 0.;
        let w = width / row_num as f32;
        for i in (0..count).step_by(row_num as usize) {
            let mut sw = 0.;
            for j in 0..(count - i).min(row_num) {
                content(self, i + j);
                self.dx(w);
                sw += w;
            }
            self.dx(-sw);
            self.dy(height);
            sh += height;
        }
        self.dy(-sh);
        (width, sh)
    }

    pub fn avatar(&mut self, cx: f32, cy: f32, r: f32, t: f32, avatar: Result<Option<SafeTexture>, SafeTexture>) -> Rect {
        rounded_rect_shadow(
            self,
            Rect::new(cx - r, cy - r, r * 2., r * 2.),
            &ShadowConfig {
                radius: r,
                ..Default::default()
            },
        );
        let rect = Rect::new(cx - r, cy - r, r * 2., r * 2.);
        match avatar {
            Ok(Some(avatar)) => {
                self.fill_circle(cx, cy, r, (*avatar, rect));
            }
            Ok(None) => {
                self.loading(
                    cx,
                    cy,
                    t,
                    WHITE,
                    LoadingParams {
                        radius: r * 0.6,
                        width: 0.008,
                        ..Default::default()
                    },
                );
            }
            Err(icon) => {
                self.fill_circle(cx, cy, r, semi_black(0.2));
                self.fill_circle(cx, cy, r, (*icon, rect.feather(-0.025), ScaleType::CropCenter, WHITE));
            }
        }
        self.stroke_circle(cx, cy, r, 0.004, WHITE);
        rect
    }

    pub fn loading_path(start: f32, len: f32, r: f32) -> Path {
        use lyon::math::{point, vector, Angle};
        let mut path = Path::svg_builder();
        let pt = |a: f32| {
            let (sin, cos) = a.sin_cos();
            point(sin * r, cos * r)
        };
        path.move_to(pt(-start));
        path.arc(point(0., 0.), vector(r, r), Angle::radians(len), Angle::radians(0.));
        path.build()
    }

    const LOADING_SCALE: f32 = 0.74;
    const LOADING_CHANGE_SPEED: f32 = 3.5;
    const LOADING_ROTATE_SPEED: f32 = 4.1;

    pub fn loading<'b>(&mut self, cx: f32, cy: f32, t: f32, shading: impl IntoShading, params: impl Into<LoadingParams<'b>>) {
        use std::f32::consts::PI;

        let params = params.into();
        let (st, mut len) = if let Some(p) = params.progress {
            (t * Self::LOADING_ROTATE_SPEED, p * PI * 2.)
        } else {
            let ct = t * Self::LOADING_CHANGE_SPEED;
            let round = (ct / (PI * 2.)).floor();
            let st = round * Self::LOADING_SCALE + {
                let t = ct - round * PI * 2.;
                if t < PI {
                    0.
                } else {
                    ((t - PI * 3. / 2.).sin() + 1.) * Self::LOADING_SCALE / 2.
                }
            };
            let st = st * PI * 2. + t * Self::LOADING_ROTATE_SPEED;
            let len = (-ct.cos() * Self::LOADING_SCALE / 2. + 0.5) * PI * 2.;
            (st, len)
        };
        if let Some(last) = params.last {
            len = (*last * 5. + len) / 6.;
            *last = len;
        }
        self.scope(|ui| {
            ui.dx(cx);
            ui.dy(cy);
            ui.stroke_path(&Self::loading_path(st, len, params.radius), params.width, shading);
        });
    }

    #[inline]
    pub fn back_rect(&self) -> Rect {
        Rect::new(-0.955, -self.top + 0.036, 0.088, 0.088)
    }

    #[inline]
    pub fn tab_rects<'b>(&mut self, t: f32, it: impl IntoIterator<Item = (&'b mut DRectButton, Cow<'b, str>, bool)>) {
        let mut r = Rect::new(-0.92, -self.top + 0.175, 0.21, 0.105);
        for (btn, text, chosen) in it {
            btn.config.radius = r.h * 0.5;
            btn.render_text(self, r, t, text, 0.48, chosen);
            r.y += 0.12;
        }
    }

    #[inline]
    pub fn content_rect(&self) -> Rect {
        Rect::new(-0.68, -self.top + 0.16, 1.635, self.top * 2. - 0.20)
    }

    pub fn full_loading<'b>(&mut self, text: impl Into<Cow<'b, str>>, t: f32) {
        let text = text.into();
        self.fill_rect(self.screen_rect(), Color::new(0.02, 0.03, 0.06, 0.58));
        let tw = self.text(text.as_ref()).size(0.54).measure().w;
        let hw = (tw * 0.5 + 0.09).max(0.22);
        let hh = 0.145;
        let hud = Rect::new(-hw, -hh, hw * 2., hh * 2.);
        self.glass_modal(hud, 0.040);
        self.loading(0., -0.032, t, Color::new(0.45, 0.74, 1.0, 1.0), LoadingParams { radius: 0.044, width: 0.010, ..Default::default() });
        self.text(text).pos(0., 0.046).anchor(0.5, 0.).size(0.54).color(WHITE).draw();
    }

    pub fn full_loading_simple(&mut self, t: f32) {
        self.fill_rect(self.screen_rect(), Color::new(0.02, 0.03, 0.06, 0.54));
        let hud = Rect::new(-0.125, -0.125, 0.25, 0.25);
        self.glass_modal(hud, 0.044);
        self.loading(0., 0., t, Color::new(0.45, 0.74, 1.0, 1.0), LoadingParams { radius: 0.048, width: 0.011, ..Default::default() });
    }

    pub fn main_sub_colors(use_black: bool, alpha: f32) -> (Color, Color) {
        if use_black {
            (semi_black(alpha), semi_black(alpha * 0.64))
        } else {
            (semi_white(alpha), semi_white(alpha * 0.64))
        }
    }
}

pub struct LoadingParams<'a> {
    pub radius: f32,
    pub width: f32,
    pub progress: Option<f32>,
    pub last: Option<&'a mut f32>,
}
impl Default for LoadingParams<'_> {
    fn default() -> Self {
        Self {
            radius: 0.05,
            width: 0.012,
            progress: None,
            last: None,
        }
    }
}
impl From<()> for LoadingParams<'_> {
    fn from(_: ()) -> Self {
        Self::default()
    }
}
impl From<f32> for LoadingParams<'_> {
    fn from(progress: f32) -> Self {
        Self {
            progress: Some(progress),
            ..Self::default()
        }
    }
}
impl<'a> From<(Option<f32>, &'a mut f32)> for LoadingParams<'a> {
    fn from((progress, last): (Option<f32>, &'a mut f32)) -> Self {
        Self {
            progress,
            last: Some(last),
            ..Self::default()
        }
    }
}
pub struct SafeAudio(pub Option<AudioManager>);

impl Deref for SafeAudio {
    type Target = AudioManager;
    fn deref(&self) -> &AudioManager {
        self.0.as_ref().expect("SafeAudio is already dropped")
    }
}

impl DerefMut for SafeAudio {
    fn deref_mut(&mut self) -> &mut AudioManager {
        self.0.as_mut().expect("SafeAudio is already dropped")
    }
}

impl Drop for SafeAudio {
    fn drop(&mut self) {
        if let Some(inner) = self.0.take() {
            let prev_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {}));
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                drop(inner);
            }));
            std::panic::set_hook(prev_hook);
            if result.is_err() {
                // cleanup_audio() was not called before process exit;
                // the audio backend thread may have already terminated.
                // Nothing we can do — just let the OS reclaim resources.
            }
        }
    }
}

/// Drop the UI audio manager explicitly, before thread-local destructors run.
/// Must be called before the process exits to avoid panicking in cpal's WASAPI
/// stream drop, which tries to join an already-terminated audio thread.
pub fn cleanup_audio() {
    UI_AUDIO.with(|it| {
        it.borrow_mut().0.take();
    });
}

// This function is used to create UI audio manager.
#[allow(clippy::blocks_in_conditions)]
fn build_audio() -> SafeAudio {
    match {
        #[cfg(target_os = "android")]
        {
            use sasa::backend::oboe::*;
            AudioManager::new(OboeBackend::new(OboeSettings {
                performance_mode: PerformanceMode::PowerSaving,
                usage: Usage::Game,
                ..Default::default()
            }))
        }
        #[cfg(target_env = "ohos")]
        {
            use sasa::backend::ohos::*;
            AudioManager::new(OhosBackend::new(OhosSettings {
                buffer_size: Some(512),
                sample_rate: Some(48000),
                channels: 2,
            }))
        }
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        {
            use sasa::backend::cpal::*;
            AudioManager::new(CpalBackend::new(CpalSettings::default()))
        }
    } {
        Ok(manager) => SafeAudio(Some(manager)),
        Err(e) => {
            show_error(e.context(ttl!("audio-backend-init-failed")));
            SafeAudio(Some(AudioManager::new(DummyBackend).expect("Failed to create dummy audio backend, this should not happen")))
        }
    }
}

struct DummyBackend;

impl sasa::backend::Backend for DummyBackend {
    fn setup(&mut self, setup: sasa::backend::BackendSetup) -> anyhow::Result<()> {
        let _ = setup;
        Ok(())
    }
    fn start(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
    fn consume_broken(&self) -> bool {
        false
    }
}

thread_local! {
    pub static UI_AUDIO: RefCell<SafeAudio> = RefCell::new(build_audio());
    pub static UI_BTN_HITSOUND_LARGE: RefCell<Option<Sfx>> = const { RefCell::new(None) };
    pub static UI_BTN_HITSOUND: RefCell<Option<Sfx>> = const { RefCell::new(None) };
    pub static UI_SWITCH_SOUND: RefCell<Option<Sfx>> = const { RefCell::new(None) };
}

pub fn button_hit() {
    UI_BTN_HITSOUND.with(|it| {
        if let Some(sfx) = it.borrow_mut().as_mut() {
            let _ = sfx.play(PlaySfxParams {
                amplifier: f32::from_bits(UI_SFX_VOLUME.load(Ordering::Relaxed)),
            });
        }
    });
}

pub fn button_hit_large() {
    UI_BTN_HITSOUND_LARGE.with(|it| {
        if let Some(sfx) = it.borrow_mut().as_mut() {
            let _ = sfx.play(PlaySfxParams {
                amplifier: f32::from_bits(UI_SFX_VOLUME.load(Ordering::Relaxed)),
            });
        }
    });
}

pub fn list_switch() {
    UI_SWITCH_SOUND.with(|it| {
        if let Some(sfx) = it.borrow_mut().as_mut() {
            let _ = sfx.play(PlaySfxParams {
                amplifier: f32::from_bits(UI_SFX_VOLUME.load(Ordering::Relaxed)),
            });
        }
    });
}
