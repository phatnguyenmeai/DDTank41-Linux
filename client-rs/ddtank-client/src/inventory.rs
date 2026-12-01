use std::collections::{BTreeMap, HashMap};

use ddtank_data::GameData;
use ddtank_proto::{bag_type, InventoryItem, InventoryUpdate, LoginSummary};
use eframe::egui::{self, Color32, RichText, Vec2};

use crate::avatar::{AvatarCache, IconCache};
use crate::ui_assets::{paint_symbol, UiAtlasCache};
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
    selected_bag_item: Option<(i32, i32)>, // (bag_type, slot)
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
        self.selected_bag_item = None;
    }

    fn item_name<'a>(tpl_id: i32, data: Option<&'a GameData>) -> &'a str {
        data.and_then(|d| d.items.get(&tpl_id))
            .map(|t| t.name.as_str())
            .unwrap_or("Vật phẩm")
    }

    fn draw_icon(
        ui: &mut egui::Ui,
        tpl_id: i32,
        size: f32,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
        worker: &NetWorker,
    ) {
        if let Some(t) = data.and_then(|d| d.items.get(&tpl_id)) {
            if let Some(tex) =
                icons.get_or_request(t.template_id, t.category_id, &t.pic, male, worker)
            {
                ui.image((tex.id(), Vec2::splat(size)));
                return;
            }
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 4.0, Color32::from_rgb(36, 48, 72));
    }

    fn draw_item_tile(
        ui: &mut egui::Ui,
        item: &InventoryItem,
        selected: bool,
        data: Option<&GameData>,
        icons: &mut IconCache,
        male: bool,
        worker: &NetWorker,
    ) -> egui::Response {
        let size = Vec2::splat(44.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let painter = ui.painter();
        let bg = if selected {
            Color32::from_rgb(90, 68, 30)
        } else if resp.hovered() {
            Color32::from_rgb(56, 74, 112)
        } else {
            Color32::from_rgb(26, 36, 58)
        };
        let border = if selected {
            Color32::from_rgb(255, 224, 110)
        } else {
            Color32::from_rgb(138, 108, 52)
        };
        painter.rect_filled(rect, 5.0, bg);
        painter.rect_stroke(
            rect,
            5.0,
            egui::Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, border),
            egui::StrokeKind::Inside,
        );

        if let Some(t) = data.and_then(|d| d.items.get(&item.template_id)) {
            if let Some(tex) =
                icons.get_or_request(t.template_id, t.category_id, &t.pic, male, worker)
            {
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
                painter.image(tex.id(), rect.shrink(4.0), uv, Color32::WHITE);
            }
        }
        if item.strengthen_level > 0 {
            painter.text(
                rect.left_top() + Vec2::new(3.0, 2.0),
                egui::Align2::LEFT_TOP,
                format!("+{}", item.strengthen_level),
                egui::FontId::proportional(10.0),
                Color32::from_rgb(255, 226, 100),
            );
        }
        if item.count > 1 {
            painter.text(
                rect.right_bottom() - Vec2::new(3.0, 2.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{}", item.count),
                egui::FontId::proportional(10.0),
                Color32::WHITE,
            );
        }

        let tpl = data.and_then(|d| d.items.get(&item.template_id));
        resp.on_hover_ui(|ui| {
            let name = tpl.map(|t| t.name.as_str()).unwrap_or("Vật phẩm");
            ui.strong(
                RichText::new(format!("{name} (+{})", item.strengthen_level))
                    .color(Color32::from_rgb(255, 226, 120)),
            );
            if let Some(t) = tpl {
                if t.attack + t.defence + t.agility + t.luck > 0 {
                    ui.label(format!(
                        "Công {} · Thủ {} · Nhanh {} · May {}",
                        t.attack, t.defence, t.agility, t.luck
                    ));
                }
                if !t.description.is_empty() {
                    ui.small(&t.description);
                }
            }
        })
    }

    pub fn ui_bag(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        player: Option<&LoginSummary>,
        avatars: &mut AvatarCache,
        icons: &mut IconCache,
        ui_atlas: &UiAtlasCache,
        male: bool,
    ) {
        let equip_bag = self.bags.get(&bag_type::EQUIP).cloned().unwrap_or_default();
        let prop_bag = self.bags.get(&bag_type::PROP).cloned().unwrap_or_default();

        ui.columns(2, |cols| {
            // Left: Character Paper-doll + Equipped gear + Stats with bagandinfo2.swf backdrop
            let raw_left = cols[0].available_rect_before_wrap();
            let left_rect = egui::Rect::from_min_size(
                raw_left.min,
                Vec2::new(raw_left.width(), raw_left.height().min(365.0)),
            );
            if paint_symbol(
                cols[0].painter(),
                ui_atlas,
                "bagAndInfo.info.personalInfoBgAsset",
                left_rect,
                Color32::from_rgba_unmultiplied(255, 255, 255, 190),
            ) {
                cols[0].painter().rect_filled(
                    left_rect,
                    6.0,
                    Color32::from_rgba_unmultiplied(16, 22, 38, 125),
                );
            }
            cols[0].horizontal(|ui| {
                ui.group(|ui| {
                    let style = player.map(|p| p.style.as_str()).unwrap_or("");
                    if let Some(tex) = avatars.get_or_request(style, male, worker) {
                        ui.image((tex.id(), Vec2::new(88.0, 110.0)));
                    } else {
                        ui.allocate_exact_size(Vec2::new(88.0, 110.0), egui::Sense::hover());
                    }
                });
                ui.vertical(|ui| {
                    ui.strong(
                        RichText::new("Thông tin nhân vật")
                            .color(Color32::from_rgb(255, 226, 120)),
                    );
                    if let Some(p) = player {
                        ui.label(format!("Lực chiến: {}", p.fight_power));
                        ui.label(format!("Tấn công: {}", p.attack));
                        ui.label(format!("Phòng thủ: {}", p.defence));
                        ui.label(format!("Nhanh nhẹn: {}", p.agility));
                        ui.label(format!("May mắn: {}", p.luck));
                    }
                });
            });

            cols[0].add_space(6.0);
            cols[0].strong("Đang trang bị (bấm vào ô để chọn):");
            egui::Grid::new("equipped_grid")
                .num_columns(6)
                .spacing([4.0, 4.0])
                .show(&mut cols[0], |ui| {
                    let mut idx = 0;
                    for (&slot, item) in equip_bag.range(0..=30) {
                        let sel = self.selected_bag_item == Some((bag_type::EQUIP, slot));
                        if Self::draw_item_tile(ui, item, sel, data, icons, male, worker).clicked()
                        {
                            self.selected_bag_item = Some((bag_type::EQUIP, slot));
                        }
                        idx += 1;
                        if idx % 6 == 0 {
                            ui.end_row();
                        }
                    }
                });

            // Right: 7-column Bag Grid (Equipment + Props)
            cols[1].strong("Túi trang bị & đạo cụ (7 cột):");
            egui::ScrollArea::vertical()
                .id_salt("bag_grid_scroll")
                .max_height(210.0)
                .show(&mut cols[1], |ui| {
                    egui::Grid::new("bag_items_grid")
                        .num_columns(7)
                        .spacing([4.0, 4.0])
                        .show(ui, |ui| {
                            let mut idx = 0;
                            for (&slot, item) in equip_bag.range(31..) {
                                let sel = self.selected_bag_item == Some((bag_type::EQUIP, slot));
                                if Self::draw_item_tile(ui, item, sel, data, icons, male, worker)
                                    .clicked()
                                {
                                    self.selected_bag_item = Some((bag_type::EQUIP, slot));
                                }
                                idx += 1;
                                if idx % 7 == 0 {
                                    ui.end_row();
                                }
                            }
                            for (&slot, item) in &prop_bag {
                                let sel = self.selected_bag_item == Some((bag_type::PROP, slot));
                                if Self::draw_item_tile(ui, item, sel, data, icons, male, worker)
                                    .clicked()
                                {
                                    self.selected_bag_item = Some((bag_type::PROP, slot));
                                }
                                idx += 1;
                                if idx % 7 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });

            cols[1].separator();
            let raw_action = cols[1].available_rect_before_wrap();
            let action_rect = egui::Rect::from_min_size(
                raw_action.min,
                Vec2::new(raw_action.width(), raw_action.height().min(96.0)),
            );
            if paint_symbol(
                cols[1].painter(),
                ui_atlas,
                "bagAndInfo.bag.bagMoneyInfo",
                action_rect,
                Color32::from_rgba_unmultiplied(255, 255, 255, 130),
            ) {
                cols[1].painter().rect_filled(
                    action_rect,
                    4.0,
                    Color32::from_rgba_unmultiplied(16, 22, 38, 140),
                );
            }
            if let Some((b_type, slot)) = self.selected_bag_item {
                let item_opt = if b_type == bag_type::EQUIP {
                    equip_bag.get(&slot)
                } else {
                    prop_bag.get(&slot)
                };
                if let Some(item) = item_opt {
                    let name = Self::item_name(item.template_id, data);
                    cols[1].horizontal(|ui| {
                        Self::draw_icon(ui, item.template_id, 28.0, data, icons, male, worker);
                        ui.strong(format!("{name} (+{}) x{}", item.strengthen_level, item.count));
                    });
                    cols[1].horizontal(|ui| {
                        if b_type == bag_type::EQUIP && slot <= 30 {
                            if ui.button("Tháo trang bị").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::EQUIP as u8,
                                    to_place: -1,
                                    count: item.count,
                                });
                            }
                            if ui.button("Đưa vào Tiệm Rèn").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::STORE as u8,
                                    to_place: 5,
                                    count: 1,
                                });
                            }
                        } else if b_type == bag_type::EQUIP {
                            if ui.button("Mặc trang bị").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::EQUIP as u8,
                                    to_place: -1,
                                    count: item.count,
                                });
                            }
                            if ui.button("Đưa vào Tiệm Rèn").clicked() {
                                worker.send(NetCommand::MoveItem {
                                    bag: bag_type::EQUIP as u8,
                                    place: slot,
                                    to_bag: bag_type::STORE as u8,
                                    to_place: 5,
                                    count: 1,
                                });
                            }
                        } else if ui.button("Đặt đá vào Tiệm Rèn").clicked() {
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
            } else {
                cols[1].small("Bấm vào một ô vật phẩm để Mặc / Tháo / Đưa vào Tiệm Rèn.");
            }
        });
    }

    pub fn ui_shop(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        player: Option<&LoginSummary>,
        avatars: &mut AvatarCache,
        icons: &mut IconCache,
        ui_atlas: &UiAtlasCache,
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
            ui.add(egui::TextEdit::singleline(&mut self.shop_search).desired_width(170.0));
        });
        ui.separator();

        let active_filter = *filter;
        let q = self.shop_search.to_lowercase();

        ui.horizontal_top(|ui| {
            // Left preview column with shop.swf BodyInfoBg & LeftMoneyPanel
            ui.vertical(|ui| {
                ui.set_width(126.0);
                let body_rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(124.0, 140.0));
                paint_symbol(
                    ui.painter(),
                    ui_atlas,
                    "asset.shop.BodyInfoBg",
                    body_rect,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                );
                ui.group(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.small("Nhân vật");
                        let style = player.map(|p| p.style.as_str()).unwrap_or("");
                        if let Some(tex) = avatars.get_or_request(style, male, worker) {
                            ui.image((tex.id(), Vec2::new(84.0, 105.0)));
                        }
                    });
                });
                ui.add_space(4.0);
                let money_rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(124.0, 48.0));
                if paint_symbol(
                    ui.painter(),
                    ui_atlas,
                    "asset.shop.LeftMoneyPanel",
                    money_rect,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                ) {
                    ui.painter().rect_filled(
                        money_rect,
                        4.0,
                        Color32::from_rgba_unmultiplied(14, 20, 34, 165),
                    );
                }
                ui.group(|ui| {
                    ui.vertical_centered(|ui| {
                        if let Some(p) = player {
                            ui.small(
                                RichText::new(format!("Vàng: {}", p.gold))
                                    .color(Color32::from_rgb(255, 224, 110)),
                            );
                            ui.small(
                                RichText::new(format!("Xu: {}", p.money))
                                    .color(Color32::from_rgb(130, 225, 255)),
                            );
                        }
                    });
                });
            });

            // Right 2-column product card grid with shop.swf RightViewBg clamped to scroll height
            let raw_right = ui.available_rect_before_wrap();
            let right_rect = egui::Rect::from_min_size(
                raw_right.min,
                Vec2::new(raw_right.width(), 292.0),
            );
            if paint_symbol(
                ui.painter(),
                ui_atlas,
                "asset.shop.RightViewBg",
                right_rect,
                Color32::from_rgba_unmultiplied(255, 255, 255, 150),
            ) {
                ui.painter().rect_filled(
                    right_rect,
                    6.0,
                    Color32::from_rgba_unmultiplied(14, 20, 34, 130),
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("shop_scroll")
                .max_height(290.0)
                .show(ui, |ui| {
                    let mut shown = 0;
                    egui::Grid::new("shop_cards_grid")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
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
                                ui.group(|ui| {
                                    ui.set_min_width(245.0);
                                    ui.horizontal(|ui| {
                                        Self::draw_icon(
                                            ui,
                                            s.template_id,
                                            36.0,
                                            Some(data),
                                            icons,
                                            male,
                                            worker,
                                        );
                                        ui.vertical(|ui| {
                                            ui.strong(
                                                RichText::new(name)
                                                    .color(Color32::from_rgb(255, 232, 150)),
                                            );
                                            ui.small(format!("{} {}", s.a_value1, curr_label));
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.button("Mua").clicked() {
                                                    worker.send(NetCommand::BuyGoods {
                                                        goods_id: s.id,
                                                        buy_option: 1,
                                                        dress: false,
                                                    });
                                                }
                                            },
                                        );
                                    });
                                });
                                shown += 1;
                                if shown % 2 == 0 {
                                    ui.end_row();
                                }
                                if shown >= 40 {
                                    break;
                                }
                            }
                        });
                    if shown == 0 {
                        ui.label("Không tìm thấy vật phẩm phù hợp.");
                    }
                });
        });
    }

    pub fn ui_forge(
        &mut self,
        ui: &mut egui::Ui,
        worker: &NetWorker,
        data: Option<&GameData>,
        icons: &mut IconCache,
        ui_atlas: &UiAtlasCache,
        male: bool,
    ) {
        let raw_full = ui.available_rect_before_wrap();
        let full_rect = egui::Rect::from_min_size(
            raw_full.min,
            Vec2::new(raw_full.width(), raw_full.height().min(370.0)),
        );
        if paint_symbol(
            ui.painter(),
            ui_atlas,
            "asset.store.strengthBG",
            full_rect,
            Color32::from_rgba_unmultiplied(255, 255, 255, 230),
        ) {
            ui.painter().rect_filled(
                full_rect,
                6.0,
                Color32::from_rgba_unmultiplied(12, 16, 28, 100),
            );
        }

        let store_bag = self.bags.get(&bag_type::STORE).cloned().unwrap_or_default();
        ui.vertical_centered(|ui| {
            ui.strong(
                RichText::new("🔨 Lò Rèn Cường Hoá Gunny")
                    .size(16.0)
                    .color(Color32::from_rgb(255, 222, 115)),
            );
            ui.small("Chọn trang bị từ Túi đồ bấm [Đưa vào Tiệm Rèn] và chọn Đá Cường Hoá bấm [Đặt đá vào Tiệm Rèn].");
        });
        ui.separator();

        // Anvil layout: Target Equipment centered on top, 3 Stone slots below
        ui.vertical_centered(|ui| {
            ui.group(|ui| {
                ui.set_min_width(300.0);
                ui.horizontal(|ui| {
                    if let Some(target) = store_bag.get(&5) {
                        Self::draw_icon(ui, target.template_id, 52.0, data, icons, male, worker);
                        ui.vertical(|ui| {
                            let name = Self::item_name(target.template_id, data);
                            ui.strong(
                                RichText::new(format!("{name} (+{})", target.strengthen_level))
                                    .color(Color32::from_rgb(255, 232, 150)),
                            );
                            if ui.small_button("Trả về túi").clicked() {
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
                        ui.label("Ô trang bị (ô 5): [Trống]");
                    }
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(60.0);
                for slot in 0..=2 {
                    ui.group(|ui| {
                        ui.set_min_width(160.0);
                        if let Some(stone) = store_bag.get(&slot) {
                            ui.horizontal(|ui| {
                                Self::draw_icon(
                                    ui,
                                    stone.template_id,
                                    36.0,
                                    data,
                                    icons,
                                    male,
                                    worker,
                                );
                                ui.vertical(|ui| {
                                    let name = Self::item_name(stone.template_id, data);
                                    ui.small(format!("{name} x{}", stone.count));
                                    if ui.small_button("Gỡ").clicked() {
                                        worker.send(NetCommand::MoveItem {
                                            bag: bag_type::STORE as u8,
                                            place: slot,
                                            to_bag: bag_type::PROP as u8,
                                            to_place: -1,
                                            count: stone.count,
                                        });
                                    }
                                });
                            });
                        } else {
                            ui.small(format!("Ô đá #{}: [Trống]", slot + 1));
                        }
                    });
                }
            });

            ui.add_space(12.0);
            let ready = store_bag.contains_key(&5) && (0..=2).any(|s| store_bag.contains_key(&s));
            if ui
                .add_enabled(
                    ready,
                    egui::Button::new(RichText::new("🔨 CƯỜNG HOÁ NGAY!").strong())
                        .min_size(Vec2::new(200.0, 34.0)),
                )
                .clicked()
            {
                worker.send(NetCommand::StrengthenItem {
                    is_consortia: false,
                });
            }
            if !self.last_strengthen_msg.is_empty() {
                ui.add_space(6.0);
                ui.colored_label(
                    Color32::from_rgb(255, 226, 120),
                    &self.last_strengthen_msg,
                );
            }
        });
    }
}
