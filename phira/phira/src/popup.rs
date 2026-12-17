use crate::page::Fader;
use macroquad::prelude::*;
use nalgebra::Translation2;
use prpr::{
    core::Matrix,
    ext::{semi_white, RectExt},
    ui::{button_hit, rounded_rect_shadow, DRectButton, RectButton, Scroll, ShadowConfig, Ui},
};

pub struct Popup {
    scroll: Scroll,
    rect: Rect,
    showing: bool,
    options: Vec<(String, RectButton)>,
    selected: usize,
    left: f32,
    size: f32,
    height: f32,
    fader: Fader,
    changed: bool,
    auto_dismiss: bool,
    pending_dismiss: bool,
    auto_adjust: Option<Rect>,
}

impl Popup {
    pub fn new() -> Self {
        Self {
            scroll: Scroll::new(),
            rect: Rect::default(),
            showing: false,
            options: Vec::new(),
            selected: usize::MAX,
            left: 0.024,
            size: 0.6,
            height: 0.1,
            fader: Fader::new().with_time(0.24).with_distance(0.024),
            changed: false,
            auto_dismiss: true,
            pending_dismiss: false,
            auto_adjust: None,
        }
    }

    #[inline]
    pub fn with_options(mut self, options: Vec<String>) -> Self {
        self.set_options(options);
        self
    }

    #[inline]
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    #[inline]
    pub fn selected(&self) -> usize {
        self.selected
    }

    #[inline]
    pub fn set_options(&mut self, options: Vec<String>) {
        self.options = options.into_iter().map(|it| (it, RectButton::new())).collect();
    }

    #[inline]
    pub fn set_selected(&mut self, selected: usize) {
        self.selected = selected;
    }

    #[inline]
    pub fn set_auto_dismiss(&mut self, auto_dismiss: bool) {
        self.auto_dismiss = auto_dismiss;
    }

    #[inline]
    pub fn set_auto_adjust(&mut self, auto_adjust: Option<Rect>) {
        self.auto_adjust = auto_adjust;
    }

    pub fn set_bottom(&mut self, bottom: bool) {
        self.fader.distance = self.fader.distance.abs() * if bottom { 1. } else { -1. };
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn show(&mut self, ui: &mut Ui, t: f32, r: Rect) {
        self.rect = ui.rect_to_global(r);
        if let Some(area) = self.auto_adjust {
            self.rect.x = self.rect.x.clamp(area.x, area.right() - self.rect.w);
            self.rect.y = self.rect.y.clamp(area.y, area.bottom() - self.rect.h);
        }
        self.showing = true;
        self.fader.sub(t);
    }

    pub fn dismiss(&mut self, t: f32) {
        self.showing = false;
        self.fader.back(t);
    }

    pub fn render(&mut self, ui: &mut Ui, t: f32, alpha: f32) {
        if !self.fader.transiting() && !self.showing {
            return;
        }
        let r = self.rect;
        self.scroll.size((r.w, r.h));
        self.fader.reset();
        ui.abs_scope(|ui| {
            ui.dx(r.x);
            ui.dy(r.y);
            self.fader.for_sub(|f| {
                f.render(ui, t, |ui| {
                    let r = Rect::new(0., 0., r.w, r.h);
                    let rad = 0.030;
                    let mut cfg = ShadowConfig {
                        radius: rad,
                        elevation: 0.014,
                        ..Default::default()
                    };
                    cfg.base *= alpha;
                    rounded_rect_shadow(ui, r, &cfg);
                    let path = r.rounded(rad);
                    ui.fill_path(
                        &path,
                        (
                            Color::new(0.14, 0.17, 0.24, 0.94 * alpha),
                            (r.x, r.y),
                            Color::new(0.09, 0.11, 0.16, 0.96 * alpha),
                            (r.x, r.bottom()),
                        ),
                    );
                    ui.stroke_path(&path, 0.0024, Color::new(0.80, 0.90, 1.0, 0.28 * alpha));
                    self.scroll.render(ui, |ui| {
                        for (id, (opt, btn)) in self.options.iter_mut().enumerate() {
                            if id != 0 {
                                ui.fill_rect(Rect::new(0.024, -0.001, r.w - 0.048, 0.0018), semi_white(0.12 * alpha));
                            }
                            let r = Rect::new(0., 0., r.w, self.height);
                            btn.set(ui, r);
                            let chosen = id == self.selected;
                            if chosen {
                                let hr = r.nonuniform_feather(-0.012, -0.008);
                                let hp = hr.rounded(hr.h * 0.5);
                                let ac = ui.accent();
                                ui.fill_path(&hp, Color::new(ac.r, ac.g, ac.b, 0.88 * alpha));
                            } else if btn.touching() {
                                let hr = r.nonuniform_feather(-0.012, -0.008);
                                let hp = hr.rounded(hr.h * 0.5);
                                ui.fill_path(&hp, semi_white(0.12 * alpha));
                            }
                            ui.text(opt.as_str())
                                .pos(self.left + 0.006, self.height / 2.)
                                .anchor(0., 0.5)
                                .no_baseline()
                                .size(self.size * 0.94)
                                .max_width(r.w - self.left * 2. - 0.012)
                                .color(semi_white(alpha))
                                .draw();
                            ui.dy(self.height);
                        }
                        (r.w, self.options.len() as f32 * self.height)
                    });
                });
            });
        });
    }

    pub fn update(&mut self, t: f32) {
        if self.showing {
            let old_matrix = self.scroll.matrix();
            let mut transform = Matrix::identity();
            transform *= Translation2::new(self.rect.x, self.rect.y).to_homogeneous();
            if let Some(inv) = transform.try_inverse() {
                self.scroll.set_matrix(Some(inv));
            }
            self.scroll.update(t);
            self.scroll.set_matrix(old_matrix);
        } else {
            self.scroll.update(t);
        }
        self.fader.done(t);
    }

    pub fn touch(&mut self, touch: &Touch, t: f32) -> bool {
        if self.pending_dismiss {
            if touch.phase == TouchPhase::Ended {
                self.dismiss(t);
                self.pending_dismiss = false;
            }
            return true;
        }
        if self.showing {
            if touch.phase != TouchPhase::Started || self.rect.contains(touch.position) {
                if self.scroll.touch(touch, t) {
                    return true;
                }
                if self.rect.contains(touch.position) {
                    for (id, (_, btn)) in self.options.iter_mut().enumerate() {
                        if btn.touch(touch) {
                            button_hit();
                            if self.selected != id {
                                self.selected = id;
                                self.changed = true;
                            }
                            if self.auto_dismiss {
                                self.dismiss(t);
                            }
                            return true;
                        }
                    }
                    return true;
                }
                false
            } else if touch.phase == TouchPhase::Started {
                self.pending_dismiss = true;
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    #[inline]
    pub fn showing(&self) -> bool {
        self.showing
    }

    #[inline]
    pub fn changed(&mut self) -> bool {
        if self.changed {
            self.changed = false;
            true
        } else {
            false
        }
    }
}

pub struct ChooseButton {
    btn: DRectButton,
    popup: Popup,
    width: Option<f32>,
    height: f32,
    need_to_show: bool,
}

impl ChooseButton {
    pub fn new() -> Self {
        Self {
            btn: DRectButton::new(),
            popup: Popup::new(),
            width: None,
            height: 0.34,
            need_to_show: false,
        }
    }

    #[inline]
    pub fn with_options(mut self, options: Vec<String>) -> Self {
        self.popup = self.popup.with_options(options);
        self
    }

    #[inline]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.popup.selected = selected;
        self
    }

    #[inline]
    pub fn selected(&self) -> usize {
        self.popup.selected
    }

    #[inline]
    pub fn changed(&mut self) -> bool {
        self.popup.changed()
    }

    pub fn render(&mut self, ui: &mut Ui, r: Rect, t: f32) {
        self.btn
            .render_text(ui, r, t, &self.popup.options[self.popup.selected].0, self.popup.size, false);
        if self.need_to_show {
            let pad = 0.007;
            let mut rr = Rect::new(r.x, r.bottom() + pad, self.width.unwrap_or(r.w), self.height);
            let delta = 0.1;
            rr.x -= delta;
            rr.w += delta;
            self.popup.set_bottom(true);
            self.popup.show(ui, t, rr);
            self.need_to_show = false;
        }
    }

    #[inline]
    pub fn render_top(&mut self, ui: &mut Ui, t: f32, alpha: f32) {
        self.popup.render(ui, t, alpha);
    }

    pub fn update(&mut self, t: f32) {
        self.popup.update(t);
    }

    pub fn top_touch(&mut self, touch: &Touch, t: f32) -> bool {
        if self.popup.showing() {
            if self.popup.touch(touch, t) {
                return true;
            }
            self.popup.rect.contains(touch.position)
        } else {
            self.popup.fader.transiting()
        }
    }

    pub fn touch(&mut self, touch: &Touch, t: f32) -> bool {
        if self.btn.touch(touch, t) {
            self.need_to_show = true;
            true
        } else {
            false
        }
    }
}
