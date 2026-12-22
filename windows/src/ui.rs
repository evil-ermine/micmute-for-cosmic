// SPDX-License-Identifier: GPL-3.0-or-later
use crate::apps::{Found, discover};
use crate::config::{Activation, App, LANGUAGES, Scope, Settings};
use crate::engine::State;
use crate::i18n::Translator;
use crate::tray::{self, Request};
use crate::{input, sound, system};
use eframe::egui::{self, Align, Color32, FontFamily, FontId, Layout, RichText, Vec2, vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const TITLE: &str = "MicMute for Windows";
const REPOSITORY: &str = "https://github.com/evil-ermine/micmute-for-cosmic";
/// Catalog key and Segoe icon of each page.
const PAGES: [(&str, &str); 5] = [
    ("applications", "\u{E720}"),
    ("shortcut", "\u{E765}"),
    ("delay", "\u{E916}"),
    ("sound", "\u{E767}"),
    ("language", "\u{F2B7}"),
];

enum Event {
    Apps(Result<Vec<Found>, &'static str>),
    Captured(Result<Option<Vec<String>>, &'static str>),
    Chosen(bool, Option<String>),
    Status(Option<State>),
    Failed(&'static str),
}

struct Window {
    values: Settings,
    t: Translator,
    /// The file could not be read; saving would discard it.
    invalid: bool,
    page: usize,
    apps: Vec<Found>,
    state: Option<State>,
    next_status: Instant,
    capturing: Option<Arc<AtomicBool>>,
    choosing: bool,
    notice: Option<&'static str>,
    about: bool,
    adding: bool,
    add: App,
    icons: bool,
    events: Receiver<Event>,
    sender: Sender<Event>,
    snapshot: Option<(String, u32)>,
}

fn install_fonts(ctx: &egui::Context) -> bool {
    let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |file: &str, families: &[FontFamily]| {
        let Ok(data) = std::fs::read(format!("{root}\\Fonts\\{file}")) else {
            return false;
        };
        fonts.font_data.insert(file.into(), Arc::new(egui::FontData::from_owned(data)));
        for family in families {
            fonts.families.entry(family.clone()).or_default().insert(0, file.into());
        }
        true
    };
    add("segoeui.ttf", &[FontFamily::Proportional]);
    let bold = FontFamily::Name("bold".into());
    if !add("seguisb.ttf", std::slice::from_ref(&bold)) {
        fonts.families.insert(bold, fonts.families[&FontFamily::Proportional].clone());
    }
    let mut add_icons = |file: &str| {
        let Ok(data) = std::fs::read(format!("{root}\\Fonts\\{file}")) else {
            return false;
        };
        fonts.font_data.insert("icons".into(), Arc::new(egui::FontData::from_owned(data)));
        fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".into()]);
        true
    };
    // Windows 11, then Windows 10.
    let icons = add_icons("SegoeIcons.ttf") || add_icons("segmdl2.ttf");
    ctx.set_fonts(fonts);
    icons
}

fn install_style(ctx: &egui::Context) {
    let [r, g, b] = system::accent().unwrap_or([0x0F, 0x8A, 0x5F]);
    let accent = Color32::from_rgb(r, g, b);
    let luminance = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    let on_accent = if luminance > 150.0 { Color32::BLACK } else { Color32::WHITE };
    ctx.set_theme(egui::ThemePreference::System);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            let dark = theme == egui::Theme::Dark;
            for (text, size) in [
                (egui::TextStyle::Body, 14.5),
                (egui::TextStyle::Button, 14.5),
                (egui::TextStyle::Small, 12.5),
            ] {
                style.text_styles.insert(text, FontId::proportional(size));
            }
            style.spacing.item_spacing = vec2(10.0, 10.0);
            style.spacing.button_padding = vec2(14.0, 7.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.icon_width = 20.0;
            style.spacing.icon_width_inner = 11.0;
            style.spacing.icon_spacing = 8.0;
            style.interaction.selectable_labels = false;
            let gray = Color32::from_gray;
            let v = &mut style.visuals;
            v.panel_fill = if dark { gray(32) } else { gray(243) };
            v.window_fill = if dark { gray(43) } else { gray(251) };
            v.faint_bg_color = v.window_fill;
            v.extreme_bg_color = if dark { gray(27) } else { Color32::WHITE };
            v.selection.bg_fill = accent;
            v.selection.stroke.color = on_accent;
            v.slider_trailing_fill = true;
            for (widget, fill) in [
                (&mut v.widgets.inactive, if dark { gray(56) } else { gray(230) }),
                (&mut v.widgets.hovered, if dark { gray(66) } else { gray(221) }),
                (&mut v.widgets.active, if dark { gray(76) } else { gray(211) }),
                (&mut v.widgets.open, if dark { gray(56) } else { gray(230) }),
            ] {
                widget.bg_fill = fill;
                widget.weak_bg_fill = fill;
                widget.expansion = 0.0;
                widget.corner_radius = 5.into();
                widget.fg_stroke.color = if dark { gray(240) } else { gray(25) };
            }
            // Outlines keep unchecked boxes and empty fields visible.
            let outline = if dark { gray(110) } else { gray(170) };
            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, outline);
            let text = if dark { gray(235) } else { gray(30) };
            v.widgets.noninteractive.fg_stroke.color = text;
        });
    }
}

fn bold(text: &str, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name("bold".into())))
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().window_fill)
        .corner_radius(8)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A label on the left with its control on the right.
fn row(ui: &mut egui::Ui, text: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(text);
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
}

fn switch(ui: &mut egui::Ui, on: &mut bool, name: &str) {
    let (rect, mut response) = ui.allocate_exact_size(vec2(42.0, 22.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let info = || egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, name);
    response.widget_info(info);
    let how = ui.ctx().animate_bool_responsive(response.id, *on);
    let visuals = ui.visuals();
    let idle = visuals.widgets.inactive;
    let (fill, knob) = if *on {
        (visuals.selection.bg_fill, visuals.selection.stroke.color)
    } else {
        (idle.bg_fill, idle.fg_stroke.color)
    };
    let ring = if response.has_focus() {
        egui::Stroke::new(2.0_f32, idle.fg_stroke.color)
    } else {
        egui::Stroke::NONE
    };
    ui.painter().rect(rect, 11.0, fill, ring, egui::StrokeKind::Outside);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, how);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 7.0, knob);
}

fn primary(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    let selection = ui.visuals().selection;
    egui::Button::new(RichText::new(text).color(selection.stroke.color)).fill(selection.bg_fill)
}

impl Window {
    fn new(ctx: &egui::Context, about: bool) -> Self {
        let icons = install_fonts(ctx);
        install_style(ctx);
        let loaded = Settings::load();
        let error = loaded.as_ref().err().copied();
        let values = loaded.unwrap_or_default();
        let (sender, events) = channel();
        let page = std::env::var("MICMUTE_UI_PAGE").ok().and_then(|p| p.parse().ok());
        let window = Self {
            t: Translator::new(&values.language, &system::locale()),
            invalid: error.is_some(),
            page: page.unwrap_or(0).min(PAGES.len() - 1),
            apps: values.applications.iter().map(|a| Found { app: a.clone(), active: false }).collect(),
            values,
            state: None,
            next_status: Instant::now(),
            capturing: None,
            choosing: false,
            notice: error,
            about,
            adding: false,
            add: App { value: String::new(), name: String::new() },
            icons,
            events,
            sender,
            snapshot: std::env::var("MICMUTE_UI_SNAPSHOT").ok().map(|path| (path, 0)),
        };
        window.refresh(ctx);
        window
    }

    fn background(&self, ctx: &egui::Context, work: impl FnOnce() -> Option<Event> + Send + 'static) {
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(event) = work() {
                let _ = sender.send(event);
                ctx.request_repaint();
            }
        });
    }

    fn refresh(&self, ctx: &egui::Context) {
        let saved = self.values.applications.clone();
        self.background(ctx, move || {
            Some(Event::Apps(discover(&saved).map_err(|_| "audio_unavailable")))
        });
    }

    fn receive(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Apps(Ok(apps)) => self.apps = apps,
                Event::Apps(Err(error)) | Event::Failed(error) => self.notice = Some(error),
                Event::Status(state) => self.state = state,
                Event::Chosen(opening, path) => {
                    self.choosing = false;
                    if let Some(path) = path {
                        *self.sound(opening) = path;
                    }
                }
                Event::Captured(result) => {
                    self.capturing = None;
                    match result {
                        Ok(Some(keys)) => self.values.shortcut = keys,
                        Ok(None) => {}
                        Err(error) => self.notice = Some(error),
                    }
                }
            }
        }
    }

    fn sound(&mut self, opening: bool) -> &mut String {
        if opening { &mut self.values.sound_open } else { &mut self.values.sound_close }
    }

    fn save(&mut self, ctx: &egui::Context) {
        let result = self.values.clone().save().and_then(|values| {
            system::autostart(values.autostart)?;
            Ok(values)
        });
        match result {
            Ok(values) => {
                self.t = Translator::new(&values.language, &system::locale());
                let ready = values.ready();
                self.values = values;
                self.notice = Some("saved");
                self.background(ctx, move || {
                    let sent = tray::ensure()
                        && tray::send(Request::Reload)
                        && (!ready || tray::send(Request::Start));
                    (!sent).then_some(Event::Failed("error"))
                });
            }
            Err(error) => self.notice = Some(error),
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let running = self.state.is_some_and(|state| state != State::Stopped);
        let key = if self.capturing.is_some() {
            "capture"
        } else if !self.values.ready() {
            "setup"
        } else {
            self.state.unwrap_or(State::Stopped).key()
        };
        let color = match self.state {
            _ if !self.values.ready() => Color32::from_rgb(0xD9, 0x8E, 0x04),
            Some(State::Open) => Color32::from_rgb(0x1F, 0xA9, 0x71),
            Some(State::Muted | State::Capture) => Color32::from_rgb(0xE0, 0x52, 0x52),
            Some(State::AudioUnavailable) => Color32::from_rgb(0xD9, 0x8E, 0x04),
            _ => Color32::GRAY,
        };
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 6.0_f32, color);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = self.t.t(if running { "stop" } else { "start" });
                    let enabled = running || self.values.ready();
                    if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
                        let request = if running { Request::Stop } else { Request::Start };
                        self.background(ui.ctx(), move || {
                            let sent = tray::ensure() && tray::send(request);
                            (!sent).then_some(Event::Failed("error"))
                        });
                        self.next_status = Instant::now() + Duration::from_millis(150);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(bold(self.t.t(key), 15.0)).wrap());
                    });
                });
            });
        });
    }

    fn applications(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.label(bold(self.t.t("scope"), 14.5));
            ui.horizontal_wrapped(|ui| {
                for (scope, key) in [(Scope::All, "scope_all"), (Scope::Selected, "mode_applications")] {
                    ui.radio_value(&mut self.values.scope, scope, self.t.t(key));
                }
            });
            let all = self.values.scope == Scope::All;
            ui.weak(self.t.t(if all { "scope_all_note" } else { "apps_note" }));
        });
        if self.values.scope == Scope::All {
            return;
        }
        ui.horizontal(|ui| {
            if ui.button(self.t.t("refresh")).clicked() {
                self.refresh(ui.ctx());
            }
            if ui.button(self.t.t("add_app")).clicked() {
                self.adding = !self.adding;
            }
        });
        if self.adding {
            self.add_form(ui);
        }
        if self.apps.is_empty() {
            ui.label(self.t.t("no_apps"));
        } else {
            card(ui, |ui| {
                for (index, found) in self.apps.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    let selected = &mut self.values.applications;
                    let mut on = selected.iter().any(|a| a.is(&found.app.value));
                    let state = if found.active { "active_stream" } else { "waiting_stream" };
                    if ui.checkbox(&mut on, bold(&found.app.name, 14.5)).changed() {
                        selected.retain(|a| !a.is(&found.app.value));
                        if on {
                            selected.push(found.app.clone());
                        }
                    }
                    ui.add_space(-8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.small(format!("{} · {}", found.app.value, self.t.t(state)));
                    });
                }
            });
        }
        ui.weak(self.t.t("browser_note"));
    }

    fn add_form(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            for (key, value) in
                [("app_name", &mut self.add.name), ("app_binary", &mut self.add.value)]
            {
                let label = ui.label(self.t.t(key));
                ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY).margin(8))
                    .labelled_by(label.id);
            }
            ui.weak(self.t.t("binary_hint"));
            let app = App {
                name: self.add.name.trim().to_owned(),
                value: self.add.value.trim().to_owned(),
            };
            let complete = !app.name.is_empty() && !app.value.is_empty();
            if ui.add_enabled(complete, egui::Button::new(self.t.t("add_app"))).clicked() {
                if !self.values.applications.iter().any(|a| a.is(&app.value)) {
                    self.values.applications.push(app.clone());
                }
                if !self.apps.iter().any(|f| f.app.is(&app.value)) {
                    self.apps.insert(0, Found { app, active: false });
                }
                self.adding = false;
                self.add = App { value: String::new(), name: String::new() };
            }
        });
    }

    fn shortcut(&mut self, ui: &mut egui::Ui) {
        let toggle = self.values.activation == Activation::Toggle;
        card(ui, |ui| {
            ui.label(bold(self.t.t("activation_mode"), 14.5));
            for (mode, key) in
                [(Activation::Hold, "activation_hold"), (Activation::Toggle, "activation_toggle")]
            {
                ui.radio_value(&mut self.values.activation, mode, self.t.t(key));
            }
            ui.weak(self.t.t(if toggle { "toggle_note" } else { "shortcut_note" }));
        });
        card(ui, |ui| {
            ui.label(bold(self.t.t("shortcut"), 14.5));
            let label = if self.values.ready() {
                input::label(&self.values.shortcut)
            } else {
                self.t.t("not_set").to_owned()
            };
            row(ui, &label, |ui| {
                if let Some(cancel) = &self.capturing {
                    if ui.button(self.t.t("cancel")).clicked() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                } else if ui.button(self.t.t("record")).clicked() {
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.capturing = Some(cancel.clone());
                    self.notice = None;
                    self.background(ui.ctx(), move || {
                        let mut next = Instant::now();
                        // Keeps the engine from acting on the keys being recorded.
                        let keep_alive = || {
                            if Instant::now() >= next {
                                next = Instant::now() + Duration::from_millis(300);
                                tray::send(Request::Capturing);
                            }
                        };
                        Some(Event::Captured(input::capture(&cancel, keep_alive)))
                    });
                }
            });
            if self.capturing.is_some() {
                ui.label(self.t.t("capture_hint"));
            }
        });
        ui.weak(self.t.t("admin_note"));
    }

    fn delay(&mut self, ui: &mut egui::Ui) {
        if self.values.activation == Activation::Toggle {
            ui.label(self.t.t("delay_hold_only"));
            return;
        }
        card(ui, |ui| {
            ui.label(bold(self.t.t("delay"), 14.5));
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0_f32).max(100.0);
            let suffix = format!(" {}", self.t.t("ms"));
            ui.add(
                egui::Slider::new(&mut self.values.close_delay_ms, 0..=5000)
                    .step_by(10.0)
                    .suffix(suffix),
            );
            ui.weak(self.t.t("delay_note"));
        });
    }

    fn sounds(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            let name = self.t.t("sound_enabled").to_owned();
            row(ui, &name, |ui| switch(ui, &mut self.values.sound_enabled, &name));
            ui.label(self.t.t("volume"));
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0_f32).max(100.0);
            let mut volume = (self.values.volume * 100.0).round();
            if ui.add(egui::Slider::new(&mut volume, 0.0..=100.0_f32).fixed_decimals(0).suffix("%")).changed() {
                self.values.volume = volume / 100.0;
            }
        });
        for opening in [true, false] {
            card(ui, |ui| {
                ui.label(bold(self.t.t(if opening { "sound_open" } else { "sound_close" }), 14.5));
                let hint = self.t.t("builtin_sound").to_owned();
                ui.add(
                    egui::TextEdit::singleline(self.sound(opening))
                        .hint_text(hint)
                        .desired_width(f32::INFINITY)
                        .margin(8),
                );
                ui.horizontal(|ui| {
                    let choose = egui::Button::new(self.t.t("choose"));
                    if ui.add_enabled(!self.choosing, choose).clicked() {
                        self.choosing = true;
                        let title = self.t.t("choose_sound").to_owned();
                        let filter = self.t.t("audio_files").to_owned();
                        self.background(ui.ctx(), move || {
                            let file = rfd::FileDialog::new()
                                .set_title(title)
                                .add_filter(filter, &["wav", "mp3", "ogg", "oga", "flac"])
                                .pick_file();
                            let path = file.map(|p| p.to_string_lossy().into_owned());
                            Some(Event::Chosen(opening, path))
                        });
                    }
                    if ui.button(self.t.t("test")).clicked() {
                        let values = self.values.clone();
                        self.background(ui.ctx(), move || {
                            sound::play(&values, opening).err().map(Event::Failed)
                        });
                    }
                });
            });
        }
        if ui.button(self.t.t("defaults")).clicked() {
            self.values.sound_open.clear();
            self.values.sound_close.clear();
        }
    }

    fn language(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            let automatic = self.t.t("automatic").to_owned();
            let name = |code: &str, name: &'static str| {
                if code == "auto" { automatic.clone() } else { name.to_owned() }
            };
            let current = LANGUAGES.iter().find(|(code, _)| *code == self.values.language);
            let current = current.map(|(code, text)| name(code, text)).unwrap_or_default();
            let label = self.t.t("language").to_owned();
            row(ui, &label, |ui| {
                egui::ComboBox::from_id_salt("language")
                    .selected_text(current)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for (code, text) in LANGUAGES {
                            let value = &mut self.values.language;
                            ui.selectable_value(value, code.to_owned(), name(code, text));
                        }
                    });
            });
            ui.separator();
            let label = self.t.t("autostart").to_owned();
            row(ui, &label, |ui| switch(ui, &mut self.values.autostart, &label));
        });
        ui.weak(self.t.t("restore_note"));
        if ui.button(self.t.t("about")).clicked() {
            self.about = true;
        }
    }

    fn about(&mut self, ctx: &egui::Context) {
        let response = egui::Modal::new("about".into()).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(bold(&format!("{TITLE} {}", env!("CARGO_PKG_VERSION")), 18.0));
            ui.label(format!("{} evil-ermine", self.t.t("developed_by")));
            ui.label("GPL-3.0-or-later");
            ui.label("Based on ptt-mic © 2026 Greg Boggs");
            for (text, url) in [
                ("GitHub: evil-ermine".to_owned(), "https://github.com/evil-ermine"),
                (format!("{}: micmute-for-cosmic", self.t.t("repository")), REPOSITORY),
            ] {
                if ui.link(text).clicked() && !system::open_link(url) {
                    self.notice = Some("open_link_failed");
                }
            }
            ui.button(self.t.t("close")).clicked()
        });
        if response.inner || response.should_close() {
            self.about = false;
        }
    }

    /// Used to check the layout: writes the window to a PNG file and closes it.
    fn take_snapshot(&mut self, ctx: &egui::Context) {
        let Some((path, frames)) = &mut self.snapshot else {
            return;
        };
        *frames += 1;
        if *frames == 60 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let image = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [width, height] = image.size.map(|side| side as u32);
            if let Ok(file) = std::fs::File::create(path) {
                let mut encoder = png::Encoder::new(file, width, height);
                encoder.set_color(png::ColorType::Rgba);
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Ok(mut writer) = encoder.write_header() {
                    let _ = writer.write_image_data(&bytes);
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        self.take_snapshot(ctx);
        if Instant::now() >= self.next_status {
            self.next_status = Instant::now() + Duration::from_millis(300);
            self.background(ctx, || Some(Event::Status(tray::query())));
        }
        ctx.request_repaint_after(Duration::from_millis(300));

        egui::SidePanel::left("pages")
            .exact_width(200.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(12))
            .show(ctx, |ui| {
                ui.add_space(4.0);
                for (index, (key, icon)) in PAGES.iter().enumerate() {
                    let selected = self.page == index;
                    let mut text = egui::text::LayoutJob::default();
                    let color = if selected {
                        ui.visuals().selection.stroke.color
                    } else {
                        ui.visuals().text_color()
                    };
                    if self.icons {
                        let font = FontId::new(16.0, FontFamily::Name("icons".into()));
                        text.append(icon, 0.0, egui::TextFormat {
                            valign: Align::Center,
                            ..egui::TextFormat::simple(font, color)
                        });
                    }
                    let font = FontId::proportional(14.5);
                    let gap = if self.icons { 12.0 } else { 0.0 };
                    text.append(self.t.t(key), gap, egui::TextFormat {
                        valign: Align::Center,
                        ..egui::TextFormat::simple(font, color)
                    });
                    let button = egui::Button::selectable(selected, text)
                        .right_text("")
                        .min_size(vec2(ui.available_width(), 36.0_f32));
                    if ui.add(button).clicked() {
                        self.page = index;
                    }
                }
            });

        egui::TopBottomPanel::bottom("actions")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(14))
            .show(ctx, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let save = primary(ui, self.t.t("save"));
                    let enabled = !self.invalid && self.capturing.is_none();
                    if ui.add_enabled(enabled, save).clicked() {
                        self.save(ctx);
                    }
                    if ui.button(self.t.t("cancel")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if let Some(notice) = self.notice {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(self.t.t(notice)).wrap());
                        });
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(14))
            .show(ctx, |ui| {
                self.header(ui);
                egui::ScrollArea::vertical().id_salt(self.page).auto_shrink(false).show(ui, |ui| {
                    match self.page {
                        0 => self.applications(ui),
                        1 => self.shortcut(ui),
                        2 => self.delay(ui),
                        3 => self.sounds(ui),
                        _ => self.language(ui),
                    }
                });
            });
        if self.about {
            self.about(ctx);
        }
    }

    fn on_exit(&mut self) {
        if let Some(cancel) = &self.capturing {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

pub fn run(about: bool) -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app.png"));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([860.0, 640.0])
        .with_min_inner_size([680.0, 480.0]);
    if let Ok(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native(
        "MicMute",
        options,
        Box::new(move |context| Ok(Box::new(Window::new(&context.egui_ctx, about)))),
    )
}
