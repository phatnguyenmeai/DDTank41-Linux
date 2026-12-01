use std::collections::{BTreeMap, HashMap};

use ddtank_data::GameData;
use ddtank_proto::{bag_type, InventoryItem, InventoryUpdate};
use eframe::egui;

use crate::avatar::IconCache;
use crate::worker::{NetCommand, NetWorker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopCurrencyFilter {
    All,
    Gold,
    Money,
    GiftToken,
}

#[derive(Default)]
pub struct InventoryState {
    pub bags: HashMap<i32, BTreeMap<i32, InventoryItem>>,
    pub shop_search: String,
    pub shop_filter: Option<ShopCurrencyFilter>,
    pub last_strengthen_msg: String,
}

impl InventoryState {
    pub fn apply_update(&mut self, upd: InventoryUpdate) {
        let bag = self.bags.entry(upd.bag_type).or_default();
        for (slot, item) in upd.slots {
            match item {
                Some(it) => {
                    bag.insert(slot, it);
                }
                None => {
                    bag.remove(&slot);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.bags.clear();
    }

    fn item_name<'a>(tpl_id: i32, data: Option<&'a GameData>) -> &'a str {
        data.and_then(|d| d.items.get(&tpl_id))
            .map(|t| t.name.as_str())
            .unwrap_or("Vật phẩm")
    }

    fn draw_icon(
        ui: &mut egui::Ui,
        tpl_id: i32,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
        worker: &NetWorker,
    ) {
        if let Some(t) = data.and_then(|d| d.items.get(&tpl_id)) {
            if let Some(tex) = icons.get_or_request(t.template_id, t.category_id, &t.pic, male, worker) {
                ui.image((tex.id(), egui::Vec2::new(22.0, 22.0)));
            }
        }
    }

    pub fn ui_bag(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
    ) {
        let equip_bag = self.bags.get(&bag_type::EQUIP).cloned().unwrap_or_default();
        let prop_bag = self.bags.get(&bag_type::PROP).cloned().unwrap_or_default();

        ui.columns(2, |cols| {
            cols[0].strong("Đang trang bị (ô 0–30):");
            egui::ScrollArea::vertical()
                .id_salt("equipped_scroll")
                .max_height(260.0)
                .show(&mut cols[0], |ui| {
                    let mut any = false;
                    for (&slot, item) in equip_bag.range(0..=30) {
                        any = true;
                        let name = Self::item_name(item.template_id, data);
                        ui.horizontal(|ui| {
                            Self::draw_icon(ui, item.template_id, data, icons, male, worker);
                            ui.label(format!(
                                "[Ô {slot}] {name} (+{})",
                                item.strengthen_level
                            ));
                            if ui.small_button("Tháo").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::EQUIP as u8,
                                    to_place: -1,
                                    count: item.count,
                                });
                            }
                            if ui.small_button("Rèn").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::STORE as u8,
                                    to_place: 5,
                                    count: 1,
                                });
                            }
                        });
                    }
                    if !any {
                        ui.label("(Chưa mặc trang bị nào)");
                    }
                });

            cols[1].strong("Túi trang bị & đạo cụ:");
            egui::ScrollArea::vertical()
                .id_salt("bag_items_scroll")
                .max_height(260.0)
                .show(&mut cols[1], |ui| {
                    for (&slot, item) in equip_bag.range(31..) {
                        let name = Self::item_name(item.template_id, data);
                        ui.horizontal(|ui| {
                            Self::draw_icon(ui, item.template_id, data, icons, male, worker);
                            ui.label(format!(
                                "[TB {slot}] {name} (+{}) x{}",
                                item.strengthen_level, item.count
                            ));
                            if ui.small_button("Mặc").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::EQUIP as u8,
                                    to_place: -1,
                                    count: item.count,
                                });
                            }
                            if ui.small_button("Rèn").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::STORE as u8,
                                    to_place: 5,
                                    count: 1,
                                });
                            }
                        });
                    }
                    ui.separator();
                    for (&slot, item) in &prop_bag {
                        let name = Self::item_name(item.template_id, data);
                        ui.horizontal(|ui| {
                            Self::draw_icon(ui, item.template_id, data, icons, male, worker);
                            ui.label(format!("[ĐC {slot}] {name} x{}", item.count));
                            if ui.small_button("Đặt đá rèn").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::PROP as u8,
                                    place: slot,
                                    to_bag: bag_type::STORE as u8,
                                    to_place: 0,
                                    count: 1,
                                });
                            }
                        });
                    }
                });
        });
    }

    pub fn ui_shop(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
    ) {
        let Some(data) = data else {
            ui.label("Đang tải ShopItemList.xml...");
            return;
        };

        let filter = self.shop_filter.get_or_insert(ShopCurrencyFilter::All);
        ui.horizontal(|ui| {
            ui.label("Tiền tệ:");
            ui.selectable_value(filter, ShopCurrencyFilter::All, "Tất cả");
            ui.selectable_value(filter, ShopCurrencyFilter::Gold, "Vàng");
            ui.selectable_value(filter, ShopCurrencyFilter::Money, "Xu");
            ui.selectable_value(filter, ShopCurrencyFilter::GiftToken, "Lễ kim");
            ui.separator();
            ui.label("Tìm:");
            ui.text_edit_singleline(&mut self.shop_search);
        });
        ui.separator();

        let active_filter = *filter;
        let q = self.shop_search.to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("shop_scroll")
            .max_height(280.0)
            .show(ui, |ui| {
                let mut shown = 0;
                for s in &data.shop_items {
                    let matches_curr = match active_filter {
                        ShopCurrencyFilter::All => true,
                        ShopCurrencyFilter::Gold => s.a_price1 == -2,
                        ShopCurrencyFilter::Money => s.a_price1 == -1,
                        ShopCurrencyFilter::GiftToken => s.a_price1 == -4,
                    };
                    if !matches_curr {
                        continue;
                    }
                    let name = data
                        .items
                        .get(&s.template_id)
                        .map(|t| t.name.as_str())
                        .unwrap_or("Vật phẩm");
                    if !q.is_empty() && !name.to_lowercase().contains(&q) {
                        continue;
                    }
                    let curr_label = match s.a_price1 {
                        -1 => "Xu",
                        -2 => "Vàng",
                        -3 => "Huân chương",
                        -4 => "Lễ kim",
                        _ => "Khác",
                    };
                    ui.horizontal(|ui| {
                        Self::draw_icon(ui, s.template_id, Some(data), icons, male, worker);
                        ui.strong(name);
                        ui.label(format!("— {} {} (Shop #{})", s.a_value1, curr_label, s.shop_id));
                        if ui.small_button("Mua").clicked() {
                            worker.send(NetCommand::BuyGoods {
                                goods_id: s.id,
                                buy_option: 1,
                                dress: false,
                            });
                        }
                    });
                    shown += 1;
                    if shown >= 50 {
                        break;
                    }
                }
                if shown == 0 {
                    ui.label("Không tìm thấy vật phẩm phù hợp.");
                }
            });
    }

    pub fn ui_forge(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
    ) {
        let store_bag = self.bags.get(&bag_type::STORE).cloned().unwrap_or_default();
        ui.heading("Tiệm Rèn — Cường hoá trang bị");
        ui.label("Chọn trang bị từ tab 'Túi đồ' bấm [Rèn] (ô 5), và chọn Đá Cường Hoá bấm [Đặt đá rèn] (ô 0).");
        ui.separator();

        if let Some(target) = store_bag.get(&5) {
            let name = Self::item_name(target.template_id, data);
            ui.horizontal(|ui| {
                Self::draw_icon(ui, target.template_id, data, icons, male, worker);
                ui.strong(format!("Trang bị (ô 5): {name} (+{})", target.strengthen_level));
                if ui.button("Trả về túi").clicked() {
                    worker.send(NetCommand::MoveItem {
                        bag: bag_type::STORE as u8,
                        place: 5,
                        to_bag: bag_type::EQUIP as u8,
                        to_place: -1,
                        count: 1,
                    });
                }
            });
        } else {
            ui.label("Trang bị (ô 5): [Trống]");
        }

        for slot in 0..=2 {
            if let Some(stone) = store_bag.get(&slot) {
                let name = Self::item_name(stone.template_id, data);
                ui.horizontal(|ui| {
                    Self::draw_icon(ui, stone.template_id, data, icons, male, worker);
                    ui.label(format!("Đá (ô {slot}): {name} x{}", stone.count));
                    if ui.small_button("Trả về túi").clicked() {
                        worker.send(NetCommand::MoveItem {
                            bag: bag_type::STORE as u8,
                            place: slot,
                            to_bag: bag_type::PROP as u8,
                            to_place: -1,
                            count: stone.count,
                        });
                    }
                });
            }
        }

        ui.add_space(8.0);
        let ready = store_bag.contains_key(&5) && (0..=2).any(|s| store_bag.contains_key(&s));
        if ui
            .add_enabled(ready, egui::Button::new("Cường hoá!"))
            .clicked()
        {
            worker.send(NetCommand::StrengthenItem {
                is_consortia: false,
            });
        }
        if !self.last_strengthen_msg.is_empty() {
            ui.label(&self.last_strengthen_msg);
        }
    }
}
