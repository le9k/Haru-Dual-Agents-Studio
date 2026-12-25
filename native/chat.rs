use super::{
    border, shade, text, Job, State, BG, BLUE, CARD, DEEP, GOLD, INK, LILAC, LINE, MINT, MUTED,
    SIDE,
};
use eframe::egui::*;
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub detail: bool,
    pub motion: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            detail: false,
            motion: true,
        }
    }
}

#[derive(Default)]
struct Entrance {
    id: String,
    bubble: Option<f64>,
    reply: Option<(usize, f64)>,
}

pub struct Conversation {
    preview: Option<f64>,
    entrance: Entrance,
}

fn last(state: &State) -> Option<&Job> {
    state
        .job
        .as_ref()
        .filter(|j| j.session_id == state.active)
        .or_else(|| state.messages.last())
}

fn stamp(ms: u64) -> String {
    let secs = ms / 1000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

fn reveal(s: &str, seconds: f64) -> &str {
    if seconds >= 2.4 || s.is_empty() {
        return s;
    }
    let len = s.chars().count();
    let duration = (len as f64 / 115.).clamp(0.25, 2.4);
    let count = ((seconds.max(0.) / duration).min(1.) * len as f64).ceil() as usize;
    let end = s
        .char_indices()
        .nth(count)
        .map_or(s.len(), |(index, _)| index);
    &s[..end]
}

fn tick(ui: &Ui) {
    ui.ctx().request_repaint_after(Duration::from_millis(33));
}

fn dots(ui: &mut Ui, motion: bool) {
    let (area, _) = ui.allocate_exact_size(vec2(32., 22.), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    for i in 0..3 {
        let value = if motion {
            ((t * 5. - i as f32 * 0.89).sin() * 0.5 + 0.5).powi(2)
        } else {
            0.6
        };
        let center = area.center() + vec2((i as f32 - 1.) * 10., 1.5 - value * 4.);
        ui.painter().circle_filled(
            center,
            2.4 + value * 0.9,
            shade(LINE, LILAC, 0.4 + value * 0.6),
        );
    }
    if motion && ui.is_rect_visible(area) {
        tick(ui);
    }
}

fn activity(ui: &mut Ui, job: &Job, prefs: Preferences, logo: &TextureHandle, preview: bool) {
    let running = job.status == "running";
    let waiting = running && (job.preview.is_some() || job.step == "Đang dừng");
    let working = running && !waiting;
    let tools = matches!(job.mode.as_str(), "checks" | "sync");
    let tag = match job.status.as_str() {
        "running" if waiting => job.step.as_str(),
        "running" if tools => "Đang chạy",
        "running" => "Đang suy nghĩ",
        "cancelled" => "Đã dừng",
        "error" => "Gặp lỗi",
        _ => "Đã xử lý",
    };
    let accent = match job.status.as_str() {
        "running" if working => LILAC,
        "done" => MINT,
        _ => GOLD,
    };
    let key = ui.id().with(("timeline", &job.id, prefs.detail, preview));
    let mut expanded = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(prefs.detail);
    let has_timing = !job.timeline.is_empty() || job.elapsed_ms > 0;
    ui.horizontal(|ui| {
        ui.image((logo.id(), vec2(25., 25.)));
        ui.label(text("Haru", 15., INK).strong());
        if working {
            dots(ui, prefs.motion);
        }
        let clock = if has_timing {
            format!("  ·  {}", stamp(job.elapsed_ms))
        } else {
            String::new()
        };
        let arrow = if job.timeline.is_empty() {
            ""
        } else if expanded {
            "  ▴"
        } else {
            "  ▾"
        };
        let title = text(format!("{tag}{clock}{arrow}"), 13., accent);
        if job.timeline.is_empty() {
            ui.label(title);
        } else if ui
            .add(Button::new(title).frame(false))
            .on_hover_text("Mở hoặc thu gọn các bước xử lý")
            .clicked()
        {
            expanded = !expanded;
            ui.data_mut(|d| d.insert_temp(key, expanded));
        }
    });
    if !job.timeline.is_empty() {
        let open = if prefs.motion {
            ui.ctx()
                .animate_bool_with_time(key.with("open"), expanded, 0.16)
        } else if expanded {
            1.
        } else {
            0.
        };
        if open > 0. {
            let lines = &job.timeline;
            let line_h = 24.;
            let total_h = line_h * lines.len() as f32;
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), total_h * open), Sense::hover());
            let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
            let start = area.left_top() + vec2(12.5, line_h / 2.);
            let end = start + vec2(0., total_h - line_h);
            painter.line_segment([start, end], Stroke::new(1.5_f32, LINE));
            for (index, (ms, description)) in lines.iter().enumerate() {
                let last = index + 1 == lines.len();
                let at = start + vec2(0., line_h * index as f32);
                let color = if last { accent } else { MUTED };
                if last && working {
                    let pulse = if prefs.motion {
                        (ui.input(|i| i.time) as f32 * 4.).sin()
                    } else {
                        0.
                    };
                    painter.circle_filled(at, 7. + pulse, accent.gamma_multiply(0.19));
                }
                painter.circle_filled(at, if last { 3.4 } else { 2.5 }, color);
                painter.text(
                    at + vec2(19., 0.),
                    Align2::LEFT_CENTER,
                    stamp(*ms),
                    FontId::monospace(12.),
                    MUTED,
                );
                let x = if *ms >= 3600000 { 105. } else { 82. };
                let galley = painter.layout_no_wrap(
                    description.clone(),
                    FontId::proportional(13.),
                    if last { INK } else { MUTED },
                );
                if galley.size().x > area.width() - x - 14. {
                    ui.interact(
                        Rect::from_min_size(at + vec2(x, -11.), vec2(area.width() - x - 14., 22.))
                            .intersect(area),
                        key.with(index),
                        Sense::hover(),
                    )
                    .on_hover_text(description);
                }
                painter.galley(at + vec2(x, -galley.size().y / 2.), galley, INK);
            }
        } else if running && !waiting {
            ui.add(Label::new(text(&job.step, 13., MUTED)).truncate())
                .on_hover_text(&job.step);
        }
    } else if running {
        ui.label(text(&job.step, 13., MUTED));
    }
}

fn bubble(ui: &mut Ui, task: &str, age: f64) {
    let ease = 1. - (1. - (age / 0.22).clamp(0., 1.) as f32).powi(3);
    if ease < 1. {
        tick(ui);
    }
    let width = (ui.available_width() * 0.78).min(590.);
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        ui.add_space((1. - ease) * 12.);
        Frame::new()
            .fill(shade(BG, DEEP, 0.3 + ease * 0.7))
            .inner_margin(Margin::symmetric(16, 11))
            .corner_radius(CornerRadius {
                nw: 18,
                ne: 18,
                sw: 18,
                se: 5,
            })
            .show(ui, |ui| {
                ui.set_max_width(width);
                ui.add(Label::new(text(task, 16., shade(MUTED, INK, ease))).wrap());
            });
    });
}

fn response_text(ui: &mut Ui, body: &str) {
    for (i, block) in body.split("```").enumerate() {
        if i % 2 == 1 {
            let (lang, code) = block.split_once('\n').unwrap_or(("", block));
            border(SIDE).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(text(lang.trim(), 12., LILAC));
                    if ui.small_button("Sao chép mã").clicked() {
                        ui.ctx().copy_text(code.to_owned());
                    }
                });
                ui.add(Label::new(text(code.trim_end_matches('\n'), 14., INK).monospace()).wrap());
            });
            continue;
        }
        let mut layout = eframe::egui::text::LayoutJob::default();
        for (line_no, line) in block.trim_matches('\n').split('\n').enumerate() {
            if line_no > 0 {
                layout.append("\n", 0., TextFormat::simple(FontId::proportional(16.), INK));
            }
            let heading =
                line.starts_with("# ") || line.starts_with("## ") || line.starts_with("### ");
            let line = if heading {
                line.trim_start_matches('#').trim_start()
            } else {
                line
            };
            let content = line.strip_prefix("- ").map(|s| format!("•  {s}"));
            for (pos, fragment) in content.as_deref().unwrap_or(line).split('`').enumerate() {
                if pos % 2 == 1 {
                    layout.append(
                        fragment,
                        0.,
                        TextFormat {
                            background: CARD,
                            ..TextFormat::simple(FontId::monospace(14.), BLUE)
                        },
                    );
                } else {
                    for (n, span) in fragment.split("**").enumerate() {
                        let color = if heading || n % 2 == 1 { LILAC } else { INK };
                        let size = if heading { 18. } else { 16. };
                        layout.append(
                            span,
                            0.,
                            TextFormat {
                                line_height: Some(size + 7.),
                                ..TextFormat::simple(FontId::proportional(size), color)
                            },
                        );
                    }
                }
            }
        }
        if !layout.text.is_empty() {
            ui.add(Label::new(layout).wrap());
        }
    }
}

fn turn(
    ui: &mut Ui,
    job: &Job,
    prefs: Preferences,
    logo: &TextureHandle,
    entrance: &mut Entrance,
    preview: bool,
) {
    let now = ui.input(|i| i.time);
    let animate = prefs.motion && !job.id.is_empty() && job.id == entrance.id;
    let age = if animate {
        entrance.bubble.map_or(1., |start| now - start)
    } else {
        1.
    };
    ui.add_space(10.);
    bubble(ui, &job.task, age);
    if !job.attachments.is_empty() {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.add(
                Label::new(text(
                    format!("Tệp  ·  {}", job.attachments.join("  ·  ")),
                    12.,
                    LILAC,
                ))
                .wrap(),
            );
        });
    }
    ui.add_space(7.);
    activity(ui, job, prefs, logo, preview);
    for (index, (title, body)) in job.sections.iter().enumerate() {
        let mut visible = body.as_str();
        if let Some((section, start)) = entrance.reply {
            if animate && index == section {
                visible = reveal(body, now - start);
                if visible.len() == body.len() {
                    entrance.reply = None;
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label(text(title, 13., LILAC).strong());
            if visible.len() < body.len() {
                tick(ui);
                if ui.small_button("Hiện ngay").clicked() {
                    entrance.reply = None;
                    visible = body;
                }
            }
        });
        response_text(ui, visible);
        if visible.len() < body.len() {
            ui.label(text("●", 12., LILAC));
        } else if !preview {
            let key = ui.id().with(("copied", &job.id, index));
            let copied = ui
                .data(|d| d.get_temp::<f64>(key))
                .is_some_and(|until| now < until);
            if ui
                .add(
                    Button::new(text(
                        if copied {
                            "Đã sao chép"
                        } else {
                            "Sao chép"
                        },
                        12.,
                        MUTED,
                    ))
                    .frame(false),
                )
                .clicked()
            {
                ui.ctx().copy_text(body.clone());
                ui.data_mut(|d| d.insert_temp(key, now + 1.5));
                ui.ctx().request_repaint_after(Duration::from_millis(1500));
            }
        }
    }
    if !job.error.is_empty() {
        ui.add(Label::new(text(&job.error, 14., GOLD)).wrap());
    }
    ui.add_space(12.);
}

impl Conversation {
    pub fn new(ctx: &Context) -> Self {
        Self {
            preview: std::env::args()
                .any(|a| a == "--chat-preview")
                .then(|| ctx.input(|i| i.time)),
            entrance: Entrance::default(),
        }
    }
    pub fn open(&self) -> bool {
        self.preview.is_some()
    }
    pub fn header(&mut self, ui: &mut Ui, prefs: Preferences) {
        let label = if ui.available_width() < 460. {
            "Thinking"
        } else if prefs.detail {
            "Thinking · Đầy đủ"
        } else {
            "Thinking · Ngắn gọn"
        };
        if ui
            .button(text(label, 14., LILAC))
            .on_hover_text("Hiển thị tiến độ và hiệu ứng trò chuyện")
            .clicked()
        {
            self.preview = Some(ui.input(|i| i.time));
        }
    }
    pub fn observe(&mut self, old: &State, state: &State, now: f64) {
        if old.active != state.active || !state.chat.motion || state.active.is_empty() {
            self.entrance = Entrance::default();
            return;
        }
        let Some(current) = last(state) else {
            self.entrance = Entrance::default();
            return;
        };
        let previous = last(old).filter(|j| j.id == current.id);
        if previous.is_none() {
            self.entrance = Entrance {
                id: current.id.clone(),
                bubble: Some(now),
                reply: None,
            };
        }
        if current.sections.len() > previous.map_or(0, |j| j.sections.len()) {
            self.entrance.id = current.id.clone();
            self.entrance.reply = Some((current.sections.len() - 1, now));
        }
    }
    pub fn feed(&mut self, ui: &mut Ui, state: &State, logo: &TextureHandle) {
        ScrollArea::vertical()
            .id_salt(("chat", &state.active))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().min(800.);
                let margin = ((ui.available_width() - width) / 2.).max(0.);
                ui.horizontal_top(|ui| {
                    if margin > 0. {
                        ui.add_space((margin - ui.spacing().item_spacing.x).max(0.));
                    }
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        for job in state
                            .messages
                            .iter()
                            .chain(state.job.iter().filter(|j| j.session_id == state.active))
                        {
                            ui.push_id(&job.id, |ui| {
                                turn(ui, job, state.chat, logo, &mut self.entrance, false)
                            });
                        }
                    });
                });
            });
    }

    pub fn dialog(&mut self, ctx: &Context, prefs: &mut Preferences, logo: &TextureHandle) -> bool {
        let before = *prefs;
        let now = ctx.input(|i| i.time);
        let mut close = false;
        let modal = Modal::new(Id::new("thinking_settings"))
            .frame(border(SIDE))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 120.).min(660.));
                ui.horizontal(|ui| {
                    ui.label(text("Thinking & trò chuyện", 21., INK).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = super::button(ui, "Đóng", 76., DEEP);
                    });
                });
                ui.label(text("Cách hiển thị tiến độ trong phiên này", 14., MUTED));
                ui.horizontal(|ui| {
                    for (show, name) in [(false, "Ngắn gọn"), (true, "Đầy đủ")] {
                        if ui
                            .add_sized(
                                [112., 32.],
                                Button::new(text(name, 14., INK))
                                    .fill(if prefs.detail == show {
                                        super::PURPLE
                                    } else {
                                        CARD
                                    })
                                    .corner_radius(9),
                            )
                            .clicked()
                        {
                            prefs.detail = show;
                        }
                    }
                    ui.add_space(10.);
                    ui.checkbox(&mut prefs.motion, "Hiệu ứng chuyển động");
                });
                if before != *prefs {
                    self.preview = Some(now);
                }
                ui.label(text(
                    if prefs.detail {
                        "Xem các bước xử lý, thời điểm thực hiện và lượng ngữ cảnh đã chuẩn bị."
                    } else {
                        "Xem thời gian và bước hiện tại. Bấm vào dòng trạng thái để xem thêm."
                    },
                    13.,
                    MUTED,
                ));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(text("XEM THỬ  ·  DỮ LIỆU MẪU", 11., LILAC).strong());
                    if ui.small_button("↻  Phát lại").clicked() {
                        self.preview = Some(now);
                    }
                });
                let start = self.preview.unwrap_or(now);
                let elapsed = (now - start).max(0.);
                let duration = if prefs.motion { elapsed } else { 4.5 };
                let sample = demo(duration);
                let skip_key = Id::new(("instant_demo", start.to_bits()));
                let skip = ctx.data(|d| d.get_temp::<bool>(skip_key)).unwrap_or(false);
                let mut preview = Entrance {
                    id: sample.id.clone(),
                    bubble: Some(start),
                    reply: (!skip).then_some((0, start + 3.5)),
                };
                border(BG).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let h = (ctx.screen_rect().height() - 285.).clamp(235., 395.);
                    ScrollArea::vertical()
                        .id_salt(("chat_demo", start.to_bits()))
                        .max_height(h)
                        .min_scrolled_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.push_id(("demo", start.to_bits()), |ui| {
                                turn(ui, &sample, *prefs, logo, &mut preview, true)
                            });
                        });
                });
                if !skip && preview.reply.is_none() {
                    ctx.data_mut(|d| d.insert_temp(skip_key, true));
                }
                ui.label(text(
                    "Bản xem thử không gọi CLI và không lưu tin nhắn vào lịch sử.",
                    12.,
                    MUTED,
                ));
            });
        if close || modal.should_close() {
            self.preview = None;
        }
        if !prefs.motion {
            self.entrance = Entrance::default();
        }
        before != *prefs
    }
}

fn demo(seconds: f64) -> Job {
    let elapsed_ms = ((seconds * 1000.) as u64).min(3500);
    let timeline: Vec<_> = [
        (0, "Đang chuẩn bị ngữ cảnh dự án"),
        (800, "Đã chuẩn bị 12 tệp · 240 ký tự hội thoại"),
        (1400, "Codex · Rà soát mã"),
        (3500, "Hoàn tất"),
    ]
    .into_iter()
    .filter(|(ms, _)| *ms <= elapsed_ms)
    .map(|(ms, title)| (ms, title.to_owned()))
    .collect();
    let done = elapsed_ms >= 3500;
    let mut job = Job {
        id: "preview".into(),
        mode: "review".into(),
        status: if done { "done" } else { "running" }.into(),
        task: "Haru, kiểm tra giúp Papa phần hiển thị quota nhé.".into(),
        step: timeline.last().unwrap().1.clone(),
        timeline,
        elapsed_ms,
        ..Job::default()
    };
    if done {
        job.sections.push(("Codex · Rà soát mã".into(),"Papa có thể xem **giờ đặt lại** ngay dưới từng thanh quota. Bấm `↻` để cập nhật hạn mức mới nhất.".into()));
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_reveal_keeps_unicode_and_finishes_long_text() {
        let value = "Chào Papa, đây là Haru 💜".repeat(1400);
        let mut size = 0;
        for frame in 0..=72 {
            let part = reveal(&value, frame as f64 / 30.);
            assert!(part.len() >= size && value.starts_with(part));
            size = part.len();
        }
        assert_eq!(value.len(), size);
        assert_eq!(stamp(63100), "01:03");
        assert_eq!(stamp(3703000), "1:01:43");
    }

    #[test]
    fn only_new_replies_animate_in_active_session() {
        let mut chat = Conversation::new(&Context::default());
        let busy = State {
            active: "one".into(),
            job: Some(demo(2.)),
            ..Default::default()
        };
        let mut done = State {
            active: "one".into(),
            messages: vec![demo(4.)],
            ..Default::default()
        };
        chat.observe(&busy, &done, 5.);
        assert_eq!(chat.entrance.reply, Some((0, 5.)));
        chat.observe(&done, &done, 6.);
        assert_eq!(chat.entrance.reply, Some((0, 5.)));
        chat.observe(&State::default(), &done, 7.);
        assert!(chat.entrance.reply.is_none());
        done.chat.motion = false;
        chat.observe(&busy, &done, 8.);
        assert!(chat.entrance.reply.is_none());
    }

    #[test]
    fn chat_renders_compact_full_and_history_without_timeline() {
        let ctx = Context::default();
        let logo = ctx.load_texture(
            "test",
            ColorImage::new([2, 2], LILAC),
            TextureOptions::LINEAR,
        );
        let mut chat = Conversation::new(&ctx);
        let mut state = State {
            active: "one".into(),
            ..Default::default()
        };
        let mut active = demo(2.);
        active.session_id = state.active.clone();
        state.job = Some(active);
        state.messages.push(Job {
            id: "old".into(),
            task: "Đọc giúp Papa".into(),
            status: "done".into(),
            sections: vec![("Haru".into(), "Xin chào".into())],
            ..Default::default()
        });
        for detail in [false, true] {
            state.chat = Preferences {
                detail,
                motion: false,
            };
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640., 540.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| chat.feed(ui, &state, &logo));
                },
            );
            let labels: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text()),
                    _ => None,
                })
                .collect();
            assert!(labels.contains(&"Xin chào"));
            assert!(labels.contains(&"Codex · Rà soát mã"));
            assert_eq!(labels.iter().any(|s| s.contains("12 tệp")), detail);
        }
    }
}
