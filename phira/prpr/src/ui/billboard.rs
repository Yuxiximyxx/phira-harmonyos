use crate::{
    ext::{RectExt, SafeTexture, ScaleType},
    ui::Ui,
};
use macroquad::prelude::*;
use std::{
    mem::ManuallyDrop,
    rc::{Rc, Weak},
};

pub const IN_TIME: f32 = 0.36;
pub const OUT_TIME: f32 = 0.30;
pub const PADDING: f32 = 0.022;

#[derive(Default, Clone)]
#[repr(u8)]
pub enum MessageKind {
    #[default]
    Info,
    Warn,
    Ok,
    Error,
}

impl MessageKind {
    pub fn color(&self) -> Color {
        match self {
            Self::Info => Color::new(0.16, 0.71, 0.96, 1.),
            Self::Warn => Color::new(1., 0.66, 0.15, 1.),
            Self::Ok => Color::new(0.4, 0.73, 0.42, 1.),
            Self::Error => Color::new(0.96, 0.26, 0.21, 1.),
        }
    }
}

pub struct Message {
    content: String,
    time: f32,
    end_time: f32,
    position: f32,
    target_position: f32,
    last_time: f32,
    width: f32,
    kind: MessageKind,
    handle: Weak<()>,
}

impl Message {
    pub fn new(content: String, time: f32, duration: f32, kind: MessageKind) -> (Self, MessageHandle) {
        let rc = Rc::new(());
        let handle = Rc::downgrade(&rc);
        (
            Self {
                content,
                time,
                end_time: time + duration,
                position: 0.,
                target_position: 0.,
                last_time: time,
                width: 0.,
                kind,
                handle,
            },
            MessageHandle(Some(ManuallyDrop::new(rc))),
        )
    }
}

pub struct MessageHandle(Option<ManuallyDrop<Rc<()>>>);
impl MessageHandle {
    pub fn cancel(&mut self) {
        if let Some(rc) = self.0.take() {
            ManuallyDrop::into_inner(rc);
        }
    }
}

pub struct BillBoard {
    messages: Vec<Message>,
    icons: Option<[SafeTexture; 4]>,
}

impl Default for BillBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl BillBoard {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            icons: None,
        }
    }

    pub fn set_icons(&mut self, icons: [SafeTexture; 4]) {
        self.icons = Some(icons);
    }

    pub fn add(&mut self, mut msg: Message) {
        msg.position = self.messages.len() as f32;
        msg.target_position = msg.position;
        self.messages.push(msg);
    }

    pub fn render(&mut self, ui: &mut Ui, t: f32) {
        let rt = 1. - PADDING;
        let tp = -ui.top + PADDING;
        let h = 0.1;
        let pd = 0.014;
        let rh = h + 0.02;
        let mut pos = 0;
        self.messages.retain_mut(|msg| {
            if msg.end_time > t && msg.handle.strong_count() == 0 {
                msg.end_time = t;
            }
            let (rt, msg_alpha) = if t >= msg.end_time {
                let p = (t - msg.end_time) / OUT_TIME;
                if p > 1. {
                    return false;
                }
                let eased = 1. - (1. - p).powi(3);
                (rt + msg.width * 0.45 * eased, (1. - eased).clamp(0., 1.))
            } else {
                msg.target_position = pos as f32;
                pos += 1;
                if msg.width == 0. {
                    (3., 0.)
                } else {
                    let p = ((t - msg.time) / IN_TIME).clamp(0., 1.);
                    let eased = 1. - (1. - p).powi(4);
                    (rt + msg.width * 0.45 * (1. - eased), eased)
                }
            };
            let dt = (t - msg.last_time).clamp(0., 0.05);
            let p = (0.5_f32).powf(dt / 0.065);
            msg.position = msg.position * p + msg.target_position * (1. - p);
            msg.last_time = t;
            let tp = tp + msg.position * rh;
            ui.alpha(msg_alpha, |ui| {
                let mut tx = ui
                    .text(&msg.content)
                    .pos(rt - pd * 1.4, tp + h / 2.)
                    .anchor(1., 0.5)
                    .no_baseline()
                    .size(0.56)
                    .max_width(0.8);
                let r = tx.measure();
                let pill = Rect::new(r.x - pd * 1.2 - h, tp, r.w + pd * 2.6 + h, h);
                msg.width = pill.w + 0.16;
                let rad = h * 0.5;
                let pill_path = pill.rounded(rad);
                let kind_color = msg.kind.color();
                tx.ui.fill_path(
                    &pill_path,
                    (
                        Color::new(0.14, 0.17, 0.24, 0.94),
                        (pill.x, pill.y),
                        Color::new(0.09, 0.11, 0.16, 0.96),
                        (pill.x, pill.bottom()),
                    ),
                );
                tx.ui.fill_path(
                    &pill_path,
                    (
                        Color::new(0.78, 0.90, 1.0, 0.08),
                        (pill.x, pill.y),
                        Color::new(0.78, 0.90, 1.0, 0.0),
                        (pill.x, pill.y + pill.h * 0.45),
                    ),
                );
                tx.ui.stroke_path(
                    &pill_path,
                    0.0024,
                    Color::new(
                        0.55 + kind_color.r * 0.45,
                        0.55 + kind_color.g * 0.45,
                        0.55 + kind_color.b * 0.45,
                        0.50,
                    ),
                );
                let badge_r = h * 0.36;
                let badge_cx = pill.x + h * 0.5;
                let badge_cy = pill.center().y;
                tx.ui.fill_circle(
                    badge_cx,
                    badge_cy,
                    badge_r,
                    Color::new(kind_color.r, kind_color.g, kind_color.b, 0.90),
                );
                if let Some(icons) = self.icons.as_ref() {
                    let ir = Rect::new(badge_cx, badge_cy, 0., 0.).feather(badge_r * 0.65);
                    tx.ui.fill_rect(ir, (*icons[msg.kind.clone() as u8 as usize], ir, ScaleType::Fit));
                }
                if t < msg.end_time {
                    let frac = (1. - (t - msg.time) / (msg.end_time - msg.time)).clamp(0., 1.);
                    let bar_w = (pill.w - h * 0.9) * frac;
                    if bar_w > 0.004 {
                        let bar = Rect::new(pill.x + h * 0.45, pill.bottom() - 0.008, bar_w, 0.004);
                        tx.ui.fill_path(&bar.rounded(0.002), Color::new(kind_color.r, kind_color.g, kind_color.b, 0.78));
                    }
                }
                tx.draw();
            });
            true
        });
    }
}
