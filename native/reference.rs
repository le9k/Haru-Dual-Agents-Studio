use super::{border, button, text, CARD, DEEP, INK, LILAC, MUTED, SIDE};
use eframe::egui::*;
use serde::Deserialize;

type Entries = Vec<(String, String)>;

#[derive(Default, Deserialize)]
pub struct Reference {
    rules: Entries,
    commands: Entries,
    instructions: Entries,
}

#[derive(Default)]
pub struct Reader {
    pub panel: super::design::Panel,
    pub open: bool,
    pub data: Option<Reference>,
    tab: usize,
    rule: Option<usize>,
    query: String,
    copied: Option<(String, f64)>,
}

fn matches_query(title: &str, body: &str, query: &str) -> bool {
    query.is_empty() || title.to_lowercase().contains(query) || body.to_lowercase().contains(query)
}

fn markdown(ui: &mut Ui, block: &str) {
    for line in block.trim().lines() {
        let line = line.trim();
        if line.is_empty() {
            ui.add_space(3.);
        } else if line.starts_with('#') {
            ui.add_space(4.);
            ui.label(text(line.trim_start_matches('#').trim(), 16., LILAC).strong());
        } else {
            let clean = line.replace("**", "").replace('`', "");
            let display = clean
                .strip_prefix("- ")
                .map_or_else(|| clean.clone(), |line| format!("•  {line}"));
            ui.add(Label::new(text(display, 14., INK)).wrap());
        }
    }
}

impl Reader {
    pub fn general(&mut self) {
        self.tab = 3;
        self.open = true;
    }
    fn header(&mut self, ui: &mut Ui) -> bool {
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.label(text("Cài đặt", 23., INK).strong());
            ui.label(text(" /  Haru Studio", 15., MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, "Đóng", 78., DEEP) {
                    self.open = false;
                }
                if self.tab < 3 {
                    reload = button(ui, "↻   Đọc lại", 105., CARD);
                }
            });
        });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            for (i, title) in [
                (3, "Dự án"),
                (4, "Token"),
                (5, "Hình nền"),
                (0, "Quy tắc"),
                (1, "Lệnh CLI"),
                (2, "Chỉ dẫn AI"),
            ] {
                if ui
                    .selectable_label(
                        i == self.tab,
                        text(title, 15., if i == self.tab { LILAC } else { INK }),
                    )
                    .clicked()
                {
                    self.tab = i;
                    self.query.clear();
                }
            }
        });
        ui.separator();
        if self.tab >= 3 {
            return reload;
        }
        ui.label(text(
            [
                "Quy tắc từ hai tệp dự án đã được lọc thông tin nhạy cảm. Bấm Đọc lại để cập nhật.",
                "Dùng PowerShell tại thư mục dự án. Nút Sao chép chỉ lưu lệnh vào bộ nhớ tạm.",
                "Đây là những chỉ dẫn Studio gửi kèm yêu cầu cho từng chế độ.",
            ][self.tab],
            13.,
            MUTED,
        ));
        if self.tab == 0 {
            if let Some(data) = self.data.as_ref() {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.rule, None, "Tất cả");
                    for (index, (path, _)) in data.rules.iter().enumerate() {
                        let name = path.rsplit('/').next().unwrap_or(path);
                        ui.selectable_value(&mut self.rule, Some(index), name);
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .desired_width(ui.available_width() - 58.)
                    .margin(Margin::symmetric(10, 7))
                    .hint_text("Tìm trong thẻ này…"),
            );
            if ui.small_button("Xóa").clicked() {
                self.query.clear();
            }
        });
        reload
    }

    fn entries(&mut self, ui: &mut Ui) {
        let Some(data) = self.data.as_ref() else {
            ui.spinner();
            return;
        };
        let entries = match self.tab {
            0 => &data.rules,
            1 => &data.commands,
            _ => &data.instructions,
        };
        let search = self.query.trim().to_lowercase();
        let h = (ui.ctx().screen_rect().height() - 282.).clamp(210., 535.)
            + if self.tab == 0 { 0. } else { 27. };
        let mut scroll = ScrollArea::vertical()
            .id_salt(("reference", self.tab, self.rule, &search))
            .min_scrolled_height(h)
            .max_height(h)
            .auto_shrink([false, false]);
        if ui.input(|input| input.key_pressed(Key::Home) && input.modifiers.ctrl) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            let mut count = 0;
            for (index, (title, body)) in entries.iter().enumerate() {
                if self.tab == 0 && self.rule.is_some_and(|current| current != index) {
                    continue;
                }
                if !matches_query(title, body, &search) {
                    continue;
                }
                count += 1;
                border(CARD).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(text(title, 14., LILAC).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let now = ui.input(|i| i.time);
                            let copied = self
                                .copied
                                .as_ref()
                                .is_some_and(|(key, until)| key == title && now < *until);
                            let label = if copied {
                                "Đã sao chép"
                            } else if self.tab == 0 {
                                "Sao chép tệp"
                            } else {
                                "Sao chép"
                            };
                            if ui.small_button(label).clicked() {
                                ui.ctx().copy_text(body.clone());
                                self.copied = Some((title.clone(), now + 1.8));
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_millis(1800));
                            }
                        });
                    });
                    if self.tab == 0 {
                        for part in body
                            .split("\n\n")
                            .filter(|part| matches_query(title, part, &search))
                        {
                            markdown(ui, part);
                        }
                    } else {
                        let label = text(body, 14., INK);
                        ui.add(
                            Label::new(if self.tab == 1 {
                                label.monospace()
                            } else {
                                label
                            })
                            .wrap(),
                        );
                    }
                });
            }
            if count == 0 {
                ui.label(text("Không tìm thấy nội dung phù hợp.", 15., MUTED));
            }
        });
    }

    pub fn show(&mut self, ctx: &Context) -> bool {
        let modal = Modal::new(Id::new("studio_reference"))
            .frame(border(SIDE))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 108.).min(840.));
                let reload = self.header(ui);
                if self.tab >= 3 {
                    self.panel.show(ui, self.tab);
                } else {
                    self.entries(ui);
                }
                reload
            });
        if modal.should_close() {
            self.open = false;
        }
        modal.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_area_keeps_its_height_in_a_small_initial_modal() {
        let ctx = Context::default();
        let mut reader = Reader {
            data: Some(Reference::default()),
            ..Reader::default()
        };
        for height in [640., 800.] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., height))),
                ..RawInput::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let initial = Rect::from_min_size(ui.min_rect().min, vec2(840., 64.));
                    let mut panel = ui.new_child(UiBuilder::new().max_rect(initial));
                    reader.entries(&mut panel);
                    assert!((panel.min_size().y - (height - 282.)).abs() < 1.);
                });
            });
        }
    }

    #[test]
    fn reader_filters_and_renders_all_tabs() {
        assert!(matches_query("Quy tắc dự án", "Dùng CLI", "quy tắc"));
        assert!(matches_query("CLI", "AGY MODELS", "agy models"));
        assert!(!matches_query("X", "Y", "other"));
        let ctx = Context::default();
        let entries = vec![("Mục".into(), "## Header\n\n- **Rule**".into())];
        let mut reader = Reader {
            open: true,
            data: Some(Reference {
                rules: entries.clone(),
                commands: entries.clone(),
                instructions: entries,
            }),
            ..Reader::default()
        };
        for tab in 0..3 {
            reader.tab = tab;
            let out = ctx.run(RawInput::default(), |ctx| {
                assert!(!reader.show(ctx));
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
