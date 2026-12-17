use crate::{anim::Anim, get_data, Result};
use macroquad::prelude::*;
use prpr::{
    ext::RectExt,
    ui::{button_hit, rounded_rect_shadow, RectButton, ShadowConfig, Ui},
};
use std::borrow::Cow;

pub type TitleFn = fn() -> Cow<'static, str>;

struct TabItem<T> {
    value: T,
    title: TitleFn,
    btn: RectButton,
}

pub struct Tabs<T> {
    items: Vec<TabItem<T>>,
    selected: usize,

    y_upper: Anim<f32>,
    y_lower: Anim<f32>,

    content_progress: Anim<f32>,
    prev_go_up: bool,
    prev: usize,

    changed: bool,
}

impl<T> Tabs<T> {
    const LEFT: f32 = -0.955;
    const WIDTH: f32 = 0.24;
    const ITEM_H: f32 = 0.115;
    const DURATIONS: (f32, f32) = (0.18, 0.28);
    const CONTENT_DY: f32 = 0.045;
    const CONTENT_DURATION: f32 = 0.28;

    pub fn new(items: impl IntoIterator<Item = (T, TitleFn)>) -> Self {
        Tabs {
            items: items
                .into_iter()
                .map(|(value, title)| TabItem {
                    value,
                    title,
                    btn: RectButton::new(),
                })
                .collect(),
            selected: 0,

            y_upper: Anim::new(0.),
            y_lower: Anim::new(0.),

            content_progress: Anim::new(1.),
            prev_go_up: false,
            prev: 0,

            changed: false,
        }
    }

    pub fn selected(&self) -> &T {
        &self.items[self.selected].value
    }

    pub fn selected_mut(&mut self) -> &mut T {
        &mut self.items[self.selected].value
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.items.iter_mut().map(|item| &mut item.value)
    }

    pub fn changed(&mut self) -> bool {
        let changed = self.changed;
        self.changed = false;
        changed
    }

    pub fn goto(&mut self, t: f32, index: usize) {
        if index == self.selected {
            return;
        }

        let (mut upper, mut lower) = if get_data().prefer_reduced_motion { (0., 0.) } else { Self::DURATIONS };
        if index > self.selected {
            std::mem::swap(&mut upper, &mut lower);
            self.prev_go_up = true;
        } else {
            self.prev_go_up = false;
        }

        self.prev = self.selected;
        self.selected = index;
        self.y_upper.begin(t, upper);
        self.y_lower.begin(t, lower);
        self.content_progress.start(0., 1., t, Self::CONTENT_DURATION);

        self.changed = true;
    }

    pub fn touch(&mut self, touch: &Touch, t: f32) -> bool {
        for (index, item) in self.items.iter_mut().enumerate() {
            if item.btn.touch(touch) {
                button_hit();
                self.goto(t, index);
                return true;
            }
        }

        false
    }

    fn render_plain(&mut self, ui: &mut Ui, c: Color, first: bool) {
        let top_y = -ui.top + 0.175;
        let pad = 0.016;
        if first && !self.items.is_empty() {
            let rail = Rect::new(
                Self::LEFT,
                top_y - pad,
                Self::WIDTH,
                self.items.len() as f32 * Self::ITEM_H + pad * 2.,
            );
            ui.glass_panel(rail, 0.032, 0.05);
        }
        let mut r = Rect::new(Self::LEFT + 0.014, top_y, Self::WIDTH - 0.028, Self::ITEM_H);
        for (index, item) in self.items.iter_mut().enumerate() {
            if index == self.selected {
                self.y_upper.alter_to(r.y);
                self.y_lower.alter_to(r.bottom());
            }
            item.btn.set(ui, r);
            if first && index != self.selected && item.btn.touching() {
                let hr = r.nonuniform_feather(0.0, -0.009);
                ui.fill_path(&hr.rounded(hr.h * 0.5), Color::new(1., 1., 1., 0.10));
            }
            ui.text((item.title)())
                .pos(r.center().x, r.center().y)
                .anchor(0.5, 0.5)
                .no_baseline()
                .size(0.48)
                .max_width(r.w - 0.02)
                .color(c)
                .draw();
            r.y += Self::ITEM_H;
        }
    }

    pub fn render(&mut self, ui: &mut Ui, t: f32, cr: Rect, mut f: impl FnMut(&mut Ui, &mut T) -> Result<()>) -> Result<()> {
        self.render_plain(ui, Color::new(1., 1., 1., 0.72), true);

        let y_upper = self.y_upper.now(t);
        let y_lower = self.y_lower.now(t);
        let r = Rect::new(Self::LEFT + 0.014, y_upper, Self::WIDTH - 0.028, y_lower - y_upper).nonuniform_feather(0.0, -0.009);
        let pill_rad = (r.h * 0.5).max(0.01);
        rounded_rect_shadow(
            ui,
            r,
            &ShadowConfig {
                radius: pill_rad,
                elevation: 0.008,
                base: 0.4,
            },
        );
        let pill_path = r.rounded(pill_rad);
        ui.fill_path(
            &pill_path,
            (
                Color::new(0.24, 0.54, 0.99, 0.96),
                (r.x, r.y),
                Color::new(0.11, 0.39, 0.94, 0.96),
                (r.x, r.bottom()),
            ),
        );
        ui.stroke_path(&pill_path, 0.0022, Color::new(0.78, 0.90, 1.0, 0.48));
        ui.scissor(r, |ui| self.render_plain(ui, WHITE, false));

        ui.glass_panel(cr, 0.036, 0.0);
        ui.scissor::<Result<()>>(cr, |ui| {
            let p = if get_data().prefer_reduced_motion {
                1.
            } else {
                self.content_progress.now(t)
            };
            if p < 1. {
                ui.scope(|ui| {
                    let dy = Self::CONTENT_DY * p;
                    ui.dy(if self.prev_go_up { -dy } else { dy });
                    ui.alpha(1. - p, |ui| f(ui, &mut self.items[self.prev].value))
                })?;
            }

            ui.scope(|ui| {
                let dy = Self::CONTENT_DY * (1. - p);
                ui.dy(if self.prev_go_up { dy } else { -dy });
                ui.alpha(p, |ui| f(ui, &mut self.items[self.selected].value))
            })?;

            Ok(())
        })?;

        Ok(())
    }
}
