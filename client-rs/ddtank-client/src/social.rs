use std::collections::BTreeMap;

use ddtank_data::GameData;
use ddtank_net::MailEntry;
use ddtank_proto::QuestProgress;
use eframe::egui::{self, Color32, RichText};

use crate::ui_assets::{paint_symbol, UiAtlasCache};
use crate::worker::{NetCommand, NetWorker};

#[derive(Default)]
pub struct SocialState {
    pub mails: Vec<MailEntry>,
    pub quests: BTreeMap<i32, QuestProgress>,
    selected_mail_id: Option<i32>,
    selected_quest_id: Option<i32>,
}

impl SocialState {
    pub fn clear(&mut self) {
        self.mails.clear();
        self.quests.clear();
        self.selected_mail_id = None;
        self.selected_quest_id = None;
    }

    pub fn apply_quests(&mut self, list: Vec<QuestProgress>) {
        for q in list {
            if q.is_exist {
                self.quests.insert(q.quest_id, q);
            } else {
                self.quests.remove(&q.quest_id);
            }
        }
    }

    pub fn ui_mail(&mut self, ui: &mut egui::Ui, worker: &NetWorker, ui_atlas: &UiAtlasCache) {
        let raw_full = ui.available_rect_before_wrap();
        let full_rect = egui::Rect::from_min_size(
            raw_full.min,
            egui::Vec2::new(raw_full.width(), raw_full.height().min(365.0)),
        );
        if paint_symbol(
            ui.painter(),
            ui_atlas,
            "asset.email.personBG",
            full_rect,
            Color32::from_rgba_unmultiplied(255, 255, 255, 70),
        ) {
            ui.painter().rect_filled(
                full_rect,
                6.0,
                Color32::from_rgba_unmultiplied(16, 22, 36, 155),
            );
        }

        ui.horizontal(|ui| {
            ui.strong(
                RichText::new(format!("Hòm thư ({} thư)", self.mails.len()))
                    .size(15.0)
                    .color(Color32::from_rgb(255, 226, 120)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Làm mới").clicked() {
                    worker.send(NetCommand::RefreshMail);
                }
            });
        });
        ui.separator();

        if self.mails.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label("Hòm thư trống. Bấm 'Làm mới' để kiểm tra thư mới.");
            });
            return;
        }

        if self.selected_mail_id.is_none() {
            self.selected_mail_id = self.mails.first().map(|m| m.id);
        }

        let mails = self.mails.clone();
        let mut selected = self.selected_mail_id;

        ui.columns(2, |cols| {
            cols[0].strong("Danh sách thư:");
            egui::ScrollArea::vertical()
                .id_salt("mail_list_scroll")
                .max_height(290.0)
                .show(&mut cols[0], |ui| {
                    for m in &mails {
                        let is_sel = selected == Some(m.id);
                        let badge = if m.has_annex || m.gold > 0 || m.money > 0 {
                            " [Quà]"
                        } else {
                            ""
                        };
                        let label = format!("{}{}\nTừ: {}", m.title, badge, m.sender);
                        if ui.selectable_label(is_sel, label).clicked() {
                            selected = Some(m.id);
                        }
                    }
                });

            cols[1].strong("Nội dung thư:");
            if let Some(m) = mails.iter().find(|m| Some(m.id) == selected) {
                cols[1].group(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.strong(RichText::new(&m.title).color(Color32::from_rgb(255, 232, 150)));
                    ui.small(format!("Người gửi: {} · {}", m.sender, m.send_time));
                    ui.separator();
                    ui.label(if m.content.is_empty() {
                        "(Không có nội dung)"
                    } else {
                        &m.content
                    });
                    ui.add_space(10.0);
                    if m.gold > 0 || m.money > 0 || m.has_annex {
                        let att_rect = ui.available_rect_before_wrap();
                        let att_bg = egui::Rect::from_min_size(
                            att_rect.min,
                            egui::Vec2::new(att_rect.width(), 52.0),
                        );
                        paint_symbol(
                            ui.painter(),
                            ui_atlas,
                            "asset.email.DiamondBg",
                            att_bg,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 110),
                        );
                        ui.group(|ui| {
                            ui.strong("Đính kèm:");
                            ui.horizontal(|ui| {
                                if m.gold > 0 {
                                    ui.label(format!("Vàng: {}", m.gold));
                                }
                                if m.money > 0 {
                                    ui.label(format!("Xu: {}", m.money));
                                }
                                if m.has_annex {
                                    ui.colored_label(
                                        Color32::from_rgb(120, 230, 140),
                                        "Có vật phẩm đính kèm",
                                    );
                                }
                            });
                        });
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if (m.gold > 0 || m.money > 0 || m.has_annex)
                            && ui.button("Nhận tất cả").clicked()
                        {
                            worker.send(NetCommand::ClaimMail { mail_id: m.id });
                        }
                        if ui.button("Xoá thư").clicked() {
                            worker.send(NetCommand::DeleteMail { mail_id: m.id });
                        }
                    });
                });
            }
        });
        self.selected_mail_id = selected;
    }

    pub fn ui_quests(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        ui_atlas: &UiAtlasCache,
    ) {
        ui.strong(
            RichText::new(format!("Nhiệm vụ đang nhận ({})", self.quests.len()))
                .size(15.0)
                .color(Color32::from_rgb(255, 226, 120)),
        );
        ui.separator();

        if self.quests.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label("Chưa có nhiệm vụ nào đang hoạt động.");
            });
            return;
        }

        if self.selected_quest_id.is_none() {
            self.selected_quest_id = self.quests.keys().next().copied();
        }
        let mut selected = self.selected_quest_id;

        ui.columns(2, |cols| {
            let raw_left = cols[0].available_rect_before_wrap();
            let left_rect = egui::Rect::from_min_size(
                raw_left.min,
                egui::Vec2::new(raw_left.width(), raw_left.height().min(320.0)),
            );
            if paint_symbol(
                cols[0].painter(),
                ui_atlas,
                "asset.core.quest.leftBGStyle1",
                left_rect,
                Color32::from_rgba_unmultiplied(255, 255, 255, 115),
            ) {
                cols[0].painter().rect_filled(
                    left_rect,
                    6.0,
                    Color32::from_rgba_unmultiplied(16, 22, 36, 145),
                );
            }
            cols[0].strong("Danh sách nhiệm vụ:");
            egui::ScrollArea::vertical()
                .id_salt("quest_list_scroll")
                .max_height(290.0)
                .show(&mut cols[0], |ui| {
                    for (&qid, q) in &self.quests {
                        let title = data
                            .and_then(|d| d.quests.get(&qid))
                            .map(|t| t.title.as_str())
                            .unwrap_or("Nhiệm vụ");
                        let tag = if q.is_complete { "✔ " } else { "• " };
                        let text = RichText::new(format!("{tag}{title}")).color(if q.is_complete {
                            Color32::from_rgb(100, 235, 120)
                        } else {
                            Color32::from_rgb(245, 238, 220)
                        });
                        if ui.selectable_label(selected == Some(qid), text).clicked() {
                            selected = Some(qid);
                        }
                    }
                });

            cols[1].strong("Chi tiết nhiệm vụ:");
            if let Some(qid) = selected {
                if let Some(q) = self.quests.get(&qid) {
                    let tpl = data.and_then(|d| d.quests.get(&qid));
                    let title = tpl.map(|t| t.title.as_str()).unwrap_or("Nhiệm vụ");
                    cols[1].group(|ui| {
                        ui.set_min_width(ui.available_width());
                        let title_rect = egui::Rect::from_min_size(
                            ui.cursor().min,
                            egui::Vec2::new(ui.available_width(), 24.0),
                        );
                        paint_symbol(
                            ui.painter(),
                            ui_atlas,
                            "asset.core.quest.titleBG",
                            title_rect,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 160),
                        );
                        ui.strong(
                            RichText::new(format!("#{qid} {title}"))
                                .size(14.0)
                                .color(Color32::from_rgb(255, 232, 150)),
                        );
                        ui.separator();
                        if let Some(t) = tpl {
                            if !t.detail.is_empty() {
                                ui.label(&t.detail);
                                ui.add_space(6.0);
                            }
                            ui.group(|ui| {
                                ui.strong("Phần thưởng:");
                                ui.label(format!(
                                    "Kinh nghiệm: +{} GP  ·  Vàng: +{}  ·  Xu: +{}",
                                    t.reward_gp, t.reward_gold, t.reward_money
                                ));
                            });
                        }
                        ui.add_space(6.0);
                        ui.label(format!(
                            "Tiến độ mục tiêu: [{}, {}, {}, {}]",
                            q.conditions[0], q.conditions[1], q.conditions[2], q.conditions[3]
                        ));
                        ui.add_space(8.0);
                        if q.is_complete {
                            if ui
                                .add_sized(
                                    [160.0, 28.0],
                                    egui::Button::new(RichText::new("Nhận thưởng").strong()),
                                )
                                .clicked()
                            {
                                worker.send(NetCommand::FinishQuest { quest_id: qid });
                            }
                        } else {
                            ui.small("Hoàn thành mục tiêu để nhận thưởng.");
                        }
                    });
                }
            }
        });
        self.selected_quest_id = selected;
    }
}
