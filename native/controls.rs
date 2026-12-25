use super::{text, Cli, Quota, GOLD, INK, LILAC, MUTED};
use eframe::egui::*;
use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn plan_label(info: Option<&Cli>) -> (&str, bool) {
    match info {
        None => ("Đang kiểm tra…", false),
        Some(c) if c.logged_in == Some(false) => ("Chưa đăng nhập", false),
        Some(c) if !c.installed => ("Chưa kết nối", false),
        Some(c) if c.plan.is_empty() => ("Chưa rõ gói", false),
        Some(c) => (&c.plan, true),
    }
}

pub fn plan_row(ui: &mut Ui, provider: &str, info: Option<&Cli>, color: Color32) {
    let (plan, known) = plan_label(info);
    let accent = if known { color } else { MUTED };
    let tooltip = match (provider, known) {
        ("Antigravity", true) => {
            format!("Antigravity · {plan}\nGói dùng cho Gemini và nhóm Claude + GPT.")
        }
        ("ChatGPT", true) => {
            format!("ChatGPT {plan}\nGói của không gian đang đăng nhập trong Codex.")
        }
        (_, false) if info.is_some_and(|c| c.logged_in == Some(true)) => {
            "CLI chưa trả tên gói. Bấm ↻ để kiểm tra lại.".to_owned()
        }
        _ => format!("{provider} · {plan}"),
    };
    let row = ui.horizontal(|ui| {
        ui.label(text(provider, 13., INK).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            Frame::new()
                .fill(accent.gamma_multiply(0.11))
                .corner_radius(7)
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.add(Label::new(text(plan, 12., accent).strong()).truncate());
                });
        });
    });
    row.response.on_hover_text(tooltip);
}

pub fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn countdown(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    match minutes {
        0 => "Đến hạn".into(),
        1..60 => format!("Còn {minutes}p"),
        60..1440 => format!("Còn {}g {:02}p", minutes / 60, minutes % 60),
        _ => format!("Còn {}n {}g", minutes / 1440, minutes / 60 % 24),
    }
}

pub fn reset_line(ui: &mut Ui, q: &Quota, now: u64) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 15.), Sense::hover());
    let mut label = "Chưa có giờ đặt lại".to_owned();
    if !q.reset.is_empty() {
        label = format!("Đặt lại {}", q.reset);
        response.on_hover_text("Giờ địa phương trên máy · ngày/tháng");
    }
    let font = FontId::proportional(11.5);
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        font.clone(),
        MUTED,
    );
    if let Some(when) = q.reset_at {
        let left = when.saturating_sub(now);
        ui.painter().text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            countdown(left),
            font,
            if left < 3600 { GOLD } else { LILAC },
        );
        if left > 0 {
            ui.ctx()
                .request_repaint_after(Duration::from_secs((left - 1) % 60 + 1));
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Reasoning {
    fast: bool,
    levels: Vec<String>,
    default: String,
}

fn label(id: &str) -> &str {
    match id {
        "" => "Mặc định",
        "none" => "Tắt",
        "minimal" => "Tối thiểu",
        "low" => "Thấp",
        "medium" => "Vừa",
        "high" => "Cao",
        "xhigh" => "Rất cao",
        "max" => "Tối đa",
        "ultra" => "Siêu cao",
        "persistent" => "Kiên trì",
        other => other,
    }
}

fn resolve<'a>(cli: &'a Cli, model: &'a str) -> Option<(&'a str, &'a Reasoning)> {
    let id = if model.is_empty() {
        &cli.default_model
    } else {
        model
    };
    cli.reasoning
        .get(id)
        .filter(|r| !r.levels.is_empty())
        .map(|r| (id, r))
}

pub fn fast_picker(ui: &mut Ui, cli: Option<&Cli>, model: &mut String, fast: &mut bool) {
    let default = cli.map_or("", |c| c.default_model.as_str());
    let key = if model.is_empty() {
        default
    } else {
        model.as_str()
    };
    let supported = cli
        .and_then(|c| c.reasoning.get(key))
        .is_some_and(|r| r.fast);
    let caption = if *fast && !supported {
        "⚡ Tắt Fast"
    } else {
        "⚡ Fast"
    };
    if ui.add_enabled(supported || *fast, Button::new(text(caption,13.,if *fast {GOLD} else {INK})).selected(*fast))
        .on_hover_text("Bật để yêu cầu Fast cho Codex trong phiên này. Có thể tốn thêm quota. Tắt để dùng tốc độ mặc định của CLI.")
        .on_disabled_hover_text("CLI chưa báo hỗ trợ Fast cho mô hình này.")
        .clicked() {
        *fast = !*fast;
        if *fast && model.is_empty() { *model = default.to_owned(); }
    }
}

pub fn effort_picker(ui: &mut Ui, cli: Option<&Cli>, model: &mut String, effort: &mut String) {
    let choices = cli.and_then(|c| resolve(c, model));
    let selected = if effort.is_empty() || choices.is_some_and(|(_, r)| r.levels.contains(effort)) {
        label(effort)
    } else {
        "Chọn lại"
    };
    let mut next = None;
    ui.add_enabled_ui(choices.is_some() || !effort.is_empty(), |ui| {
        ComboBox::from_id_salt("codex-effort")
            .width(187.)
            .selected_text(text(format!("Nỗ lực  ·  {selected}"), 13., LILAC))
            .show_ui(ui, |ui| {
                ui.set_min_width(232.);
                ui.label(text("NỖ LỰC TƯ DUY CỦA CODEX", 11., MUTED).strong());
                if let Some((id, _)) = choices {
                    ui.label(text(id, 13., LILAC));
                }
                ui.separator();
                if ui
                    .selectable_label(effort.is_empty(), "Mặc định của CLI")
                    .clicked()
                {
                    next = Some(String::new());
                }
                if let Some((_, caps)) = choices {
                    for level in &caps.levels {
                        let default = if level == &caps.default {
                            "  ·  mặc định model"
                        } else {
                            ""
                        };
                        let title = format!("{}  ·  {level}{default}", label(level));
                        if ui
                            .selectable_label(level == effort, text(title, 14., INK))
                            .clicked()
                        {
                            next = Some(level.clone());
                        }
                    }
                }
            })
            .response
            .on_hover_text(
                "Điều chỉnh mức tư duy của Codex trong phiên này. Mặc định giữ cấu hình CLI.",
            )
            .on_disabled_hover_text(
                "Chọn mô hình Codex có hỗ trợ mức tư duy hoặc làm mới danh sách.",
            );
    });
    if let Some(level) = next {
        if !level.is_empty() && model.is_empty() {
            if let Some((id, _)) = choices {
                *model = id.to_owned();
            }
        }
        *effort = level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_badges_show_current_status_without_stale_tier() {
        let mut cli: Cli = serde_json::from_value(serde_json::json!({
            "version": "1", "installed": true, "logged_in": true, "hint": "", "plan": "Google AI Pro"
        })).unwrap();
        assert_eq!(plan_label(Some(&cli)), ("Google AI Pro", true));
        cli.logged_in = Some(false);
        assert_eq!(plan_label(Some(&cli)), ("Chưa đăng nhập", false));
        cli.logged_in = Some(true);
        cli.plan.clear();
        assert_eq!(plan_label(Some(&cli)), ("Chưa rõ gói", false));
        cli.installed = false;
        assert_eq!(plan_label(Some(&cli)), ("Chưa kết nối", false));
    }

    #[test]
    fn local_countdown_boundaries() {
        assert_eq!(countdown(0), "Đến hạn");
        assert_eq!(countdown(1), "Còn 1p");
        assert_eq!(countdown(3600), "Còn 1g 00p");
        assert_eq!(countdown(3899), "Còn 1g 05p");
        assert_eq!(countdown(176400), "Còn 2n 1g");
    }

    #[test]
    fn effort_levels_follow_model_and_default() {
        let cli: Cli = serde_json::from_value(serde_json::json!({
            "version":"1","hint":"","default_model":"one",
            "reasoning":{"one":{"levels":["low","high"],"default":"low"},
            "two":{"levels":["medium"]},"three":{"levels":[]}}
        }))
        .unwrap();
        assert_eq!(resolve(&cli, "").unwrap().0, "one");
        assert_eq!(resolve(&cli, "two").unwrap().1.levels, ["medium"]);
        assert!(resolve(&cli, "three").is_none());
        assert!(resolve(&cli, "missing").is_none());
        assert_eq!(label("medium"), "Vừa");
        assert_eq!(label("future"), "future");
    }

    #[test]
    fn choosing_effort_with_cli_default_selects_the_advertised_model() {
        let cli: Cli = serde_json::from_value(serde_json::json!({
            "version":"1","hint":"","default_model":"one",
            "reasoning":{"one":{"levels":["low","medium","high","xhigh","max","ultra","persistent"],"default":"low"}}
        })).unwrap();
        let ctx = Context::default();
        let mut model = String::new();
        let mut effort = String::new();
        let mut draw = |events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.add_space(410.);
                    ui.horizontal(|ui| effort_picker(ui, Some(&cli), &mut model, &mut effort));
                });
            })
        };
        let find = |frame: &FullOutput, value: &str| {
            frame
                .shapes
                .iter()
                .find_map(|item| {
                    if let Shape::Text(t) = &item.shape {
                        if t.galley.text().contains(value) {
                            return Some(t.pos + t.galley.size() * 0.5);
                        }
                    }
                    None
                })
                .expect("Visible option")
        };
        for value in ["Nỗ lực", "persistent"] {
            let frame = draw(vec![]);
            let pos = find(&frame, value);
            assert!((0.0..640.).contains(&pos.y));
            for pressed in [true, false] {
                draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        }
        assert_eq!(model, "one");
        assert_eq!(effort, "persistent");
    }
}
