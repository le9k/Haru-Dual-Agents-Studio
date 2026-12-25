use super::{border, button, text, CARD, DEEP, GOLD, INK, LILAC, MUTED, PURPLE};
use eframe::egui::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub projects: Vec<String>,
    pub active: String,
    pub wallpaper: String,
    pub opacity: u8,
    pub context: u32,
    pub max: u32,
    estimate: u64,
}

#[derive(Default)]
pub struct Panel {
    pub data: Workspace,
    pub action: Option<Value>,
    confirm: Option<String>,
}

impl Panel {
    fn request(&mut self, action: &str) {
        self.action = Some(json!({"op":"configure","action":action}));
    }
    pub fn show(&mut self, ui: &mut Ui, tab: usize) {
        let h = (ui.ctx().screen_rect().height() - 215.).clamp(315., 490.);
        ScrollArea::vertical()
            .id_salt(("options", tab))
            .max_height(h)
            .min_scrolled_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| match tab {
                3 => self.projects(ui),
                4 => self.tokens(ui),
                _ => self.background(ui),
            });
    }
    fn projects(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(text("Thư mục dự án", 19., INK).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, "+  Thêm thư mục", 154., PURPLE) {
                    self.request("add");
                }
            });
        });
        ui.label(text(
            "Mỗi dự án có danh sách phiên riêng. Chọn thư mục để chuyển dự án.",
            14.,
            MUTED,
        ));
        for (idx, path) in self.data.projects.iter().enumerate() {
            let active = path == &self.data.active;
            border(if active {DEEP}else{CARD}).show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.horizontal(|ui|{
                    let name=Path::new(path).file_name().and_then(|v|v.to_str()).unwrap_or(path);
                    ui.label(text(name,16.,INK).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if idx>0{
                            let (rect,r)=ui.allocate_exact_size(vec2(30.,27.),Sense::click());
                            let color=if r.hovered(){Color32::LIGHT_RED}else{MUTED};
                            let p=ui.painter();
                            let c=rect.center();
                            let pen=Stroke::new(1.5_f32,color);
                            p.rect_stroke(Rect::from_center_size(c+vec2(0.,2.),vec2(12.,13.)),2,pen,StrokeKind::Inside);
                            for (y,w) in [(-6.,8.),(-9.,3.)]{p.line_segment([c+vec2(-w,y),c+vec2(w,y)],pen);}
                            for x in [-2.,2.]{p.line_segment([c+vec2(x,-2.),c+vec2(x,5.)],pen);}
                            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Gỡ khỏi Studio").clicked(){self.confirm=Some(path.clone());}
                        }
                        if active {ui.label(text("●  Đang dùng",13.,LILAC));}
                        else if ui.button("Mở dự án").clicked(){self.action=Some(json!({"op":"configure","action":"select","path":path}));self.confirm=None;}
                    });
                });
                ui.add(Label::new(text(path,13.,MUTED)).wrap());
                if self.confirm.as_ref()==Some(path){
                    ui.separator();
                    ui.label(text("Gỡ thư mục khỏi danh sách? Tệp trên ổ đĩa và lịch sử vẫn được giữ.",14.,GOLD));
                    ui.horizontal(|ui|{
                        if ui.button("Hủy").clicked(){self.confirm=None;}
                        if button(ui,"Xác nhận gỡ",114.,Color32::from_rgb(143,48,73)){
                            self.action=Some(json!({"op":"configure","action":"remove","path":path,"confirm":true}));
                            self.confirm=None;
                        }
                    });
                }
            });
        }
    }
    fn tokens(&mut self, ui: &mut Ui) {
        ui.label(text("Token trong phiên", 19., INK).strong());
        border(CARD).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(text(format!("≈ {} token",self.data.estimate),25.,LILAC).strong());
            ui.label(text("Ước tính từ tin nhắn và câu trả lời đã lưu, khoảng 3 ký tự mỗi token. Không dùng để tính phí hay quota.",14.,MUTED));
        });
        ui.add_space(8.);
        ui.label(text("Giới hạn Local LLM", 17., INK).strong());
        let old = (self.data.context, self.data.max);
        ui.label("Cửa sổ ngữ cảnh");
        ui.horizontal(|ui| {
            for n in [2048, 4096, 8192, 16384] {
                ui.selectable_value(&mut self.data.context, n, format!("{n}"));
            }
        });
        if self.data.max >= self.data.context {
            self.data.max = self.data.context / 2;
        }
        ui.label("Token trả lời tối đa");
        ui.horizontal(|ui| {
            for n in [256, 512, 1024, 2048, 4096] {
                if n < self.data.context {
                    ui.selectable_value(&mut self.data.max, n, format!("{n}"));
                }
            }
        });
        if old != (self.data.context, self.data.max) {
            self.action = Some(
                json!({"op":"configure","action":"tokens","context":self.data.context,"max":self.data.max}),
            );
        }
        ui.label(text(
            "Áp dụng cho lượt Local tiếp theo. Ngữ cảnh lớn hơn cần thêm RAM và VRAM.",
            13.,
            MUTED,
        ));
    }
    fn background(&mut self, ui: &mut Ui) {
        ui.label(text("Hình nền trò chuyện", 19., INK).strong());
        ui.label(text(
            "MP4, MOV, WebM, PNG, JPEG, WebP  ·  Video tự lặp và tắt tiếng",
            14.,
            MUTED,
        ));
        ui.horizontal(|ui| {
            if button(ui, "+  Chọn ảnh / video", 175., PURPLE) {
                self.request("wallpaper");
            }
            if !self.data.wallpaper.is_empty() && button(ui, "Tắt hình nền", 125., CARD) {
                self.request("clear");
            }
        });
        if self.data.wallpaper.is_empty() {
            ui.label(text("Đang dùng nền mặc định", 14., MUTED));
            return;
        }
        ui.add(Label::new(text(&self.data.wallpaper, 14., LILAC)).wrap());
        ui.label("Độ rõ của nền");
        let response = ui.add(Slider::new(&mut self.data.opacity, 5..=85).suffix("%"));
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            self.action =
                Some(json!({"op":"configure","action":"opacity","value":self.data.opacity}));
        }
    }
}

struct Player {
    child: Child,
    frames: mpsc::Receiver<Vec<u8>>,
    video: bool,
}
impl Drop for Player {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill() {
            eprintln!("FFmpeg: {e}");
        }
        if let Err(e) = self.child.wait() {
            eprintln!("FFmpeg: {e}");
        }
    }
}
impl Player {
    fn start(path: &str, ctx: &Context) -> std::io::Result<Self> {
        let ff = std::env::current_exe()?
            .with_file_name("runtime")
            .join("ffmpeg.exe");
        let ff = if ff.is_file() || cfg!(feature = "antigravity") {
            ff
        } else {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("runtime/ffmpeg.exe")
        };
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let video = matches!(ext.as_str(), "mp4" | "webm" | "mov");
        let mut cmd = Command::new(ff);
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-threads",
            "4",
        ]);
        if video {
            cmd.args([
                "-stream_loop",
                "-1",
                "-re",
                "-f",
                if ext == "webm" { "matroska" } else { "mov" },
            ]);
        } else {
            cmd.args(["-f", "image2", "-pattern_type", "none"]);
        }
        cmd.arg("-i").arg(path).args(["-an", "-sn", "-dn", "-vf"]);
        let filter =
            "scale=1280:720:force_original_aspect_ratio=increase:flags=bilinear,crop=1280:720";
        cmd.arg(if video {
            format!("fps=60,{filter}")
        } else {
            filter.to_owned()
        });
        if !video {
            cmd.args(["-frames:v", "1"]);
        }
        let mut child = cmd
            .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stream = child.stdout.take().unwrap();
        let (tx, frames) = mpsc::sync_channel(2);
        let ctx = ctx.clone();
        thread::spawn(move || {
            loop {
                let mut bytes = vec![0; 1280 * 720 * 3];
                if stream.read_exact(&mut bytes).is_err() || tx.send(bytes).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            ctx.request_repaint();
        });
        Ok(Self {
            child,
            frames,
            video,
        })
    }
}

#[derive(Default)]
pub struct Wallpaper {
    path: String,
    player: Option<Player>,
    texture: Option<TextureHandle>,
}
impl Wallpaper {
    pub fn paint_window(&mut self, ctx: &Context, settings: &Workspace) -> (bool, bool) {
        if self.path != settings.wallpaper {
            self.player = None;
            self.texture = None;
            self.path = settings.wallpaper.clone();
            if !self.path.is_empty() {
                match Player::start(&self.path, ctx) {
                    Ok(p) => self.player = Some(p),
                    Err(e) => eprintln!("FFmpeg: {e}"),
                }
            }
        }
        if self.path.is_empty() {
            return (false, false);
        }
        let mut error = self.player.is_none();
        if let Some(player) = &self.player {
            let mut latest: Option<Vec<u8>> = None;
            let mut disconnected = false;
            loop {
                match player.frames.try_recv() {
                    Ok(bytes) => latest = Some(bytes),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if let Some(bytes) = latest {
                let frame = ColorImage::from_rgb([1280, 720], &bytes);
                if let Some(t) = &mut self.texture {
                    t.set(frame, TextureOptions::LINEAR);
                } else {
                    self.texture =
                        Some(ctx.load_texture("wallpaper", frame, TextureOptions::LINEAR));
                }
            } else if disconnected {
                error = player.video || self.texture.is_none();
            } else if self.texture.is_none() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let area = ctx.screen_rect();
        let painter = ctx.layer_painter(LayerId::background());
        painter.rect_filled(area, 0., crate::BG);
        if let Some(tex) = &self.texture {
            let ratio = area.aspect_ratio() / (1280. / 720.);
            let uv =
                Rect::from_center_size(pos2(0.5, 0.5), vec2(ratio.min(1.), (1. / ratio).min(1.)));
            painter.image(
                tex.id(),
                area,
                uv,
                Color32::WHITE.gamma_multiply(settings.opacity as f32 / 100.),
            );
        }
        (self.texture.is_some(), error)
    }
}
