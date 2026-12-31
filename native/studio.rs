#![windows_subsystem = "windows"]

mod chat;
mod controls;
mod design;
mod pet;
mod reference;

use eframe::egui::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    io::{self, BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const EXTENDED: bool = cfg!(feature = "antigravity");
const TITLE: &str = if EXTENDED {
    "Haru Dual-Agent Studio · Antigravity"
} else {
    "Haru Dual-Agent Studio"
};
const PROBES: usize = if EXTENDED { 3 } else { 2 };
fn modes() -> &'static [usize] {
    if EXTENDED {
        &[0, 1, 2, 5, 3, 4]
    } else {
        &[1, 2, 3, 4]
    }
}
const POLICY: [(&str, &str, &str); 3] = [
    (
        "plan",
        "Chỉ đọc · Lập kế hoạch",
        "Yêu cầu phân tích. Không ghi thay đổi mã nguồn về dự án.",
    ),
    (
        "ask",
        "Hỏi trước khi ghi",
        "Cho xem thay đổi trên bản sao và hỏi trước mỗi lần ghi vào dự án.",
    ),
    (
        "auto",
        "Tự áp dụng",
        "Tự ghi các tệp mã đã sửa khi CLI thành công. Giữ cơ chế an toàn của CLI.",
    ),
];
const BG: Color32 = Color32::from_rgb(14, 15, 25);
const SIDE: Color32 = Color32::from_rgb(21, 22, 34);
const CARD: Color32 = Color32::from_rgb(28, 29, 46);
const LINE: Color32 = Color32::from_rgb(52, 53, 76);
const INK: Color32 = Color32::from_rgb(244, 243, 255);
const MUTED: Color32 = Color32::from_rgb(170, 173, 199);
const LILAC: Color32 = Color32::from_rgb(197, 178, 255);
const PURPLE: Color32 = Color32::from_rgb(118, 86, 233);
const MINT: Color32 = Color32::from_rgb(106, 225, 192);
const GOLD: Color32 = Color32::from_rgb(255, 187, 131);
const BLUE: Color32 = Color32::from_rgb(132, 196, 255);
const DEEP: Color32 = Color32::from_rgb(49, 40, 83);
const MODES: [(&str, &str, &str, &str, Color32); 6] = [
    ("agy", "Antigravity", "Gemini, Claude và GPT", "✦", BLUE),
    ("codex", "Codex", "Viết mã và sửa lỗi", ">_", MINT),
    ("review", "Review", "Rà soát và bàn giao", "✓", GOLD),
    (
        "collaborate",
        "Phối hợp",
        "Codex 1 thực hiện · Codex 2 chỉ đọc và rà soát",
        "∞",
        LILAC,
    ),
    ("local", "Local LLM", "GGUF · Ngoại tuyến", "◈", BLUE),
    (
        "mixed",
        "Anti × Codex",
        "Antigravity thực hiện · Codex 1 rà soát",
        "∞",
        BLUE,
    ),
];

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn SetForegroundWindow(window: isize) -> i32;
    fn IsIconic(window: isize) -> i32;
    fn ShowWindow(window: isize, mode: i32) -> i32;
    fn MessageBoxW(window: isize, text: *const u16, title: *const u16, flags: u32) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Job {
    attachments: Vec<String>,
    mode: String,
    approval: String,
    status: String,
    preview: Option<Preview>,
    id: String,
    session_id: String,
    task: String,
    sections: Vec<(String, String)>,
    step: String,
    timeline: Vec<(u64, String)>,
    elapsed_ms: u64,
    error: String,
}
#[derive(Deserialize, Clone)]
struct Preview {
    id: String,
    text: String,
    count: usize,
}
#[derive(Deserialize)]
struct Quota {
    group: String,
    window: String,
    percent: f32,
    reset: String,
    reset_at: Option<u64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Settings {
    local_approval: String,
    fast: bool,
    mode: String,
    models: HashMap<String, String>,
    effort: String,
    approval: String,
    rounds: u8,
}
#[derive(Deserialize)]
struct Session {
    id: String,
    title: String,
}
#[derive(Deserialize, Default)]
struct State {
    #[serde(default)]
    workspace: design::Workspace,
    #[serde(default)]
    picks: HashMap<String, Vec<String>>,
    #[serde(default)]
    local_models: BTreeMap<String, String>,
    #[serde(default)]
    selected_model: String,
    #[serde(default)]
    thinking_models: Vec<String>,
    #[serde(default)]
    local_thinking: bool,
    #[serde(default)]
    has_llama: bool,
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    chat: chat::Preferences,
    active: String,
    sessions: Vec<Session>,
    messages: Vec<Job>,
    job: Option<Job>,
}
#[derive(Deserialize)]
struct Cli {
    #[serde(default)]
    plan: String,
    #[serde(default)]
    models: BTreeMap<String, String>,
    #[serde(default)]
    reasoning: HashMap<String, controls::Reasoning>,
    #[serde(default)]
    default_model: String,
    #[serde(default)]
    quotas: Vec<Quota>,
    #[serde(default)]
    installed: bool,
    version: String,
    logged_in: Option<bool>,
    hint: String,
}
#[derive(Deserialize)]
struct UpdateStatus {
    message: String,
    #[serde(default)]
    version: String,
}
#[derive(Deserialize)]
struct Reply {
    update: Option<UpdateStatus>,
    reference: Option<reference::Reference>,
    state: Option<State>,
    doctor: Option<HashMap<String, Cli>>,
    error: Option<String>,
    handoff: Option<String>,
}

struct Bridge {
    child: Child,
    input: Option<ChildStdin>,
    replies: mpsc::Receiver<Result<Reply, String>>,
}
impl Bridge {
    fn start(ctx: &Context) -> io::Result<Self> {
        let dir = env::current_exe()?.parent().unwrap().to_owned();
        let folder = if dir.join("app.py").is_file() {
            dir
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .to_owned()
        };
        let python = if folder.join("runtime/python/python.exe").is_file() {
            folder.join("runtime/python/python.exe")
        } else {
            env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|p| p.join(r"Programs\Python\Python311\python.exe"))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| "python.exe".into())
        };
        let mut child = Command::new(python)
            .args(["-I", "-X", "utf8", "-u", "app.py", "--stdio"])
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()?;
        let input = child.stdin.take();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, replies) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            for line in reader.lines() {
                let result = line
                    .map_err(|_| "Lỗi kết nối với lõi CLI.".to_string())
                    .and_then(|s| {
                        serde_json::from_str::<Reply>(&s)
                            .map_err(|_| "Dữ liệu trả về không hợp lệ.".to_string())
                    });
                if tx.send(result).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            if tx
                .send(Err(
                    "Lõi điều phối đã dừng. Kiểm tra Python và mở lại Studio.".into(),
                ))
                .is_ok()
            {
                ctx.request_repaint();
            }
        });
        Ok(Self {
            child,
            input,
            replies,
        })
    }
    fn send(&mut self, data: &Value) -> io::Result<()> {
        let stream = self.input.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        writeln!(stream, "{data}")?;
        stream.flush()
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.input.take();
        if let Err(error) = self.child.wait() {
            eprintln!("Worker: {error}")
        }
    }
}

enum Popup {
    Update,
    Decision(String, Preview),
    Delete(String),
    Report(String),
    Error(String),
    Quit,
}
impl State {
    fn model_label(&self, key: &str, name: &str, thinking: bool) -> String {
        if self.thinking_models.iter().any(|tag| tag == key) {
            format!(
                "{}  ·  {}",
                name,
                if thinking { "Thinking" } else { "Instruct" }
            )
        } else {
            name.to_owned()
        }
    }
}

fn fast_available(epoch: u64) -> bool {
    (1..1_798_736_400).contains(&epoch)
}

fn restored_mode(name: &str) -> usize {
    modes()
        .iter()
        .copied()
        .find(|&i| MODES[i].0 == name)
        .unwrap_or(1)
}

struct Studio {
    update_status: UpdateStatus,
    update_busy: bool,
    next_update: Instant,
    expanded: bool,
    hide_sidebar: bool,
    drawer: bool,
    background: design::Wallpaper,
    local_approval: usize,
    fast: bool,
    chat: chat::Conversation,
    reader: reference::Reader,
    pet: pet::Pet,
    approval: usize,
    models: HashMap<String, String>,
    effort: String,
    quota_refresh: Instant,
    awaiting: usize,
    last_ticket: String,
    bridge: Bridge,
    state: State,
    status: HashMap<String, Cli>,
    drafts: HashMap<String, String>,
    mode: usize,
    rounds: u8,
    popup: Option<Popup>,
    logo: TextureHandle,
    checking: bool,
    sent: Option<(String, String)>,
    next_poll: Instant,
    pending: bool,
    closed: bool,
    quitting: bool,
}
fn text(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(s).size(size).color(c)
}
fn button(ui: &mut Ui, label: &str, width: f32, fill: Color32) -> bool {
    ui.add_sized(
        [width, 37.],
        Button::new(text(label, 14., INK))
            .fill(fill)
            .corner_radius(9)
            .stroke(Stroke::new(1_f32, LINE)),
    )
    .clicked()
}
fn border(bg: Color32) -> Frame {
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1_f32, LINE))
        .corner_radius(14)
        .inner_margin(14)
}
fn shade(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
fn icon() -> IconData {
    let ico = include_bytes!("../Haru.ico");
    let mut decoder = png::Decoder::new(&ico[22..]);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().expect("Haru icon");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("icon pixels");
    let rgba = if info.color_type == png::ColorType::Rgb {
        buf.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    } else {
        buf
    };
    IconData {
        rgba,
        width: info.width,
        height: info.height,
    }
}

impl Studio {
    fn new(ctx: &Context) -> io::Result<Self> {
        let mut fonts = FontDefinitions::default();
        let path = PathBuf::from(env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
            .join("Fonts");
        if let Ok(bytes) = fs::read(path.join("segoeui.ttf")) {
            fonts
                .font_data
                .insert("Segoe".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "Segoe".into());
        }
        if let Ok(bytes) = fs::read(path.join("seguisym.ttf")) {
            fonts
                .font_data
                .insert("Symbols".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .push("Symbols".into());
        }
        ctx.set_fonts(fonts);
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.override_text_color = Some(INK);
        style.visuals.selection.bg_fill = DEEP;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, LILAC);
        style.spacing.item_spacing = vec2(9., 8.);
        style.interaction.selectable_labels = true;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        ctx.set_style(style);
        let img = icon();
        let logo = ctx.load_texture(
            "haru",
            ColorImage::from_rgba_unmultiplied([64, 64], &img.rgba),
            TextureOptions::LINEAR,
        );
        let mut bridge = Bridge::start(ctx)?;
        let mut reader = reference::Reader::default();
        if env::args().any(|arg| arg == "--settings") {
            reader.general();
            bridge.send(&json!({"op":"reference"}))?;
        }
        bridge.send(&json!({"op":"view"}))?;
        bridge.send(&json!({"op":"doctor"}))?;
        Ok(Self {
            reader,
            chat: chat::Conversation::new(ctx),
            background: design::Wallpaper::default(),
            local_approval: 1,
            fast: false,
            pet: pet::Pet::new(),
            models: HashMap::new(),
            effort: String::new(),
            approval: 1,
            awaiting: PROBES,
            expanded: false,
            hide_sidebar: false,
            drawer: false,
            last_ticket: String::new(),
            quota_refresh: Instant::now() + Duration::from_secs(300),
            bridge,
            state: State::default(),
            status: HashMap::new(),
            drafts: HashMap::new(),
            mode: 1,
            rounds: 1,
            popup: None,
            logo,
            checking: true,
            sent: None,
            next_poll: Instant::now(),
            pending: true,
            closed: false,
            quitting: false,
            update_status: UpdateStatus {
                message: String::new(),
                version: String::new(),
            },
            update_busy: false,
            next_update: Instant::now(),
        })
    }
    fn check_updates(&mut self, install: bool) {
        self.update_busy = true;
        self.next_update = Instant::now() + Duration::from_secs(24 * 3600);
        self.update_status.message = if install {
            "Đang xác minh lại bộ cài…"
        } else {
            "Đang kiểm tra và tự tải nếu có bản mới…"
        }
        .into();
        let mut req = json!({"op":"update"});
        if install {
            req["version"] = json!(self.update_status.version);
        }
        self.request(req);
    }
    fn request(&mut self, v: Value) {
        if self.bridge.send(&v).is_err() {
            self.popup = Some(Popup::Error("Mất kết nối với lõi CLI.".into()));
            self.closed = true;
        } else if v["op"] != "update"
            && v["op"] != "doctor"
            && v["op"] != "handoff"
            && v["op"] != "reference"
        {
            self.pending = true
        }
    }
    fn update_data(&mut self, ctx: &Context) {
        while let Ok(message) = self.bridge.replies.try_recv() {
            let reply = match message {
                Ok(reply) => reply,
                Err(e) => {
                    self.closed = true;
                    self.pending = false;
                    self.checking = false;
                    if self.popup.is_none() {
                        self.popup = Some(Popup::Error(e))
                    }
                    continue;
                }
            };
            if let Some(data) = reply.reference {
                self.reader.data = Some(data);
            }
            if let Some(mut state) = reply.state {
                self.reader.panel.data = std::mem::take(&mut state.workspace);
                self.chat
                    .observe(&self.state, &state, ctx.input(|i| i.time));
                if let Some((id, task)) = self.sent.take() {
                    if self.drafts.get(&id) == Some(&task) {
                        self.drafts.remove(&id);
                    }
                }
                if self.state.active != state.active {
                    let cfg = &state.settings;
                    self.local_approval = POLICY
                        .iter()
                        .position(|p| p.0 == cfg.local_approval)
                        .unwrap_or(1);
                    self.mode = restored_mode(&cfg.mode);
                    if self.state.active.is_empty() && env::args().any(|arg| arg == "--local") {
                        self.mode = 4;
                    }
                    self.models = cfg.models.clone();
                    self.effort = cfg.effort.clone();
                    self.fast = cfg.fast && fast_available(controls::epoch());
                    self.approval = POLICY.iter().position(|p| p.0 == cfg.approval).unwrap_or(1);
                    self.rounds = cfg.rounds.clamp(1, 2);
                }
                if self.state.job.is_some() && state.job.is_none() {
                    self.pet
                        .completed(state.messages.last().is_some_and(|m| m.status == "done"));
                    if !self
                        .state
                        .job
                        .as_ref()
                        .is_some_and(|job| job.mode == "local")
                    {
                        self.quota_refresh = Instant::now();
                    }
                }
                self.state = state;
                self.pending = false;
                self.drafts
                    .retain(|id, _| self.state.sessions.iter().any(|s| &s.id == id));
                self.next_poll = Instant::now() + Duration::from_millis(420);
            }
            if let Some(status) = reply.update {
                self.update_status = status;
                self.update_busy = false;
            }
            if let Some(status) = reply.doctor {
                self.awaiting = self.awaiting.saturating_sub(status.len());
                self.status.extend(status);
                self.checking = self.awaiting > 0;
                if !self.checking {
                    let now = controls::epoch();
                    if let Some(wait) = self
                        .status
                        .values()
                        .flat_map(|cli| &cli.quotas)
                        .filter_map(|q| q.reset_at)
                        .filter(|&t| t > now)
                        .map(|t| t - now + 1)
                        .min()
                    {
                        self.quota_refresh = self
                            .quota_refresh
                            .min(Instant::now() + Duration::from_secs(wait));
                    }
                }
            }
            if let Some(error) = reply.error {
                self.sent = None;
                self.popup = Some(Popup::Error(error));
                self.pending = false;
            }
            if let Some(report) = reply.handoff {
                self.popup = Some(Popup::Report(if report.is_empty() {
                    "Chưa có báo cáo. Chạy Review hoặc Phối hợp để tạo bàn giao.".to_owned()
                } else {
                    report
                }));
            }
        }
        if self.popup.is_none() {
            if let Some(job) = &self.state.job {
                if let Some(change) = &job.preview {
                    if change.id != self.last_ticket {
                        self.last_ticket = change.id.clone();
                        self.popup = Some(Popup::Decision(job.id.clone(), change.clone()));
                    }
                }
            }
        }
        if !self.closed && !self.update_busy {
            if Instant::now() >= self.next_update {
                self.check_updates(false);
            }
            ctx.request_repaint_after(self.next_update.saturating_duration_since(Instant::now()));
        }
        if !self.checking && !self.closed {
            if Instant::now() >= self.quota_refresh {
                self.reload();
            }
            ctx.request_repaint_after(self.quota_refresh.saturating_duration_since(Instant::now()));
        }
        if self.state.job.is_some() && !self.closed {
            if !self.pending && Instant::now() >= self.next_poll {
                self.request(json!({"op":"view"}))
            }
            ctx.request_repaint_after(
                self.next_poll
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(80)),
            );
        }
    }
    fn pair_ready(&self) -> bool {
        (if self.mode == 5 {
            ["agy", "codex"]
        } else {
            ["codex", "codex2"]
        })
        .iter()
        .all(|k| {
            self.status
                .get(*k)
                .is_some_and(|s| s.installed && s.logged_in == Some(true))
        })
    }
    fn ready(&self, index: usize) -> bool {
        self.status
            .get(MODES[index].0)
            .is_some_and(|c| c.installed && c.logged_in != Some(false))
    }
    fn reload(&mut self) {
        self.checking = true;
        self.awaiting = PROBES;
        self.quota_refresh = Instant::now() + Duration::from_secs(300);
        self.request(json!({"op":"doctor"}))
    }
    fn quota_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(text("GÓI & QUOTA CÒN LẠI", 11., MUTED).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.checking {
                    ui.spinner();
                } else if ui
                    .small_button("↻")
                    .on_hover_text("Cập nhật gói, hạn mức và mô hình")
                    .clicked()
                {
                    self.reload();
                }
            });
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            if EXTENDED {
                controls::plan_row(ui, "Antigravity", self.status.get("agy"), LILAC);
            }
            controls::plan_row(ui, "ChatGPT 2", self.status.get("codex2"), BLUE);
            controls::plan_row(ui, "ChatGPT 1", self.status.get("codex"), MINT);
        });
        let mut any = false;
        ScrollArea::vertical().id_salt("quota").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            let now = controls::epoch();
            for (key, label, color) in [
                ("agy", "Antigravity", LILAC),
                ("codex2", "ChatGPT 2", BLUE),
                ("codex", "ChatGPT 1", MINT),
            ] {
                let Some(status) = self.status.get(key) else {
                    continue;
                };
                let mut last = "";
                for q in &status.quotas {
                    any = true;
                    if last != q.group {
                        ui.add_space(3.);
                        ui.label(text(format!("{label} · {}", q.group), 13., color).strong());
                        last = &q.group;
                    }
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 17.), Sense::hover());
                    let p = ui.painter();
                    let at = rect.left_center();
                    p.text(
                        at,
                        Align2::LEFT_CENTER,
                        &q.window,
                        FontId::proportional(12.),
                        INK,
                    );
                    let track = Rect::from_min_size(
                        at + vec2(51., -3.),
                        vec2((rect.width() - 97.).max(15.), 6.),
                    );
                    p.rect_filled(track, 3, LINE);
                    p.rect_filled(
                        Rect::from_min_size(track.min, vec2(track.width() * q.percent / 100., 6.)),
                        3,
                        if q.percent < 10. {
                            Color32::LIGHT_RED
                        } else {
                            color
                        },
                    );
                    p.text(
                        rect.right_center(),
                        Align2::RIGHT_CENTER,
                        format!("{:.0}%", q.percent),
                        FontId::proportional(13.),
                        INK,
                    );
                    response.on_hover_text(if q.reset.is_empty() {
                        format!("Còn {:.1}% · Chưa có giờ đặt lại", q.percent)
                    } else {
                        format!("Còn {:.1}% · Đặt lại lúc {}", q.percent, q.reset)
                    });
                    controls::reset_line(ui, q, now);
                }
                if status.installed && status.quotas.is_empty() {
                    ui.label(text(format!("{label} · Chưa có quota"), 12., MUTED))
                        .on_hover_text(&status.hint);
                    any = true;
                }
            }
            if !any {
                ui.label(text(
                    if self.checking {
                        "Đang đồng bộ…"
                    } else {
                        "Chưa có dữ liệu quota"
                    },
                    12.,
                    MUTED,
                ));
            }
        });
    }
    fn options(&mut self, ui: &mut Ui) {
        if self.mode == 4 {
            let enabled = !self.pending && self.state.job.is_none();
            let split = ui.available_width() < 625.;
            ui.horizontal(|ui| {
                ui.spacing_mut().combo_height = 320.;
                let width=(ui.available_width()-if split {168.} else {383.}).clamp(140.,355.);
                let mut choice=None;
                ui.add_enabled_ui(enabled,|ui|{
                    let state=&self.state;
                    let label = if !state.has_llama {
                        "Thiếu llama-cli.exe".to_owned()
                    } else if let Some(name)=state.local_models.get(&state.selected_model) {
                        state.model_label(&state.selected_model,name,state.local_thinking)
                    } else if state.selected_model.is_empty(){
                        "Chọn mô hình local".to_owned()
                    } else {
                        "Model đã gỡ · Chọn lại".to_owned()
                    };
                    ComboBox::from_id_salt("local_model")
                        .width(width).truncate()
                        .selected_text(text(label,13.,MODES[4].4))
                        .show_ui(ui,|ui|{
                            for gguf in [false,true]{
                                let mut header=false;
                                for (key,name) in &state.local_models{
                                    if std::path::Path::new(key).is_absolute()!=gguf {continue;}
                                    if !header{
                                        ui.label(text(if gguf {"GGUF đã chọn"}else{"Ollama · trên máy"},12.,MUTED));
                                        header=true;
                                    }
                                    for thinking in [false,true]{
                                        if thinking && !state.thinking_models.contains(key){continue;}
                                        let active=key==&state.selected_model && thinking==state.local_thinking;
                                        if ui.selectable_label(active,state.model_label(key,name,thinking)).on_hover_text(key).clicked(){
                                            choice=Some((key.clone(),thinking));
                                        }
                                    }
                                }
                            }
                            if state.local_models.is_empty(){ui.label("Chưa có model. Chọn tệp GGUF hoặc tải model Ollama.");}
                        }).response.on_hover_text(&state.selected_model);
                });
                if let Some((key,thinking))=choice{
                    self.request(json!({"op":"select_model","id":self.state.active,"model":key,"thinking":thinking}));
                }
                if ui.add_enabled(enabled,Button::new("↻")).on_hover_text("Làm mới danh sách model local").clicked(){
                    self.request(json!({"op":"refresh_models"}));
                }
                if ui.add_enabled(enabled, Button::new("+ GGUF…")).on_hover_text("Thêm tệp GGUF trên máy").clicked() {
                    self.request(json!({"op":"pick_model","id":self.state.active}));
                }
                if !split {self.run_options(ui, false);}
            });
            if split {
                ui.horizontal(|ui| self.run_options(ui, false));
            }
            return;
        }
        let pair = matches!(self.mode, 3 | 5);
        let split = pair || ui.available_width() < 670.;
        let codex = self.mode != 0;
        let reserved = if split { 0. } else { 500. };
        ui.horizontal(|ui| {
            ui.spacing_mut().combo_height = 320.;
            let width = if pair {
                (ui.available_width() - 105.) / 2.
            } else {
                ((ui.available_width() - reserved) - 11.).clamp(145., 320.)
            };
            for key in if self.mode == 5 {
                &["agy", "codex"][..]
            } else if self.mode == 0 {
                &["agy"][..]
            } else if pair {
                &["codex", "codex2"][..]
            } else {
                &["codex"][..]
            } {
                let key = *key;
                let choice = self.models.entry(key.to_owned()).or_default();
                let options = self.status.get(key).map(|c| &c.models);
                let label = if choice.is_empty() {
                    "Mặc định"
                } else {
                    options.and_then(|m| m.get(choice)).unwrap_or(choice)
                };
                let role = if key == "agy" {
                    "Antigravity"
                } else if key == "codex2" {
                    "Codex 2"
                } else if pair {
                    "Codex 1"
                } else {
                    "Codex"
                };
                let label = format!("{role}  ·  {label}");
                let old = choice.clone();
                ComboBox::from_id_salt(("model", key))
                    .width(width)
                    .truncate()
                    .selected_text(text(label, 13., if key == "codex2" { BLUE } else { MINT }))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(choice, String::new(), "Mặc định của CLI");
                        if let Some(models) = options {
                            for (id, name) in models {
                                ui.selectable_value(choice, id.clone(), name)
                                    .on_hover_text(id);
                            }
                        }
                    });
                if key == "codex" && old != *choice {
                    self.effort.clear();
                    self.fast = false;
                }
            }
            if pair
                && ui
                    .button(text(format!("{} vòng ⇄", self.rounds), 13., LILAC))
                    .on_hover_text("Mỗi vòng gồm một lượt thực hiện và một lượt rà soát")
                    .clicked()
            {
                self.rounds = 3 - self.rounds;
            }
            if !split {
                self.run_options(ui, codex);
            }
        });
        if split {
            ui.horizontal(|ui| self.run_options(ui, codex));
        }
        if codex && !self.ready(1) && !self.checking {
            ui.label(text(
                "Codex chưa sẵn sàng. Chọn Local LLM hoặc bấm ↻.",
                13.,
                GOLD,
            ));
        }
    }
    fn run_options(&mut self, ui: &mut Ui, codex: bool) {
        if codex {
            controls::effort_picker(
                ui,
                self.status.get("codex"),
                self.models.entry("codex".to_owned()).or_default(),
                &mut self.effort,
            );
            if fast_available(controls::epoch()) {
                controls::fast_picker(
                    ui,
                    self.status.get("codex"),
                    self.models.entry("codex".to_owned()).or_default(),
                    &mut self.fast,
                );
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(self.mode != 2, |ui| {
                let selection = if self.mode == 4 {
                    &mut self.local_approval
                } else {
                    &mut self.approval
                };
                let index = if self.mode == 2 { 0 } else { *selection };
                ComboBox::from_id_salt("approval")
                    .width(195.)
                    .selected_text(text(POLICY[index].1, 13., LILAC))
                    .show_ui(ui, |ui| {
                        for (i, (_, title, desc)) in POLICY.iter().enumerate() {
                            ui.selectable_value(selection, i, *title)
                                .on_hover_text(*desc);
                        }
                    })
                    .response
                    .on_hover_text(POLICY[index].2);
            });
        });
    }
    fn sidebar(&mut self, ctx: &Context, has_wallpaper: bool) {
        let side_fill = if has_wallpaper {
            Color32::from_rgba_unmultiplied(SIDE.r(), SIDE.g(), SIDE.b(), 148)
        } else {
            SIDE
        };
        if ctx.screen_rect().width() < 840. {
            if self.drawer {
                let mut open = true;
                Window::new("Phiên và hạn mức")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::LEFT_TOP, [8., 42.])
                    .fixed_size([226., (ctx.screen_rect().height() - 112.).min(810.)])
                    .show(ctx, |ui| {
                        ScrollArea::vertical().id_salt("drawer").show(ui, |ui| {
                            ui.set_width(220.);
                            self.side_content(ui);
                        });
                    });
                self.drawer &= open;
            }
            return;
        }
        self.drawer = false;
        if self.hide_sidebar {
            return;
        }
        SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(248.)
            .frame(Frame::new().fill(side_fill).inner_margin(15))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("sidebar_scroll")
                    .show(ui, |ui| self.side_content(ui));
            });
    }
    fn side_content(&mut self, ui: &mut Ui) {
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), vec2(41., 41.)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.label(text("Haru", 22., INK).strong());
                ui.label(text("Dual-Agent Studio", 13., MUTED));
            });
        });
        ui.add_space(5.);
        let project = &self.reader.panel.data.active;
        let name = std::path::Path::new(project)
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("Dự án");
        if ui
            .add_sized(
                [ui.available_width(), 26.],
                Button::new(text(format!("▾  {name}"), 13., LILAC))
                    .fill(CARD)
                    .truncate(),
            )
            .on_hover_text(project)
            .clicked()
        {
            self.reader.general();
            self.request(json!({"op":"reference"}));
        }
        let w = ui.available_width();
        if button(ui, "+   Phiên mới", w, DEEP) {
            self.request(json!({"op":"session","action":"new"}))
        }
        ui.add_space(12.);
        ui.label(text("LỊCH SỬ PHIÊN", 11., MUTED).strong());
        let mut switch = None;
        let quota_height = (ui.available_height() - 307.).clamp(140., 377.);
        ui.allocate_ui(
            vec2(w, (ui.available_height() - 268. - quota_height).max(48.)),
            |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .id_salt("history")
                    .show(ui, |ui| {
                        for s in &self.state.sessions {
                            let c = if s.id == self.state.active {
                                DEEP
                            } else {
                                SIDE
                            };
                            let label = Button::new(text(&s.title, 14., INK))
                                .fill(c)
                                .corner_radius(8)
                                .truncate();
                            if ui
                                .add_sized([w, 34.], label)
                                .on_hover_text(&s.title)
                                .clicked()
                            {
                                switch = Some(s.id.clone())
                            }
                        }
                    });
            },
        );
        if let Some(id) = switch {
            self.drawer = false;
            self.request(json!({"op":"session","action":"switch","id":id}))
        }
        if ui
            .add_sized(
                [w, 29.],
                Button::new(text("Xóa phiên đã chọn", 13., MUTED)).frame(false),
            )
            .clicked()
        {
            self.popup = Some(Popup::Delete(self.state.active.clone()))
        }
        ui.separator();
        ui.add_space(3.);
        ui.label(text("CÔNG CỤ DỰ ÁN", 11., MUTED).strong());
        for (op, title) in [
            ("sync", "↻   Đồng bộ ngữ cảnh"),
            ("handoff", "≡   Xem bàn giao"),
            ("checks", "✓   Kiểm tra dự án"),
        ] {
            ui.add_enabled_ui(
                op == "handoff" || (!self.pending && self.state.job.is_none()),
                |ui| {
                    if button(ui, title, w, CARD) {
                        self.request(json!({"op":op}))
                    }
                },
            );
        }
        ui.separator();
        self.quota_panel(ui);
    }
    fn header(&mut self, ctx: &Context, has_wallpaper: bool) {
        let head_fill = if has_wallpaper {
            Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), 120)
        } else {
            BG
        };
        TopBottomPanel::top("header")
            .frame(
                Frame::new()
                    .fill(head_fill)
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button(text("☰", 18., LILAC))
                        .on_hover_text("Hiện hoặc ẩn thanh bên")
                        .clicked()
                    {
                        if ctx.screen_rect().width() < 840. {
                            self.drawer = !self.drawer;
                        } else {
                            self.hide_sidebar = !self.hide_sidebar;
                        }
                    }
                    if ui.available_width() > 825. {
                        ui.label(text("Haru Studio", 15., INK).strong());
                    }
                    self.pet.header(ui);
                    if ui
                        .button(text("⚙  Cài đặt", 14., LILAC))
                        .on_hover_text("Dự án, token, hình nền và quy tắc   ·   Ctrl + ,")
                        .clicked()
                    {
                        self.reader.general();
                        self.request(json!({"op":"reference"}));
                    }
                    {
                        let new = !self.update_status.version.is_empty();
                        let label = if new {
                            "↑ Bản mới"
                        } else {
                            "↑ Cập nhật"
                        };
                        if ui
                            .button(text(label, 14., if new { MINT } else { LILAC }))
                            .on_hover_text("Kiểm tra GitHub Releases")
                            .clicked()
                        {
                            if !self.update_busy && !new && !self.closed {
                                self.check_updates(false);
                            }
                            self.popup = Some(Popup::Update);
                        }
                    }
                    self.chat.header(ui, self.state.chat);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.checking {
                            ui.spinner();
                        } else if button(ui, "↻", 34., CARD) {
                            self.reload()
                        }
                        for k in [1, 0] {
                            if (k == 0 && !EXTENDED) || ui.available_width() < 155. {
                                break;
                            }
                            let item = self.status.get(MODES[k].0);
                            let c = match item.map(|i| i.logged_in) {
                                Some(Some(true)) => MINT,
                                None => MUTED,
                                _ => GOLD,
                            };
                            let ver = item.map(|i| i.version.as_str()).unwrap_or("…");
                            ui.label(text(format!("●  {}  {}    ", MODES[k].1, ver), 13., c));
                        }
                    });
                });
                for info in self.status.values().filter(|v| !v.hint.is_empty()) {
                    ui.label(text(&info.hint, 13., GOLD));
                }
            });
    }
    fn composer(&mut self, ui: &mut Ui) {
        if let Some(job) = self
            .state
            .job
            .as_ref()
            .filter(|j| j.session_id != self.state.active || j.preview.is_some())
        {
            let id = job.session_id.clone();
            let job_id = job.id.clone();
            let phase = job.step.clone();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text(phase, 14., LILAC));
                if let Some(change) = self.state.job.as_ref().and_then(|j| j.preview.clone()) {
                    if ui.link("Xem và duyệt").clicked() {
                        self.popup = Some(Popup::Decision(job_id, change))
                    }
                }
                if id != self.state.active && ui.link("Mở phiên đang chạy").clicked() {
                    self.request(json!({"op":"session","action":"switch","id":id}))
                }
            });
        }
        let prev = (
            self.local_approval,
            self.mode,
            self.approval,
            self.rounds,
            self.models.clone(),
            self.effort.clone(),
            self.fast,
        );
        if self.expanded {
            self.options(ui);
        }
        let solo = if self.mode == 2 { "codex" } else { "" };
        let ready = if self.mode == 0 {
            self.ready(0)
        } else if matches!(self.mode, 3 | 5) {
            if !self.pair_ready() && !self.checking {
                ui.label(text(
                    if self.mode == 5 {
                        "Cần đăng nhập Antigravity và Codex 1. Bấm ↻ để kiểm tra lại."
                    } else {
                        "Phối hợp cần đăng nhập cả Codex 1 và Codex 2. Bấm ↻ để kiểm tra lại."
                    },
                    13.,
                    GOLD,
                ));
            }
            self.pair_ready()
        } else if self.mode == 4 {
            self.state.has_llama
                && self
                    .state
                    .local_models
                    .contains_key(&self.state.selected_model)
        } else {
            self.ready(1)
        };
        ui.add_space(3.);
        let active = self.state.active.clone();
        let mut run = false;
        let mut cancel = false;
        let mut file_request = None;
        let mode = MODES[self.mode].0;
        let files = self.state.picks.get(mode);
        let expanded = self.expanded;
        let narrow = ui.available_width() < 650.;
        border(CARD).inner_margin(Margin::symmetric(12,7))
            .stroke(Stroke::new(1_f32, Color32::from_rgb(82, 73, 112)))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let draft = self.drafts.entry(active.clone()).or_default();
                if let Some(files)=files.filter(|items|!items.is_empty()){
                    ui.horizontal_wrapped(|ui|{
                        ui.label(text(if mode=="local" {"Trên máy"}else{"Gửi qua CLI"},12.,MUTED));
                        for (i,name) in files.iter().enumerate(){
                            let short=if name.chars().count()>29 {format!("{}…",name.chars().take(26).collect::<String>())}else{name.clone()};
                            if ui.add_enabled(!self.pending, Button::new(text(format!("{short}   ×"),13.,LILAC)).fill(DEEP).corner_radius(7)).on_hover_text(format!("{name} · Bấm để bỏ")).clicked(){
                                file_request=Some(json!({"op":"attachments","id":active,"mode":mode,"remove":i}));
                            }
                        }
                    });
                }
                let can_interact = !self.reader.open && !self.chat.open() && self.popup.is_none();
                let draft_id=ui.make_persistent_id(("draft",&active));
                let enter=can_interact && ui.memory(|m|m.has_focus(draft_id)) && ui.input_mut(|i|{
                    if i.modifiers.shift {false} else {i.consume_key(Modifiers::NONE,Key::Enter) || i.consume_key(Modifiers::CTRL,Key::Enter)}
                });
                let paste_attachment = can_interact
                    && !self.pending
                    && !active.is_empty()
                    && self.state.job.is_none()
                    && ui.input(|i| {
                        i.modifiers.ctrl
                            && i.key_pressed(Key::V)
                            && !i.events.iter().any(|ev| matches!(ev, Event::Paste(_)))
                    });
                if paste_attachment {
                    file_request = Some(json!({"op":"attachments","id":active,"mode":mode,"paste":true}));
                }
                let hint = [
                    "Nhập yêu cầu cho Antigravity…",
                    "Nhập yêu cầu cho Codex…",
                    "Bạn muốn rà soát phần nào?",
                    "Codex 1 thực hiện · Codex 2 rà soát…",
                    "Trò chuyện với mô hình trên máy…","Antigravity thực hiện · Codex 1 rà soát…",
                ];
                ScrollArea::vertical()
                    .id_salt(("input", &active))
                    .max_height(if expanded {128.} else {64.})
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(draft)
                                .id(draft_id)
                                .font(FontId::proportional(16.))
                                .text_color(INK)
                                .desired_rows(if expanded {3} else {1})
                                .desired_width(f32::INFINITY)
                                .frame(false)
                                .hint_text(hint[self.mode])
                                .char_limit(6000),
                        );
                    });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.pending && !active.is_empty() && self.state.job.is_none(), Button::new(text("+  Tệp",14.,LILAC)).fill(DEEP).corner_radius(7)).on_hover_text("Đính kèm tối đa 4 tệp văn bản UTF-8 (hỗ trợ Ctrl + V dán nhanh tệp hoặc ảnh đã copy). Codex nhận thêm PNG/JPEG.").clicked(){
                        file_request=Some(json!({"op":"attachments","id":active,"mode":mode}));
                    }
                    ComboBox::from_id_salt("studio_mode").width(108.)
                        .selected_text(text(MODES[self.mode].1,14.,MODES[self.mode].4))
                        .show_ui(ui, |ui| {
                            for &i in modes() {
                                if ui.selectable_value(&mut self.mode,i,if i==3 {"Phối hợp · Codex 1 × Codex 2"} else if i==5 {"Phối hợp · Antigravity × Codex 1"} else {MODES[i].1}).on_hover_text(MODES[i].2).clicked() && matches!(i,0|3|5) {self.expanded=true;}
                            }
                            if !EXTENDED {ui.separator(); ui.label(text("Antigravity tạm khóa",12.,MUTED));}
                        });
                    if ui.button(text(if expanded {"▾  Thu gọn"} else {"▴  Tùy chọn"},13.,LILAC))
                        .on_hover_text("Mô hình, nỗ lực và quyền ghi").clicked(){self.expanded=!expanded;}
                    let policy=match self.mode {4=>self.local_approval,2=>0,_=>self.approval};
                    if !narrow {ui.label(text(POLICY[policy].1,12.,MUTED));}
                    else if policy==2 {ui.label(text("Tự áp dụng",12.,GOLD));}
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.state.job.is_some() {
                            cancel = button(ui, "Dừng   ■", 72., Color32::from_rgb(152, 51, 89));
                        } else {
                            let can_run = can_interact
                                && ready
                                && !self.pending
                                && !self.closed
                                && !active.is_empty()
                                && !draft.trim().is_empty();
                            ui.add_enabled_ui(can_run, |ui| {
                                run = button(ui, "Gửi   ↗", 72., PURPLE) || (can_run && enter);
                            });
                            if ui.available_width()>160. {
                                let model = if self.mode==4 {self.state.local_models.get(&self.state.selected_model)} else {self.models.get(if self.mode==0 {"agy"} else {"codex"})};
                                let pair_label=format!("{} · {} vòng",if self.mode==5 {"Antigravity × Codex 1"} else {"Codex 1 × Codex 2"}, self.rounds);
                                let label=if self.mode==3 {pair_label.as_str()} else {model.filter(|v|!v.is_empty()).map(String::as_str).unwrap_or("Shift + Enter xuống dòng")};
                                ui.add(Label::new(text(label,12.,MUTED)).truncate()).on_hover_text("Enter để gửi · Shift + Enter xuống dòng");
                            }
                        }
                    });
                });
            });
        if let Some(request) = file_request {
            self.request(request);
            run = false;
        }
        if prev
            != (
                self.local_approval,
                self.mode,
                self.approval,
                self.rounds,
                self.models.clone(),
                self.effort.clone(),
                self.fast,
            )
            && !active.is_empty()
        {
            self.request(
                json!({"op":"session","action":"settings","id":active,"mode":MODES[self.mode].0,
                "approval":POLICY[self.approval].0,"local_approval":POLICY[self.local_approval].0,"models":self.models,"effort":self.effort,"fast":self.fast,"rounds":self.rounds}),
            );
        }
        if run && prev.1 == self.mode {
            let task = self.drafts.get(&active).cloned().unwrap_or_default();
            self.request(
                json!({"op":"run","session_id":active,"mode":MODES[self.mode].0,"approval":POLICY[self.approval].0,"models":self.models,"solo":solo,
                        "rounds":if matches!(self.mode,3|5){self.rounds}else{1},"local_approval":POLICY[self.local_approval].0,"effort":self.effort,"fast":self.fast,"task":task}),
            );
            self.sent = Some((active, task));
        }
        if cancel {
            if let Some(job) = &self.state.job {
                self.request(json!({"op":"cancel","id":job.id}))
            }
        }
    }
    fn hero(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let p = ui.painter();
        let center = rect.center() - vec2(0., 45.);
        let amp = rect.height().min(340.) * 0.41;
        for n in 0..128 {
            let x = rect.left() + (n as f32 * 135.72) % rect.width();
            let y = center.y + ((n * n) as f32 * 8.41) % (amp * 1.7).max(1.) - amp * 0.85;
            p.circle_filled(
                pos2(x, y),
                if n % 6 == 0 { 1.4 } else { 0.75 },
                shade(BG, LILAC, if n % 7 == 0 { 0.76 } else { 0.37 }),
            );
        }
        for n in 0..34 {
            let a = (n as f32 - 17.) / 17.;
            let mut mesh = Mesh::default();
            for k in 0..=200 {
                let t = k as f32 / 200.;
                let x = rect.left() + rect.width() * t;
                let y = center.y
                    + amp
                        * (0.19 * (14. * t + 1.2 + 0.78 * a).sin()
                            + a * 0.15 * (8. * t).cos()
                            + 0.04 * (22. * t + 0.13 * n as f32).cos());
                let c = shade(
                    BG,
                    shade(LILAC, BLUE, t),
                    ((t * std::f32::consts::PI).sin() * (0.26 + 0.45 * (a * 5.1).cos().powi(6)))
                        .max(0.),
                );
                mesh.colored_vertex(pos2(x, y - 0.45), c);
                mesh.colored_vertex(pos2(x, y + 0.45), c);
                let j = 2 * k;
                if k > 0 {
                    mesh.add_triangle(j - 2, j - 1, j);
                    mesh.add_triangle(j - 1, j, j + 1);
                }
            }
            p.add(Shape::mesh(mesh));
        }
        let r = (rect.height() * 0.17).clamp(18., 53.);
        p.circle_filled(center, r + 8., shade(BG, DEEP, 0.75));
        p.circle_stroke(center, r + 8., Stroke::new(1_f32, shade(BG, LILAC, 0.42)));
        p.image(
            self.logo.id(),
            Rect::from_center_size(center, Vec2::splat(1.48 * r)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        p.text(
            center + vec2(0., r + 44.),
            Align2::CENTER_CENTER,
            TITLE,
            FontId::proportional(35.),
            Color32::from_rgb(220, 208, 255),
        );
        p.text(
            center + vec2(0., r + 82.),
            Align2::CENTER_CENTER,
            "Chọn Codex, Review hoặc Local LLM để bắt đầu.",
            FontId::proportional(15.),
            MUTED,
        );
    }
    fn feed(&mut self, ui: &mut Ui) {
        if self.state.messages.is_empty()
            && !self
                .state
                .job
                .as_ref()
                .is_some_and(|j| j.session_id == self.state.active)
        {
            self.hero(ui);
            return;
        }
        self.chat.feed(ui, &self.state, &self.logo);
    }
    fn dialog(&mut self, ctx: &Context) {
        let Some(view) = self.popup.take() else {
            return;
        };
        let mut close = false;
        let modal = Modal::new(Id::new("dialog"))
            .frame(border(SIDE))
            .show(ctx, |ui| {
                ui.set_width(if matches!(view, Popup::Report(_)|Popup::Decision(..)) {
                    650.
                } else {
                    390.
                });
                let update_text=format!("Haru Studio · {}   v{}\nle9k/Haru-Dual-Agents-Studio\n\n{}\n\nKiểm tra khi mở và mỗi 24 giờ. Tự tải và xác minh bản mới. Chỉ mở bộ cài khi bạn đồng ý.",if EXTENDED {"Antigravity"} else {"Base cá nhân"},env!("CARGO_PKG_VERSION"),self.update_status.message);
                let (heading, content) = match &view {
                    Popup::Update=>("Cập nhật Studio",update_text.as_str()),
                    Popup::Decision(_,preview)=>("Duyệt thay đổi trước khi ghi",preview.text.as_str()),
                    Popup::Delete(_) => (
                        "Xóa phiên?",
                        "Toàn bộ lịch sử của phiên sẽ bị xóa khỏi máy.",
                    ),
                    Popup::Report(body) => ("Bàn giao giữa hai agent", body.as_str()),
                    Popup::Error(e) => ("Thông báo", e.as_str()),
                    Popup::Quit => ("Thoát Studio?", "Tác vụ đang chạy sẽ bị dừng."),
                };
                ui.label(text(heading, 19., INK).strong());
                ScrollArea::vertical().max_height(390.).show(ui, |ui| {
                    if matches!(view,Popup::Decision(..)){
                        ui.add(Label::new(RichText::new(content).monospace()).wrap());
                    }else{ui.label(content);}
                });
                ui.horizontal(|ui| {
                    if button(ui, "Đóng", 90., CARD) {
                        close = true
                    }
                    match &view {
                        Popup::Update=>{
                            if self.update_busy {ui.spinner();}
                            else if !self.closed {
                                if ui.button("Kiểm tra lại").clicked(){self.check_updates(false);}
                                if !self.update_status.version.is_empty() && ui.add_enabled(
                                    !self.update_busy && self.state.job.is_none() && !self.pending && self.drafts.values().all(|s|s.trim().is_empty()),
                                    Button::new("Mở bộ cài").fill(PURPLE)
                                ).on_disabled_hover_text("Gửi hoặc lưu và xóa bản nháp, đợi tác vụ hoàn tất.").clicked(){self.check_updates(true);}
                            }
                        }
                        Popup::Decision(id,preview)=>{
                            for (allow,title) in [(false,"Từ chối".to_owned()),(true,format!("Duyệt ghi {} tệp",preview.count))]{
                                if button(ui,&title,152.,if allow{PURPLE}else{DEEP}){
                                    self.request(json!({"op":"decision","id":id,"ticket":preview.id,"allow":allow}));
                                    close=true;
                                }
                            }
                        }
                        Popup::Delete(id) if button(ui, "Xóa phiên", 110., PURPLE) => {
                            self.request(json!({"op":"session","action":"delete","id":id}));
                            close = true;
                        }
                        Popup::Quit if button(ui, "Dừng và thoát", 145., PURPLE) => {
                            self.quitting = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                            close = true;
                        }
                        _ => {}
                    }
                });
            });
        if !close && !modal.should_close() {
            self.popup = Some(view)
        }
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.update_data(ctx);
        if !fast_available(controls::epoch()) {
            self.fast = false;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && self.state.job.is_some()
            && !self.quitting
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.popup = Some(Popup::Quit)
        }
        if !self.chat.open()
            && self.popup.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Comma))
        {
            self.reader.open = !self.reader.open;
            if self.reader.open {
                self.request(json!({"op":"reference"}));
            }
        }
        if !self.reader.open
            && !self.chat.open()
            && self.popup.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::N))
        {
            self.request(json!({"op":"session","action":"new"}))
        }
        let (wallpaper, wallpaper_err) = self.background.paint_window(ctx, &self.reader.panel.data);
        self.sidebar(ctx, wallpaper);
        self.header(ctx, wallpaper);
        let composer_fill = if wallpaper {
            Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), 142)
        } else {
            BG
        };
        TopBottomPanel::bottom("composer")
            .frame(
                Frame::new()
                    .fill(composer_fill)
                    .inner_margin(Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                let width = ui.available_width().min(800.);
                ui.horizontal_top(|ui| {
                    ui.add_space(((ui.available_width() - width) / 2.).max(0.));
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.composer(ui);
                    });
                });
            });
        let central_fill = if wallpaper { Color32::TRANSPARENT } else { BG };
        let space = CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(central_fill)
                    .inner_margin(Margin::symmetric(28, 6)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                if wallpaper_err {
                    ui.label(text(
                        "Không phát được hình nền. Hãy chọn lại tệp trong Cài đặt.",
                        13.,
                        GOLD,
                    ));
                }
                if !wallpaper || !self.state.messages.is_empty() || self.state.job.is_some() {
                    self.feed(ui);
                }
                rect
            })
            .inner;
        self.pet.show(ctx, space, self.state.job.as_ref());
        if self.reader.open && self.popup.is_none() {
            if self.reader.show(ctx) {
                self.request(json!({"op":"reference"}));
            }
            if let Some(req) = self.reader.panel.action.take() {
                self.request(req);
            }
        } else if self.chat.open() && self.popup.is_none() {
            if self.chat.dialog(ctx, &mut self.state.chat, &self.logo)
                && !self.state.active.is_empty()
            {
                self.request(
                    json!({"op":"session","action":"chat","id":self.state.active,
                    "detail":self.state.chat.detail,"motion":self.state.chat.motion}),
                );
            }
        } else {
            self.dialog(ctx);
        }
    }
}

fn main() {
    let title = wide(TITLE);
    unsafe {
        let hwnd = FindWindowW(wide("Window Class").as_ptr(), title.as_ptr());
        if hwnd != 0 {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, 9);
            }
            SetForegroundWindow(hwnd);
            return;
        }
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1220., 800.])
            .with_min_inner_size([560., 540.])
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        TITLE,
        options,
        Box::new(|cc| Ok(Box::new(Studio::new(&cc.egui_ctx)?))),
    ) {
        let error = wide(&format!(
            "Không thể mở Studio. Kiểm tra Python 3.11 và trình điều khiển đồ họa.\n{e}"
        ));
        unsafe {
            MessageBoxW(0, error.as_ptr(), title.as_ptr(), 16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_icon_is_complete() {
        let img = icon();
        assert_eq!(img.rgba.len(), 64 * 64 * 4);
    }
    #[test]
    fn paused_modes_restore_to_codex() {
        for name in ["codex", "unknown"] {
            assert_eq!(restored_mode(name), 1);
        }
        assert_eq!(restored_mode("agy"), if EXTENDED { 0 } else { 1 });
        assert_eq!(restored_mode("mixed"), if EXTENDED { 5 } else { 1 });
        assert_eq!(restored_mode("collaborate"), 3);
        assert_eq!(restored_mode("review"), 2);
        assert_eq!(restored_mode("local"), 4);
    }
    #[test]
    fn fast_ends_at_vietnam_midnight() {
        assert!(fast_available(1_798_736_399));
        assert!(!fast_available(1_798_736_400));
        assert!(!fast_available(1_798_736_401));
    }
    #[test]
    fn studio_modes() {
        assert_eq!(
            MODES.map(|mode| mode.0),
            ["agy", "codex", "review", "collaborate", "local", "mixed"]
        );
    }
    #[test]
    fn state_protocol() {
        let value = json!({"state":{"active":"a","sessions":[{"id":"a","title":"Phiên mới"}],"messages":[],"job":{"id":"b","step":"Đang chạy"}}});
        let reply: Reply = serde_json::from_value(value).unwrap();
        assert_eq!(reply.state.unwrap().job.unwrap().id, "b");
    }
}
