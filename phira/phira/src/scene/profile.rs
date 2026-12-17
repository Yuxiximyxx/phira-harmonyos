prpr_l10n::tl_file!("profile");

use super::{SongScene, TEX_BACKGROUND, TEX_ICON_BACK};
use crate::{
    client::{recv_raw, Client, Record, User, UserManager},
    deeplink::{start_chart_opening, DeepLinkChartOpening},
    get_data,
    icons::Icons,
    page::{ChartItem, Fader, Illustration, SFader},
};
use anyhow::Result;
use chrono::Local;
#[cfg(feature = "hykb")]
use inputbox::InputBox;
use macroquad::prelude::*;
#[cfg(feature = "hykb")]
use prpr::scene::{request_input, return_input, take_input};
use prpr::{
    core::BOLD_FONT,
    ext::{open_url, semi_white, RectExt, SafeTexture, ScaleType, BLACK_TEXTURE},
    judge::icon_index,
    scene::{request_file, return_file, show_error, show_message, take_file, NextScene, Scene},
    task::Task,
    time::TimeManager,
    ui::{button_hit, DRectButton, Dialog, RectButton, Scroll, Ui},
};
use serde_json::json;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::Notify;

struct RecordItem {
    record: Record,
    name: Task<Result<String>>,
    btn: DRectButton,
    illu: Illustration,
}

pub struct ProfileScene {
    id: i32,
    user: Option<Arc<User>>,
    user_badges: Vec<String>,

    pf_scroll: Scroll,

    background: SafeTexture,

    icon_back: SafeTexture,
    icons: Arc<Icons>,

    btn_back: RectButton,
    btn_name: RectButton,
    btn_open_web: DRectButton,
    btn_web_login: DRectButton,
    web_login_task: Option<Task<Result<String>>>,
    btn_logout: DRectButton,
    btn_delete: DRectButton,
    #[cfg(feature = "hykb")]
    btn_transfer: DRectButton,
    #[cfg(feature = "hykb")]
    transfer_task: Option<Task<Result<()>>>,

    load_task: Option<Task<Result<Arc<User>>>>,

    avatar_btn: RectButton,
    avatar_task: Option<Task<Result<()>>>,

    should_delete: Arc<AtomicBool>,
    delete_task: Option<Task<Result<()>>>,

    scroll: Scroll,
    record_task: Option<Task<Result<Vec<RecordItem>>>>,
    record_items: Option<Vec<RecordItem>>,
    chart_opening: Option<DeepLinkChartOpening>,

    sf: SFader,
    fader: Fader,

    rank_icons: [SafeTexture; 8],
}

impl ProfileScene {
    pub fn new(id: i32, icons: Arc<Icons>, rank_icons: [SafeTexture; 8]) -> Self {
        UserManager::request(id);
        let load_task = Some(Task::new(Client::load(id)));
        once_cell::sync::Lazy::force(&BLACK_TEXTURE);
        Self {
            id,
            user: None,
            user_badges: Vec::new(),

            pf_scroll: Scroll::new(),

            background: TEX_BACKGROUND.with(|it| it.borrow().clone().unwrap()),

            icon_back: TEX_ICON_BACK.with(|it| it.borrow().clone().unwrap()),
            icons,

            btn_back: RectButton::new(),
            btn_name: RectButton::new(),
            btn_open_web: DRectButton::new(),
            btn_web_login: DRectButton::new(),
            web_login_task: None,
            btn_logout: DRectButton::new(),
            btn_delete: DRectButton::new(),
            #[cfg(feature = "hykb")]
            btn_transfer: DRectButton::new(),
            #[cfg(feature = "hykb")]
            transfer_task: None,

            load_task,

            avatar_btn: RectButton::new(),
            avatar_task: None,

            should_delete: Arc::default(),
            delete_task: None,

            scroll: Scroll::new(),
            record_task: Some(Task::new(async move {
                let records: Vec<Record> = recv_raw(Client::get(format!("/record?player={id}"))).await?.json().await?;
                Ok(records
                    .into_iter()
                    .map(|it| {
                        let illu = {
                            let chart = it.chart.clone();
                            let notify = Arc::new(Notify::new());
                            Illustration {
                                texture: (BLACK_TEXTURE.clone(), BLACK_TEXTURE.clone()),
                                notify: Arc::clone(&notify),
                                task: Some(Task::new({
                                    async move {
                                        notify.notified().await;
                                        let illu = &chart.fetch().await?.illustration;
                                        Ok((illu.load_thumbnail().await?, None))
                                    }
                                })),
                                loaded: Arc::default(),
                                load_time: f32::NAN,
                            }
                        };
                        let chart = it.chart.clone();
                        RecordItem {
                            record: it,
                            name: Task::new(async move { Ok(chart.fetch().await?.name.clone()) }),
                            btn: DRectButton::new(),
                            illu,
                        }
                    })
                    .collect())
            })),
            record_items: None,
            chart_opening: None,

            sf: SFader::new(),
            fader: Fader::new().with_distance(0.12),

            rank_icons,
        }
    }
}

impl Scene for ProfileScene {
    fn enter(&mut self, tm: &mut TimeManager, _target: Option<RenderTarget>) -> Result<()> {
        self.chart_opening = None;
        self.sf.enter(tm.now() as _);
        Ok(())
    }

    fn update(&mut self, tm: &mut TimeManager) -> Result<()> {
        let t = tm.now() as f32;

        self.pf_scroll.update(t);
        self.scroll.update(t);

        if let Some(task) = &mut self.load_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => show_error(err.context(tl!("load-user-failed"))),
                    Ok(res) => {
                        self.user_badges.clear();
                        for badge in &res.badges {
                            match badge.as_str() {
                                "admin" => self.user_badges.push(tl!("badge-admin").into_owned()),
                                "sponsor" => self.user_badges.push(tl!("badge-sponsor").into_owned()),
                                _ => self
                                    .user_badges
                                    .push(res.badge_names.get(badge).cloned().unwrap_or_else(|| badge.clone())),
                            }
                        }
                        self.user = Some(res);
                    }
                }
                self.load_task = None;
            }
        }
        if let Some((id, file)) = take_file() {
            if id == "avatar" {
                self.avatar_task = Some(Task::new(async move {
                    let id = Client::upload_file("avatar", std::fs::read(file)?).await?;
                    recv_raw(Client::post("/edit/avatar", &json!({ "file": id }))).await?;
                    Ok(())
                }));
            } else {
                return_file(id, file);
            }
        }
        if let Some(task) = &mut self.avatar_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => {
                        show_error(err.context(tl!("edit-avatar-failed")));
                    }
                    Ok(_) => {
                        show_message(tl!("edit-avatar-success")).ok();
                        let id = get_data().me.as_ref().unwrap().id;
                        Client::clear_cache::<User>(id)?;
                        UserManager::clear_cache(id)?;
                        UserManager::request(id);
                    }
                }
                self.avatar_task = None;
            }
        }

        if let Some(task) = &mut self.delete_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => {
                        show_error(err.context(tl!("delete-failed")));
                    }
                    Ok(_) => {
                        show_message(tl!("delete-req-sent")).ok();
                    }
                }
                self.delete_task = None;
            }
        }

        if let Some(task) = &mut self.web_login_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => show_error(err.context(tl!("web-login-failed"))),
                    // The ticket rides in the fragment so it never reaches
                    // server logs; it is single-use and expires in minutes.
                    Ok(ticket) => open_url(&format!("https://phira.moe/auth/app#ticket={ticket}"))?,
                }
                self.web_login_task = None;
            }
        }

        #[cfg(feature = "hykb")]
        if let Some((id, text)) = take_input() {
            if id == "transfer-email" {
                let email = text.trim().to_owned();
                if !email.is_empty() {
                    self.transfer_task = Some(Task::new(async move {
                        Client::transfer_request(&email).await?;
                        Ok(())
                    }));
                }
            } else {
                return_input(id, text);
            }
        }

        #[cfg(feature = "hykb")]
        if let Some(task) = &mut self.transfer_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => show_error(err.context(tl!("transfer-failed"))),
                    Ok(_) => {
                        Dialog::plain(tl!("hykb-transfer"), tl!("transfer-email-sent")).show();
                    }
                }
                self.transfer_task = None;
            }
        }

        if let Some(task) = &mut self.record_task {
            if let Some(res) = task.take() {
                match res {
                    Err(err) => show_error(err.context(tl!("load-record-failed"))),
                    Ok(val) => {
                        self.record_items = Some(val);
                        self.fader.sub(t);
                    }
                }
                self.record_task = None;
            }
        }

        if let Some(res) = self.chart_opening.as_mut().and_then(|it| it.take_result()) {
            match res {
                Err(err) => {
                    use crate::scene::L10N_LOCAL;
                    show_error(err.context(itl!("deeplink-open-failed")));
                    self.chart_opening = None;
                }
                Ok(chart) => {
                    let mut item = ChartItem::from_remote(&chart);
                    let mods = if let Some(local) = get_data().charts.iter().find(|it| it.info.id == Some(chart.id)) {
                        // SongScene compares these local timestamps with the remote version.
                        item.info = local.info.clone();
                        item.local_path = Some(local.local_path.clone());
                        local.mods
                    } else {
                        Default::default()
                    };
                    let local_path = item.local_path.clone();
                    // Keep the loading overlay until the scene transition finishes,
                    // so the profile does not flash through between the two.
                    self.sf
                        .goto(t, SongScene::new(item, local_path, Arc::clone(&self.icons), self.rank_icons.clone(), mods));
                }
            }
        }

        if self.should_delete.fetch_and(false, Ordering::Relaxed) {
            self.delete_task = Some(Task::new(async move {
                recv_raw(Client::post("/delete-account", &())).await?;
                Ok(())
            }));
        }

        if let Some(items) = &mut self.record_items {
            for item in items {
                item.illu.settle(t);
            }
        }

        Ok(())
    }

    fn touch(&mut self, tm: &mut TimeManager, touch: &Touch) -> Result<bool> {
        if self.sf.transiting() {
            return Ok(true);
        }
        if self.avatar_task.is_some() {
            return Ok(true);
        }
        let t = tm.now() as f32;
        if let Some(opening) = &mut self.chart_opening {
            if opening.touch(touch, t) {
                self.chart_opening = None;
            }
            return Ok(true);
        }
        if self.pf_scroll.touch(touch, t) {
            return Ok(true);
        }
        if self.btn_back.touch(touch) {
            button_hit();
            self.sf.next(t, NextScene::Pop);
            return Ok(true);
        }
        if self.btn_name.touch(touch) {
            if let Some(user) = &self.user {
                unsafe { get_internal_gl() }.quad_context.clipboard_set(&user.name);
                show_message(tl!("name-copied")).ok();
            }
            return Ok(true);
        }
        if self.btn_open_web.touch(touch, t) {
            open_url(&format!("https://phira.moe/user/{}", self.id))?;
            return Ok(true);
        }
        if self.web_login_task.is_none() && self.btn_web_login.touch(touch, t) {
            self.web_login_task = Some(Task::new(Client::create_web_ticket()));
            return Ok(true);
        }
        if self.btn_logout.touch(touch, t) {
            crate::force_logout();
            show_message(tl!("logged-out")).ok();
            self.sf.next(t, NextScene::Pop);
            return Ok(true);
        }
        if self.btn_delete.touch(touch, t) {
            let res = self.should_delete.clone();
            Dialog::plain(ttl!("del-confirm").into_owned(), tl!("delete-confirm").into_owned())
                .buttons(vec![ttl!("cancel").into_owned(), ttl!("confirm").into_owned()])
                .countdown(5)
                .listener(move |_dialog, id| {
                    if id == 1 {
                        res.store(true, Ordering::SeqCst);
                    }
                    false
                })
                .show();
            return Ok(true);
        }
        #[cfg(feature = "hykb")]
        if self.transfer_task.is_none() && self.btn_transfer.touch(touch, t) {
            request_input("transfer-email", InputBox::new().title(tl!("hykb-transfer")).prompt(tl!("transfer-prompt")));
            return Ok(true);
        }
        if get_data().me.as_ref().is_some_and(|it| it.id == self.id) && self.avatar_btn.touch(touch) {
            request_file("avatar");
            return Ok(true);
        }

        let scrolled = self.scroll.touch(touch, t);
        if scrolled || !self.scroll.contains(touch) {
            let cancelled = Touch {
                phase: TouchPhase::Cancelled,
                ..touch.clone()
            };
            if let Some(items) = &mut self.record_items {
                for item in items {
                    item.btn.touch(&cancelled, t);
                }
            }
            return Ok(scrolled);
        }
        if let Some(items) = &mut self.record_items {
            for item in items {
                if item.btn.touch(touch, t) {
                    self.scroll.y_scroller.halt();
                    self.chart_opening = Some(start_chart_opening(item.record.chart.id));
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    fn render(&mut self, tm: &mut TimeManager, ui: &mut Ui) -> Result<()> {
        set_camera(&ui.camera());
        let t = tm.now() as f32;

        let sr = ui.screen_rect();
        ui.fill_rect(sr, (*self.background, sr));
        ui.fill_rect(sr, Color::new(0.03, 0.05, 0.09, 0.36));
        let back_r = ui.back_rect();
        self.btn_back.set(ui, back_r);
        let back_glow = if self.btn_back.touching() { 0.85 } else { 0.0 };
        ui.glass_panel(back_r, back_r.h * 0.5, back_glow);
        let back_ir = back_r.feather(-0.021);
        ui.fill_rect(back_ir, (*self.icon_back, back_ir, ScaleType::Fit));

        let r = Rect::new(-0.92, -ui.top + 0.16, 0.58, ui.top * 2. - 0.21);
        ui.glass_panel(r, 0.036, 0.04);

        if let Some(user) = &self.user {
            ui.scope(|ui| {
                ui.dx(r.x);
                ui.dy(r.y);
                self.pf_scroll.size((r.w, r.h));
                self.pf_scroll.render(ui, |ui| {
                    ui.dx(-r.x);
                    ui.dy(-r.y);
                    let ow = r.w;
                    let oy = r.y;
                    let pad = 0.028;
                    let mw = r.w - pad * 2.;
                    let cx = r.center().x;
                    let radius = 0.115;
                    let r = ui.avatar(cx, r.y + radius + 0.046, radius, t, UserManager::opt_avatar(self.id, &self.icons.user));
                    self.avatar_btn.set(ui, r);
                    let r = ui
                        .text(&user.name)
                        .size(0.74)
                        .pos(cx, r.bottom() + 0.028)
                        .anchor(0.5, 0.)
                        .max_width(mw)
                        .color(user.name_color())
                        .draw_using(&BOLD_FONT);
                    self.btn_name.set(ui, r);
                    let r = ui
                        .text(format!("#{}", self.id))
                        .size(0.35)
                        .pos(cx, r.bottom() + 0.008)
                        .anchor(0.5, 0.)
                        .color(semi_white(0.52))
                        .draw();
                    let rks_text = format!("RKS {:.2}", user.rks);
                    let rks_w = ui.text(&rks_text).size(0.46).measure().w;
                    let rks_pill = Rect::new(cx - rks_w * 0.5 - 0.028, r.bottom() + 0.016, rks_w + 0.056, 0.058);
                    let rks_path = rks_pill.rounded(rks_pill.h * 0.5);
                    ui.glass_tint_path(rks_pill, &rks_path, ui.accent(), 0.25);
                    ui.text(rks_text)
                        .size(0.46)
                        .pos(cx, rks_pill.center().y)
                        .anchor(0.5, 0.5)
                        .no_baseline()
                        .color(WHITE)
                        .draw();
                    let mut r = ui
                        .text(user.bio.as_deref().unwrap_or(""))
                        .pos(cx, rks_pill.bottom() + 0.016)
                        .anchor(0.5, 0.)
                        .multiline()
                        .max_width(mw)
                        .size(0.4)
                        .color(semi_white(0.84))
                        .draw();
                    if !self.user_badges.is_empty() {
                        r = ui
                            .text(self.user_badges.join(" "))
                            .pos(cx, r.bottom() + 0.012)
                            .anchor(0.5, 0.)
                            .size(0.46)
                            .draw();
                    }
                    let r = ui
                        .text(tl!("last-login", "time" => user.last_login.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()))
                        .pos(cx, r.bottom() + 0.014)
                        .anchor(0.5, 0.)
                        .size(0.36)
                        .color(semi_white(0.56))
                        .draw();
                    let hw = 0.21;
                    let bh = 0.088;
                    let mut r = Rect::new(cx - hw, r.bottom() + 0.026, hw * 2., bh);
                    self.btn_open_web.config.radius = bh * 0.5;
                    self.btn_open_web.render_text(ui, r, t, ttl!("open-in-web"), 0.50, true);
                    r.y += r.h + 0.018;
                    if get_data().me.as_ref().is_some_and(|it| it.id == self.id) {
                        self.btn_web_login.config.radius = bh * 0.5;
                        self.btn_web_login.render_text(ui, r, t, tl!("web-login"), 0.50, false);
                        r.y += r.h + 0.018;
                        self.btn_logout.config.radius = bh * 0.5;
                        self.btn_logout.render_text(ui, r, t, tl!("logout"), 0.50, false);
                        r.y += r.h + 0.018;
                        self.btn_delete.config.radius = bh * 0.5;
                        self.btn_delete
                            .render_text_color(ui, r, t, tl!("delete"), 0.50, false, Color::from_hex_rgb(0xff6961));
                        // Pure-HYKB players (bound, no email) can migrate their
                        // binding onto an existing email account. There is no
                        // in-app bind/unbind: email sessions run GTS
                        // anti-addiction and never touch the HYKB login SDK.
                        #[cfg(feature = "hykb")]
                        if get_data().me.as_ref().is_some_and(|it| it.hykb_uid.is_some() && it.email.is_none()) {
                            r.y += r.h + 0.018;
                            self.btn_transfer.config.radius = bh * 0.5;
                            self.btn_transfer.render_text(ui, r, t, tl!("hykb-transfer"), 0.50, false);
                        }
                    }
                    (ow, r.bottom() - oy + 0.04)
                });
            });
        } else {
            ui.loading(r.center().x, r.center().y, t, Color::new(0.45, 0.74, 1.0, 1.0), ());
        }

        let r = Rect::new(r.right() + 0.036, r.y, 0.94 - r.right() - 0.036, r.h);
        if let Some(items) = &mut self.record_items {
            self.fader.reset();
            self.fader.for_sub(|f| {
                ui.scope(|ui| {
                    ui.dx(r.x);
                    ui.dy(r.y);
                    let o = self.scroll.y_scroller.offset;
                    self.scroll.size((r.w, r.h));
                    self.scroll.render(ui, |ui| {
                        let n = items.len();
                        let h = 0.21;
                        let pad = 0.016;
                        let mut iter = items.iter_mut();
                        for i in 0..n.div_ceil(2) {
                            for j in 0..(n - i * 2).min(2) {
                                let Some(item) = iter.next() else { unreachable!() };
                                f.render(ui, t, |ui| {
                                    let cr = Rect::new(j as f32 * r.w / 2. + pad, i as f32 * h + pad, r.w / 2. - pad * 2., h - pad * 2.);
                                    item.btn.invalidate();
                                    if cr.y - o > r.h || cr.bottom() - o < 0. {
                                        return;
                                    }
                                    item.illu.notify();
                                    item.btn.config.radius = 0.028;
                                    let press = 1. - item.btn.progress(t);
                                    item.btn.render_shadow(ui, cr, t, |ui, path| {
                                        ui.fill_path(&path, (*item.illu.texture.0, cr));
                                        ui.fill_path(
                                            &path,
                                            (
                                                Color::new(0.04, 0.06, 0.11, 0.42),
                                                (cr.x, cr.y),
                                                Color::new(0.03, 0.05, 0.09, 0.84),
                                                (cr.x, cr.bottom()),
                                            ),
                                        );
                                        ui.stroke_path(
                                            &path,
                                            0.0022,
                                            (
                                                Color::new(0.84, 0.92, 1.0, 0.26 + press * 0.28),
                                                (cr.x, cr.y),
                                                Color::new(0.60, 0.72, 0.92, 0.10 + press * 0.14),
                                                (cr.x, cr.bottom()),
                                            ),
                                        );
                                    });

                                    let icon = icon_index(item.record.score as _, item.record.full_combo);
                                    let s = cr.h - pad * 2.2;
                                    let ir = Rect::new(cr.x + pad * 1.1, cr.center().y - s * 0.5, s, s);
                                    ui.fill_rect(ir, (*self.rank_icons[icon], ir, ScaleType::Fit));

                                    let lf = ir.right() + 0.022;

                                    if let Some(Ok(name)) = item.name.get().as_ref() {
                                        ui.text(name)
                                            .pos(lf, ir.y + 0.004)
                                            .max_width(cr.right() - lf - 0.024)
                                            .size(0.52)
                                            .color(WHITE)
                                            .draw();
                                    }

                                    let sc_r = ui
                                        .text(format!("{:07}", item.record.score))
                                        .pos(lf, ir.bottom() - 0.012)
                                        .anchor(0., 1.)
                                        .size(0.58)
                                        .color(Color::new(0.82, 0.91, 1.0, 0.92))
                                        .draw_using(&BOLD_FONT);
                                    if item.record.full_combo {
                                        ui.text("FC")
                                            .pos(sc_r.right() + 0.016, ir.bottom() - 0.015)
                                            .anchor(0., 1.)
                                            .size(0.42)
                                            .color(Color::from_hex_rgb(0x38bdf8))
                                            .draw_using(&BOLD_FONT);
                                    }
                                });
                            }
                        }
                        (r.w, h * n.div_ceil(2) as f32 + 0.04)
                    })
                });
            });
        } else {
            let ct = r.center();
            ui.loading(ct.x, ct.y, t, Color::new(0.45, 0.74, 1.0, 1.0), ());
        }

        if let Some(opening) = &mut self.chart_opening {
            opening.render(ui, t);
        }
        self.sf.render(ui, t);

        if self.avatar_task.is_some() {
            ui.full_loading(tl!("uploading-avatar"), t);
        }
        #[cfg(feature = "hykb")]
        if self.transfer_task.is_some() {
            ui.full_loading(tl!("transfer-requesting"), t);
        }
        Ok(())
    }

    fn next_scene(&mut self, tm: &mut TimeManager) -> NextScene {
        self.sf.next_scene(tm.now() as f32).unwrap_or_default()
    }
}
