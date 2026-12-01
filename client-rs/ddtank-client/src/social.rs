use std::collections::BTreeMap;

use ddtank_data::GameData;
use ddtank_net::MailEntry;
use ddtank_proto::QuestProgress;
use eframe::egui;

use crate::worker::{NetCommand, NetWorker};

#[derive(Default)]
pub struct SocialState {
    pub mails: Vec<MailEntry>,
    pub quests: BTreeMap<i32, QuestProgress>,
}

impl SocialState {
    pub fn clear(&mut self) {
        self.mails.clear();
        self.quests.clear();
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

    pub fn ui_mail(&mut self, ui: &mut egui::Ui, worker: &NetWorker) {
        ui.horizontal(|ui| {
            ui.heading(format!("Hòm thư ({} thư)", self.mails.len()));
            if ui.button("Làm mới").clicked() {
                worker.send(NetCommand::RefreshMail);
            }
        });
        ui.separator();

        if self.mails.is_empty() {
            ui.label("Hòm thư trống. Bấm 'Làm mới' để kiểm tra thư mới (ví dụ đồ gửi từ Admin SendMail).");
            return;
        }

        let mails = self.mails.clone();
        egui::ScrollArea::vertical()
            .id_salt("mail_scroll")
            .max_height(300.0)
            .show(ui, |ui| {
                for m in mails {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&m.title);
                            ui.label(format!("— từ {} ({})", m.sender, m.send_time));
                        });
                        if !m.content.is_empty() {
                            ui.label(&m.content);
                        }
                        ui.horizontal(|ui| {
                            if m.gold > 0 {
                                ui.label(format!("Vàng: {}", m.gold));
                            }
                            if m.money > 0 {
                                ui.label(format!("Xu: {}", m.money));
                            }
                            if m.has_annex {
                                ui.label("[Có vật phẩm đính kèm]");
                            }
                            if m.gold > 0 || m.money > 0 || m.has_annex {
                                if ui.button("Nhận tất cả").clicked() {
                                    worker.send(NetCommand::ClaimMail { mail_id: m.id });
                                }
                            }
                            if ui.small_button("Xoá").clicked() {
                                worker.send(NetCommand::DeleteMail { mail_id: m.id });
                            }
                        });
                    });
                }
            });
    }

    pub fn ui_quests(&mut self, ui: &mut egui::Ui, worker: &NetWorker, data: Option<&GameData>) {
        ui.heading(format!("Nhiệm vụ đang nhận ({})", self.quests.len()));
        ui.separator();

        if self.quests.is_empty() {
            ui.label("Chưa có nhiệm vụ nào đang hoạt động.");
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("quest_scroll")
            .max_height(300.0)
            .show(ui, |ui| {
                for (&qid, q) in &self.quests {
                    let tpl = data.and_then(|d| d.quests.get(&qid));
                    let title = tpl.map(|t| t.title.as_str()).unwrap_or("Nhiệm vụ");
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(format!("#{qid} {title}"));
                            if q.is_complete {
                                ui.colored_label(egui::Color32::from_rgb(80, 220, 100), "[Hoàn thành]");
                                if ui.button("Nhận thưởng").clicked() {
                                    worker.send(NetCommand::FinishQuest { quest_id: qid });
                                }
                            } else {
                                ui.label(format!(
                                    "Tiến độ: [{}, {}, {}, {}]",
                                    q.conditions[0], q.conditions[1], q.conditions[2], q.conditions[3]
                                ));
                            }
                        });
                        if let Some(t) = tpl {
                            if !t.detail.is_empty() {
                                ui.small(&t.detail);
                            }
                            ui.small(format!(
                                "Thưởng: {} GP · {} Vàng · {} Xu",
                                t.reward_gp, t.reward_gold, t.reward_money
                            ));
                        }
                    });
                }
            });
    }
}
