use eframe::egui::*;
use image::{codecs::gif::GifDecoder, AnimationDecoder};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Cursor,
    path::PathBuf,
    time::{Duration, Instant},
};

use super::{Job, LILAC, MODES, MUTED};

macro_rules! pets {
    ($($name:ident => ($file:literal,$label:literal)),+ $(,)?) => {
        #[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
        enum Pose { $($name),+ }
        impl Pose {
            const ALL:&'static [Self]=&[$(Self::$name),+];
            fn bytes(self)->&'static [u8]{
                match self {$(Self::$name=>include_bytes!(concat!("../assets/chibi-",$file,".gif"))),+}
            }
            fn label(self)->&'static str{
                match self {$(Self::$name=>$label),+}
            }
        }
    }
}
pets! {
    Sit=>("pet-sit","Ngồi"),
    Tea=>("pet-tea","Uống trà"),
    Sleep=>("pet-sleep","Ngủ"),
    Love=>("pet-love","Thả tim"),
    Idle=>("agent-idle","Thư giãn"),
    Read=>("agent-read","Đọc mã"),
    Thinking=>("agent-thinking","Suy nghĩ"),
    Run=>("agent-run","Chạy kiểm tra"),
    Create=>("agent-create","Tạo mới"),
    Edit=>("agent-edit","Chỉnh sửa"),
    Reply=>("agent-reply","Trả lời"),
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Settings {
    visible: bool,
    size: f32,
    position: [f32; 2],
    fixed: Option<Pose>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            visible: true,
            size: 164.,
            position: [0.97, 0.96],
            fixed: None,
        }
    }
}
impl Settings {
    fn rect(&self, space: Rect) -> Rect {
        let size = self
            .size
            .clamp(80., 240.)
            .min(space.width())
            .min(space.height())
            .max(1.);
        let offset = vec2(
            self.position[0].clamp(0., 1.),
            self.position[1].clamp(0., 1.),
        ) * (space.size() - Vec2::splat(size));
        Rect::from_min_size(space.min + offset, Vec2::splat(size))
    }
}

struct Clip {
    pose: Pose,
    frames: Vec<(ColorImage, Duration)>,
    frame: usize,
    next: Instant,
}
impl Clip {
    fn decode(pose: Pose, now: Instant) -> image::ImageResult<Self> {
        let mut frames = Vec::new();
        for frame in GifDecoder::new(Cursor::new(pose.bytes()))?.into_frames() {
            let frame = frame?;
            let (num, den) = frame.delay().numer_denom_ms();
            let delay = Duration::from_millis((num / den).max(20).into());
            let rgba = frame.buffer();
            frames.push((
                ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba,
                ),
                delay,
            ));
        }
        Ok(Self {
            pose,
            frames,
            frame: 0,
            next: now,
        })
    }
}

pub struct Pet {
    settings: Settings,
    file: PathBuf,
    clip: Option<Clip>,
    texture: Option<TextureHandle>,
    reaction: Option<(Pose, Instant)>,
    resting: Instant,
    warning: Option<String>,
}

impl Pet {
    pub fn new() -> Self {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join(".haru-pet");
        let file = std::env::current_exe()
            .ok()
            .filter(|p| p.parent().is_some_and(|p| p.join("app.py").is_file()))
            .map(|p| p.with_file_name(".haru-pet"))
            .unwrap_or(file);
        let mut warning = None;
        let settings = if file.is_file() && !file.is_symlink() {
            fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_else(|| {
                    warning = Some("Cấu hình pet lỗi, đã dùng mặc định.".into());
                    Settings::default()
                })
        } else {
            Settings::default()
        };
        Self {
            settings,
            file,
            warning,
            clip: None,
            texture: None,
            reaction: None,
            resting: Instant::now(),
        }
    }
    fn save(&mut self) {
        if self.file.is_symlink()
            || fs::write(
                &self.file,
                serde_json::to_vec(&self.settings).expect("Pet settings"),
            )
            .is_err()
        {
            self.warning = Some("Không lưu được tùy chỉnh pet.".into());
        } else {
            self.warning = None;
        }
    }
    fn interact(&mut self, pose: Pose, seconds: u64) {
        self.settings.visible = true;
        self.resting = Instant::now();
        self.reaction = Some((pose, self.resting + Duration::from_secs(seconds)));
    }
    pub fn completed(&mut self, success: bool) {
        self.resting = Instant::now();
        if self.settings.fixed.is_none() && self.settings.visible {
            self.interact(if success { Pose::Reply } else { Pose::Idle }, 4);
        }
    }
    fn automatic(job: Option<&Job>, secs: u64) -> Pose {
        if let Some(job) = job {
            if job.preview.is_some() {
                return Pose::Read;
            }
            if job.mode == "checks" || job.mode == "sync" {
                return Pose::Run;
            }
            if job.mode == "review" || job.step.contains("Review") || job.approval == "plan" {
                return Pose::Read;
            }
            if job.step.contains("Đang ghi") {
                return Pose::Edit;
            }
            if job.step.starts_with(MODES[0].1)
                || job.step.starts_with(MODES[1].1)
                || job.step.starts_with("Vòng")
            {
                return Pose::Thinking;
            }
            return Pose::Create;
        }
        match secs {
            0..=24 => Pose::Sit,
            25..=46 => Pose::Idle,
            47..=69 => Pose::Tea,
            70..=149 => Pose::Sit,
            _ => Pose::Sleep,
        }
    }
    fn menu(&mut self, ui: &mut Ui) {
        let old = self.settings.clone();
        ui.set_min_width(225.);
        ui.label(RichText::new("Haruyo Runami").strong().color(LILAC));
        ui.checkbox(&mut self.settings.visible, "Hiện pet trong Studio");
        ui.add(
            Slider::new(&mut self.settings.size, 80.0..=240.)
                .step_by(4.0)
                .suffix(" px"),
        );
        ui.separator();
        ComboBox::from_id_salt("pose")
            .width(200.)
            .selected_text(
                self.settings
                    .fixed
                    .map_or("Tự động theo tác vụ", Pose::label),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.settings.fixed, None, "Tự động theo tác vụ");
                for &pose in Pose::ALL {
                    ui.selectable_value(&mut self.settings.fixed, Some(pose), pose.label());
                }
            });
        ui.horizontal(|ui| {
            if ui.button("Thả tim").clicked() {
                self.interact(Pose::Love, 4)
            }
            if ui.button("Uống trà").clicked() {
                self.interact(Pose::Tea, 7)
            }
        });
        if ui.button("Khôi phục mặc định").clicked() {
            self.settings = Settings::default();
            self.reaction = None;
        }
        ui.label(
            RichText::new("Kéo để di chuyển · Bấm để thả tim")
                .size(12.)
                .color(MUTED),
        );
        if self.settings != old {
            self.save();
        }
        if let Some(w) = &self.warning {
            ui.colored_label(Color32::LIGHT_RED, w);
        }
    }
    pub fn header(&mut self, ui: &mut Ui) {
        ui.menu_button(RichText::new("✦  Pet Haru").color(LILAC), |ui| {
            self.menu(ui)
        });
    }
    pub fn show(&mut self, ctx: &Context, space: Rect, job: Option<&Job>) {
        if !self.settings.visible || space.width() < 50. || space.height() < 50. {
            return;
        }
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            return;
        }
        let now = Instant::now();
        let pose = self
            .reaction
            .filter(|(_, end)| *end > now)
            .map(|(pose, _)| pose)
            .or(self.settings.fixed)
            .unwrap_or_else(|| Self::automatic(job, self.resting.elapsed().as_secs()));
        if self.clip.as_ref().is_none_or(|c| c.pose != pose) {
            match Clip::decode(pose, now) {
                Ok(c) if !c.frames.is_empty() => self.clip = Some(c),
                _ => {
                    self.warning = Some("Không thể đọc hoạt ảnh.".into());
                    self.settings.visible = false;
                    return;
                }
            }
        }
        let clip = self.clip.as_mut().unwrap();
        if now >= clip.next {
            let (image, delay) = &clip.frames[clip.frame];
            match &mut self.texture {
                Some(t) => t.set(image.clone(), TextureOptions::LINEAR),
                None => {
                    self.texture =
                        Some(ctx.load_texture("haru-pet", image.clone(), TextureOptions::LINEAR))
                }
            }
            clip.frame = (clip.frame + 1) % clip.frames.len();
            clip.next = now + *delay;
        }
        ctx.request_repaint_after(clip.next.saturating_duration_since(now));
        let texture = self.texture.as_ref().unwrap().id();
        let rect = self.settings.rect(space);
        Area::new(Id::new("haru-pet"))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .movable(false)
            .constrain_to(space)
            .show(ctx, |ui| {
                let (r, response) = ui.allocate_exact_size(rect.size(), Sense::click_and_drag());
                ui.painter().image(
                    texture,
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                let response = response.on_hover_cursor(CursorIcon::Grab);
                if response.dragged() {
                    let space_left = space.size() - r.size();
                    for i in 0..2 {
                        if space_left[i] > 0. {
                            self.settings.position[i] = (self.settings.position[i]
                                + response.drag_delta()[i] / space_left[i])
                                .clamp(0., 1.);
                        }
                    }
                }
                if response.drag_stopped() {
                    self.save()
                }
                if response.clicked() {
                    self.reaction = Some((Pose::Love, now + Duration::from_secs(4)));
                    self.resting = now;
                }
                response.context_menu(|ui| self.menu(ui));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_gifs_animate_with_alpha() {
        for &pose in Pose::ALL {
            let clip = Clip::decode(pose, Instant::now()).unwrap();
            assert!(clip.frames.len() >= 8);
            assert!(clip.frames[0].0.pixels.iter().any(|p| p.a() == 0));
            assert!(clip
                .frames
                .iter()
                .any(|f| f.0.pixels != clip.frames[0].0.pixels));
            assert!(clip.frames.iter().all(|f| f.1 >= Duration::from_millis(90)));
        }
    }
    #[test]
    fn stays_inside_chat_after_resize() {
        let bounds = Rect::from_min_size(pos2(260., 90.), vec2(500., 155.));
        let settings = Settings {
            position: [1.2, -3.],
            size: 230.,
            ..Default::default()
        };
        assert!(bounds.contains_rect(settings.rect(bounds)));
    }
    #[test]
    fn follows_job() {
        let mut job = Job {
            mode: "review".into(),
            ..Default::default()
        };
        assert_eq!(Pet::automatic(Some(&job), 0), Pose::Read);
        job.mode = "checks".into();
        assert_eq!(Pet::automatic(Some(&job), 0), Pose::Run);
        assert_eq!(Pet::automatic(None, 155), Pose::Sleep);
    }
}
