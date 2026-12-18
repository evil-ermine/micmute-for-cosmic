// SPDX-License-Identifier: GPL-3.0-or-later
use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{self, Length, Size};
use cosmic::prelude::*;
use cosmic::widget::{self, button, nav_bar, settings};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn request(payload: Value) -> Result<Value, String> {
    let launcher = std::env::var_os("MICMUTE_LAUNCHER")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .unwrap()
                .with_file_name("launcher.py")
        });
    let mut child = Command::new("/usr/bin/python3")
        .arg(launcher)
        .arg("--ui-request")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "service_failed".to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .map_err(|_| "service_failed".to_string())?;
    let output = child
        .wait_with_output()
        .map_err(|_| "service_failed".to_string())?;
    let data: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "service_failed".to_string())?;
    if data["ok"].as_bool() == Some(true) {
        Ok(data)
    } else {
        Err(data["error"]
            .as_str()
            .unwrap_or("service_failed")
            .to_owned())
    }
}

#[derive(Clone, Debug)]
struct Flags {
    seed: Value,
    action: String,
}
impl cosmic::app::CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;
    fn action(&self) -> Option<&String> {
        Some(&self.action)
    }
}

#[derive(Clone, Debug)]
enum Message {
    Tick,
    Done(String, Result<Value, String>),
    SelectApp(usize, bool),
    Refresh,
    Capture,
    CancelCapture,
    Delay(f32),
    Volume(f32),
    Sounds(bool),
    AutoStart(bool),
    Language(usize),
    Activation(usize),
    SoundPath(bool, String),
    Choose(bool),
    Chosen(bool, Option<String>),
    Test(bool),
    DefaultSounds,
    Save,
    Cancel,
    Toggle,
    Dismiss,
    About,
    OpenLink(&'static str),
    Screenshot(iced::window::Screenshot),
    Add,
    AddName(String),
    AddBinary(String),
    AcceptAdd,
}

struct App {
    core: Core,
    nav: nav_bar::Model,
    page: usize,
    values: Value,
    catalog: HashMap<String, String>,
    apps: Vec<Value>,
    language_labels: Vec<String>,
    shortcut_label: String,
    state: String,
    active: bool,
    error: Option<String>,
    about: bool,
    capturing: Option<String>,
    busy: bool,
    polling: bool,
    adding: bool,
    add_name: String,
    add_binary: String,
    snapshot_done: bool,
    invalid: bool,
}

impl App {
    fn t(&self, key: &str) -> String {
        self.catalog
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }
    fn flag(&self, key: &str) -> bool {
        self.values[key].as_bool().unwrap_or(false)
    }
    fn text_value(&self, key: &str) -> &str {
        self.values[key].as_str().unwrap_or("")
    }
    fn make_nav(&mut self) {
        let mut model = nav_bar::Model::default();
        for (i, (key, icon)) in [
            ("applications", "application-default-symbolic"),
            (
                "shortcut",
                "preferences-desktop-keyboard-shortcuts-symbolic",
            ),
            ("delay", "preferences-system-time-symbolic"),
            ("sound", "audio-volume-high-symbolic"),
            ("language", "preferences-desktop-locale-symbolic"),
        ]
        .iter()
        .enumerate()
        {
            model
                .insert()
                .text(self.t(key))
                .icon(widget::icon::from_name(*icon))
                .data(i);
        }
        model.activate_position(self.page as u16);
        self.nav = model;
        self.language_labels = vec![
            self.t("automatic"),
            "Português (Brasil)".into(),
            "English".into(),
            "Español".into(),
            "Français".into(),
            "Deutsch".into(),
            "Русский".into(),
        ];
    }
    fn apply_snapshot(&mut self, data: &Value) {
        self.values = data["values"].clone();
        self.invalid = data["config_error"].as_str().is_some();
        if self.invalid {
            self.error = Some("config_invalid".into());
        }
        self.catalog = serde_json::from_value(data["catalog"].clone()).unwrap_or_default();
        self.shortcut_label = data["label"].as_str().unwrap_or("").to_owned();
        self.apply_status(data);
        self.make_nav();
    }
    fn apply_status(&mut self, data: &Value) {
        self.active = data["active"].as_bool().unwrap_or(false);
        self.state = if self.values["shortcut"]
            .as_array()
            .is_none_or(|a| a.is_empty())
        {
            "setup".into()
        } else {
            data["status"]["error"]
                .as_str()
                .or(data["status"]["state"].as_str())
                .unwrap_or("stopped")
                .into()
        };
    }
    fn task(kind: &str, payload: Value) -> Task<Message> {
        let kind = kind.to_owned();
        cosmic::task::future(async move {
            let result = tokio::task::spawn_blocking(move || request(payload))
                .await
                .unwrap_or_else(|_| Err("service_failed".into()));
            Message::Done(kind, result)
        })
    }
    fn cancel_capture(&mut self) {
        if let Some(token) = self.capturing.take() {
            let _ = request(json!({"op":"cancel_capture","token":token}));
        }
    }
    fn selected(&self, app: &Value) -> bool {
        self.values["applications"].as_array().is_some_and(|apps| {
            apps.iter()
                .any(|a| a["kind"] == app["kind"] && a["value"] == app["value"])
        })
    }
    fn content(&self) -> Element<'_, Message> {
        let mut column = widget::column::with_capacity(12)
            .spacing(20)
            .width(Length::Fill);
        match self.page {
            0 => {
                column = column.push(widget::text::body(self.t("apps_note"))).push(
                    widget::row::with_capacity(4)
                        .spacing(8)
                        .push(button::standard(self.t("refresh")).on_press(Message::Refresh))
                        .push(button::standard(self.t("add_app")).on_press(Message::Add)),
                );
                let mut section = settings::section().title(self.t("mode_applications"));
                for (i, app) in self.apps.iter().enumerate() {
                    let name = app["name"].as_str().unwrap_or("Application").to_owned();
                    let state = self.t(if app["active"].as_bool() == Some(true) {
                        "active_stream"
                    } else {
                        "waiting_stream"
                    });
                    section = section.add(
                        settings::item::builder(name)
                            .description(state)
                            .checkbox(self.selected(app), move |selected| {
                                Message::SelectApp(i, selected)
                            }),
                    );
                }
                column = column
                    .push(section)
                    .push(widget::text::caption(self.t("browser_note")));
                if self.apps.is_empty() {
                    column = column.push(widget::text::body(self.t("no_apps")));
                }
                if self.adding {
                    column = column.push(
                        settings::section()
                            .title(self.t("add_app"))
                            .add(
                                widget::text_input(self.t("app_name"), &self.add_name)
                                    .on_input(Message::AddName),
                            )
                            .add(
                                widget::text_input(self.t("app_binary"), &self.add_binary)
                                    .on_input(Message::AddBinary),
                            )
                            .add(widget::text::caption(self.t("binary_hint")))
                            .add(button::suggested(self.t("save")).on_press(Message::AcceptAdd)),
                    );
                }
            }
            1 => {
                let activations = vec![self.t("activation_hold"), self.t("activation_toggle")];
                column = column.push(settings::section().title(self.t("activation_mode")).add(
                    widget::dropdown(
                        activations,
                        Some(if self.values["activation"] == "toggle" {
                            1
                        } else {
                            0
                        }),
                        Message::Activation,
                    ),
                ));
                column = column.push(
                    settings::section()
                        .title(self.t("shortcut"))
                        .add(settings::item(
                            self.shortcut_label.clone().if_empty(self.t("not_set")),
                            button::standard(self.t("record")).on_press_maybe(
                                if self.capturing.is_none() {
                                    Some(Message::Capture)
                                } else {
                                    None
                                },
                            ),
                        ))
                        .add(widget::text::body(self.t(
                            if self.values["activation"] == "toggle" {
                                "toggle_note"
                            } else {
                                "shortcut_note"
                            },
                        ))),
                );
                if self.capturing.is_some() {
                    column = column
                        .push(widget::text::body(self.t("capture_hint")))
                        .push(
                            button::destructive(self.t("cancel")).on_press(Message::CancelCapture),
                        );
                }
                if self.state == "permissions" {
                    column = column.push(widget::text::body(self.t("permission_help")));
                }
            }
            2 => {
                if self.values["activation"] == "toggle" {
                    return widget::text::body(self.t("delay_hold_only")).into();
                }
                let delay = self.values["close_delay_ms"].as_u64().unwrap_or(0) as f32;
                column = column.push(widget::text::body(self.t("delay_note"))).push(
                    settings::section().title(self.t("delay")).add(
                        widget::row::with_capacity(4)
                            .spacing(20)
                            .align_y(iced::Alignment::Center)
                            .push(
                                widget::slider(0.0..=5000.0, delay, Message::Delay).step(10.0_f32),
                            )
                            .push(widget::text::body(format!(
                                "{} {}",
                                delay as u32,
                                self.t("ms")
                            ))),
                    ),
                );
            }
            3 => {
                let volume = self.values["volume"].as_f64().unwrap_or(0.4) as f32 * 100.;
                column = column
                    .push(
                        settings::section()
                            .title(self.t("sound"))
                            .add(
                                settings::item::builder(self.t("sound_enabled"))
                                    .toggler(self.flag("sound_enabled"), Message::Sounds),
                            )
                            .add(settings::item(
                                self.t("volume"),
                                widget::text::body(format!("{}%", volume as u32)),
                            )),
                    )
                    .push(widget::slider(0.0..=100.0, volume, Message::Volume).step(1.0_f32));
                for opening in [true, false] {
                    let key = if opening { "sound_open" } else { "sound_close" };
                    column = column.push(
                        settings::section()
                            .title(self.t(key))
                            .add(
                                widget::text_input("", self.text_value(key))
                                    .on_input(move |v| Message::SoundPath(opening, v)),
                            )
                            .add(
                                widget::row::with_capacity(4)
                                    .spacing(8)
                                    .push(
                                        button::standard(self.t("choose"))
                                            .on_press(Message::Choose(opening)),
                                    )
                                    .push(
                                        button::standard(self.t("test"))
                                            .on_press(Message::Test(opening)),
                                    ),
                            ),
                    );
                }
                column = column
                    .push(button::standard(self.t("defaults")).on_press(Message::DefaultSounds));
            }
            _ => {
                let languages = ["auto", "pt_BR", "en", "es", "fr", "de", "ru"];
                let selected = languages
                    .iter()
                    .position(|l| *l == self.text_value("language"));
                column = column
                    .push(
                        settings::section()
                            .title(self.t("language"))
                            .add(settings::item(
                                self.t("language"),
                                widget::dropdown(
                                    &self.language_labels,
                                    selected,
                                    Message::Language,
                                ),
                            ))
                            .add(
                                settings::item::builder(self.t("autostart"))
                                    .toggler(self.flag("autostart"), Message::AutoStart),
                            ),
                    )
                    .push(widget::text::caption(self.t("restore_note")))
                    .push(button::standard(self.t("about")).on_press(Message::About));
            }
        }
        column.into()
    }
}
trait IfEmpty {
    fn if_empty(self, other: String) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, other: String) -> String {
        if self.is_empty() { other } else { self }
    }
}

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = "org.micmuteforcosmic.MicMute";
    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }
    fn init(core: Core, flags: Flags) -> (Self, Task<Message>) {
        let id = core.main_window_id().unwrap();
        let mut app = Self {
            core,
            nav: nav_bar::Model::default(),
            page: 0,
            values: Value::Null,
            catalog: HashMap::new(),
            apps: vec![],
            language_labels: vec![],
            shortcut_label: String::new(),
            state: "setup".into(),
            active: false,
            error: None,
            about: flags.action == "about",
            capturing: None,
            busy: false,
            polling: false,
            adding: false,
            add_name: String::new(),
            add_binary: String::new(),
            snapshot_done: false,
            invalid: false,
        };
        app.apply_snapshot(&flags.seed);
        if let Ok(page) = std::env::var("MICMUTE_UI_PAGE") {
            app.page = page.parse::<usize>().unwrap_or(0).min(4);
            app.make_nav();
        }
        if std::env::var_os("MICMUTE_UI_AUDIT").is_some() {
            let theme = cosmic::theme::system_preference();
            eprintln!(
                "COSMIC native UI: frosted_windows={}, background_alpha={}",
                theme.cosmic().frosted_windows,
                theme.cosmic().background(true).base.alpha
            );
        }
        app.set_header_title("MicMute for COSMIC".into());
        let title = app.set_window_title("MicMute for COSMIC".into(), id);
        let apps = Self::task(
            "apps",
            json!({"op":"apps","applications":app.values["applications"]}),
        );
        let extra = if flags.action == "test-open" || flags.action == "test-close" {
            Self::task(
                "test",
                json!({"op":"test","which":if flags.action=="test-open"{"open"}else{"close"},"values":app.values}),
            )
        } else {
            Task::none()
        };
        (app, Task::batch([title, apps, extra]))
    }
    fn nav_model(&self) -> Option<&nav_bar::Model> {
        Some(&self.nav)
    }
    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Message> {
        self.nav.activate(id);
        self.page = *self.nav.active_data::<usize>().unwrap_or(&0);
        Task::none()
    }
    fn subscription(&self) -> iced::Subscription<Message> {
        iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)
    }
    fn on_app_exit(&mut self) -> Option<Message> {
        self.cancel_capture();
        None
    }
    fn on_escape(&mut self) -> Task<Message> {
        self.cancel_capture();
        Task::none()
    }
    fn dbus_activation(&mut self, msg: cosmic::dbus_activation::Message) -> Task<Message> {
        if let cosmic::dbus_activation::Details::ActivateAction { action, .. } = msg.msg {
            if action == "about" {
                return self.update(Message::About);
            }
            if action == "test-open" || action == "test-close" {
                return self.update(Message::Test(action == "test-open"));
            }
            if action == "quit" {
                return self.update(Message::Cancel);
            }
        }
        iced::window::gain_focus(self.core.main_window_id().unwrap())
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                if !self.snapshot_done && std::env::var_os("MICMUTE_UI_SNAPSHOT").is_some() {
                    self.snapshot_done = true;
                    return iced::window::screenshot(self.core.main_window_id().unwrap())
                        .map(|s| cosmic::Action::App(Message::Screenshot(s)));
                }
                if !self.polling {
                    self.polling = true;
                    return Self::task("status", json!({"op":"status"}));
                }
            }
            Message::Screenshot(s) => {
                if let Ok(path) = std::env::var("MICMUTE_UI_SNAPSHOT") {
                    if let Ok(file) = std::fs::File::create(path) {
                        let mut encoder = png::Encoder::new(file, s.size.width, s.size.height);
                        encoder.set_color(png::ColorType::Rgba);
                        encoder.set_depth(png::BitDepth::Eight);
                        if let Ok(mut writer) = encoder.write_header() {
                            let _ = writer.write_image_data(&s.rgba);
                        }
                    }
                }
                if std::env::var_os("MICMUTE_UI_SNAPSHOT_EXIT").is_some() {
                    return iced::window::close(self.core.main_window_id().unwrap());
                }
            }
            Message::Done(kind, result) => {
                let kind = if let Some(token) = kind.strip_prefix("capture:") {
                    if self.capturing.as_deref() != Some(token) {
                        return Task::none();
                    }
                    "capture".to_owned()
                } else {
                    kind
                };
                if kind == "status" {
                    self.polling = false;
                } else if kind == "save" {
                    self.busy = false;
                }
                match result {
                    Err(error) => {
                        if kind != "status" {
                            self.error = Some(error);
                        }
                        if kind == "capture" {
                            self.capturing = None;
                        }
                    }
                    Ok(data) => match kind.as_str() {
                        "apps" => {
                            self.apps = data["apps"].as_array().cloned().unwrap_or_default();
                        }
                        "status" | "toggle" => self.apply_status(&data),
                        "save" => {
                            self.apply_snapshot(&data);
                            self.error = Some("saved".into());
                        }
                        "capture" => {
                            if self.capturing.take().is_some() && data["cancelled"] != true {
                                self.values["shortcut"] = data["shortcut"].clone();
                                self.shortcut_label = data["label"].as_str().unwrap_or("").into();
                            }
                        }
                        _ => {}
                    },
                }
            }
            Message::Refresh => {
                return Self::task(
                    "apps",
                    json!({"op":"apps","applications":self.values["applications"]}),
                );
            }
            Message::SelectApp(i, selected) => {
                if let Some(app) = self.apps.get(i) {
                    let mut apps = self.values["applications"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    apps.retain(|a| a["kind"] != app["kind"] || a["value"] != app["value"]);
                    if selected {
                        apps.push(
                            json!({"kind":app["kind"],"value":app["value"],"name":app["name"]}),
                        );
                    }
                    self.values["applications"] = json!(apps);
                }
            }
            Message::Capture => {
                let token = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
                    .to_string();
                self.capturing = Some(token.clone());
                self.error = None;
                return Self::task(
                    &format!("capture:{token}"),
                    json!({"op":"capture","token":token}),
                );
            }
            Message::CancelCapture => self.cancel_capture(),
            Message::Delay(v) => self.values["close_delay_ms"] = json!(v.round() as u32),
            Message::Volume(v) => self.values["volume"] = json!(f64::from(v) / 100.),
            Message::Sounds(v) => self.values["sound_enabled"] = json!(v),
            Message::AutoStart(v) => self.values["autostart"] = json!(v),
            Message::Activation(i) => {
                self.values["activation"] = json!(if i == 0 { "hold" } else { "toggle" });
            }
            Message::Language(i) => {
                if let Some(lang) = ["auto", "pt_BR", "en", "es", "fr", "de", "ru"].get(i) {
                    self.values["language"] = json!(lang);
                }
            }
            Message::SoundPath(opening, v) => {
                self.values[if opening { "sound_open" } else { "sound_close" }] = json!(v)
            }
            Message::Choose(opening) => {
                let title = self.t("choose_sound");
                let name = self.t("audio_files");
                return cosmic::task::future(async move {
                    let filter = cosmic::dialog::file_chooser::FileFilter::new(&name)
                        .glob("*.wav")
                        .glob("*.oga")
                        .glob("*.ogg")
                        .glob("*.flac")
                        .glob("*.mp3");
                    let result = cosmic::dialog::file_chooser::open::Dialog::new()
                        .title(title)
                        .filter(filter)
                        .open_file()
                        .await;
                    Message::Chosen(
                        opening,
                        result
                            .ok()
                            .and_then(|r| r.url().to_file_path().ok())
                            .map(|p| p.to_string_lossy().into_owned()),
                    )
                });
            }
            Message::Chosen(opening, Some(path)) => {
                self.values[if opening { "sound_open" } else { "sound_close" }] = json!(path)
            }
            Message::Chosen(_, None) => {}
            Message::Test(opening) => {
                return Self::task(
                    "test",
                    json!({"op":"test","which":if opening{"open"}else{"close"},"values":self.values}),
                );
            }
            Message::DefaultSounds => {
                self.values["sound_open"] =
                    json!("/usr/share/sounds/freedesktop/stereo/device-added.oga");
                self.values["sound_close"] =
                    json!("/usr/share/sounds/freedesktop/stereo/device-removed.oga");
            }
            Message::Save => {
                if !self.busy && !self.invalid && self.capturing.is_none() {
                    self.busy = true;
                    return Self::task("save", json!({"op":"save","values":self.values}));
                }
            }
            Message::Toggle => return Self::task("toggle", json!({"op":"toggle"})),
            Message::Cancel => {
                self.cancel_capture();
                return iced::window::close(self.core.main_window_id().unwrap());
            }
            Message::Dismiss => {
                self.error = None;
                self.about = false;
            }
            Message::About => self.about = true,
            Message::OpenLink(url) => {
                return cosmic::task::future(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        Command::new("xdg-open")
                            .arg(url)
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status()
                    })
                    .await;
                    let opened = matches!(result, Ok(Ok(status)) if status.success());
                    Message::Done("link".into(), if opened {
                        Ok(json!({}))
                    } else {
                        Err("open_link_failed".into())
                    })
                });
            }
            Message::Add => self.adding = !self.adding,
            Message::AddName(v) => self.add_name = v,
            Message::AddBinary(v) => self.add_binary = v,
            Message::AcceptAdd => {
                if !self.add_name.trim().is_empty() && !self.add_binary.trim().is_empty() {
                    let app = json!({"kind":"binary","value":self.add_binary.trim(),"name":self.add_name.trim()});
                    if !self.selected(&app) {
                        self.values["applications"]
                            .as_array_mut()
                            .unwrap()
                            .push(app.clone());
                        self.apps.push(app);
                    }
                    self.adding = false;
                    self.add_name.clear();
                    self.add_binary.clear();
                }
            }
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();
        let status = if self.capturing.is_some() {
            self.t("capture")
        } else {
            self.t(&self.state)
        };
        let toggle = button::standard(self.t(if self.active { "stop" } else { "start" }))
            .on_press_maybe(if !self.state.starts_with("setup") || self.active {
                Some(Message::Toggle)
            } else {
                None
            });
        let mut page = widget::column::with_capacity(12)
            .spacing(spacing.space_m)
            .push(widget::text::body(status))
            .push(
                widget::row::with_capacity(2)
                    .push(cosmic::iced::widget::space::horizontal())
                    .push(toggle),
            );
        if self.about {
            let credits = format!(
                "MicMute for COSMIC {}\n{} evil-ermine\nGPL-3.0-or-later\nBased on ptt-mic © 2026 Greg Boggs",
                env!("CARGO_PKG_VERSION"),
                self.t("developed_by")
            );
            page = page.push(
                settings::section()
                    .title(self.t("about"))
                    .add(widget::text::body(credits))
                    .add(button::link("GitHub: evil-ermine")
                        .trailing_icon(true)
                        .on_press(Message::OpenLink("https://github.com/evil-ermine")))
                    .add(button::link(format!("{}: micmute-for-cosmic", self.t("repository")))
                        .trailing_icon(true)
                        .on_press(Message::OpenLink("https://github.com/evil-ermine/micmute-for-cosmic")))
                    .add(button::standard(self.t("close")).on_press(Message::Dismiss)),
            );
        }
        if let Some(error) = &self.error {
            let mut section = settings::section().add(widget::text::body(self.t(error)));
            if error == "capture_failed" {
                section = section
                    .add(widget::text::body(self.t("permission_help")))
                    .add(widget::text::body("sudo usermod -aG input \"$USER\""));
            }
            page = page
                .push(section.add(button::standard(self.t("close")).on_press(Message::Dismiss)));
        }
        page = page
            .push(widget::scrollable(self.content()).height(Length::Fill))
            .push(
                widget::row::with_capacity(4)
                    .spacing(12)
                    .push(cosmic::iced::widget::space::horizontal())
                    .push(button::standard(self.t("cancel")).on_press(Message::Cancel))
                    .push(button::suggested(self.t("save")).on_press_maybe(
                        if !self.busy && !self.invalid && self.capturing.is_none() {
                            Some(Message::Save)
                        } else {
                            None
                        },
                    )),
            );
        widget::container(page)
            .padding(spacing.space_m)
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }
}

fn main() -> cosmic::iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let action = if args.iter().any(|a| a == "--about") {
        "about"
    } else if let Some(index) = args.iter().position(|a| a == "--test-sound") {
        if args.get(index + 1).is_some_and(|a| a == "close") {
            "test-close"
        } else {
            "test-open"
        }
    } else {
        "settings"
    };
    let seed = request(json!({"op":"snapshot"})).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1)
    });
    cosmic::app::run_single_instance::<App>(
        Settings::default()
            .size(Size::new(920., 680.))
            .transparent(true)
            .is_daemon(false),
        Flags {
            seed,
            action: action.into(),
        },
    )
}
