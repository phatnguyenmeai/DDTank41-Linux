use crate::codes::code;
use crate::packet::{PackageIn, PackageOut};
use crate::ProtoError;

/// Inventory bag types (`eBageType`).
pub mod bag_type {
    pub const EQUIP: i32 = 0;
    pub const PROP: i32 = 1;
    pub const STORE: i32 = 12;
}

/// An item instance in a player's bag (`GRID_GOODS` / `SendUpdateInventorySlot`).
#[derive(Debug, Clone)]
pub struct InventoryItem {
    pub item_id: i32,
    pub template_id: i32,
    pub count: i32,
    pub place: i32,
    pub attack_compose: i32,
    pub defend_compose: i32,
    pub agility_compose: i32,
    pub luck_compose: i32,
    pub strengthen_level: i32,
    pub strengthen_exp: i32,
    pub is_binds: bool,
    pub valid_date: i32,
    pub is_used: bool,
    pub is_gold: bool,
}

/// Batch of slot updates for a single bag (`GRID_GOODS`, code 64).
#[derive(Debug, Clone)]
pub struct InventoryUpdate {
    pub bag_type: i32,
    /// `(slot_index, Some(item) or None if slot was cleared)`.
    pub slots: Vec<(i32, Option<InventoryItem>)>,
}

/// Wallet / currency update (`UPDATE_PRIVATE_INFO`, code 38).
#[derive(Debug, Clone, Copy)]
pub struct PrivateInfoUpdate {
    pub money: i32,
    pub medal: i32,
    pub score: i32,
    pub gold: i32,
    pub gift_token: i32,
}

/// Parses `UPDATE_PRIVATE_INFO` (38).
pub fn parse_private_info(pkt: &mut PackageIn) -> Result<PrivateInfoUpdate, ProtoError> {
    Ok(PrivateInfoUpdate {
        money: pkt.read_i32()?,
        medal: pkt.read_i32()?,
        score: pkt.read_i32()?,
        gold: pkt.read_i32()?,
        gift_token: pkt.read_i32()?,
    })
}

/// Parses `GRID_GOODS` (64) (`AbstractPacketLib.SendUpdateInventorySlot`).
pub fn parse_grid_goods(pkt: &mut PackageIn) -> Result<InventoryUpdate, ProtoError> {
    let bag_type = pkt.read_i32()?;
    let count = pkt.read_i32()?.max(0) as usize;
    let mut slots = Vec::with_capacity(count);
    for _ in 0..count {
        let slot = pkt.read_i32()?;
        let has_item = pkt.read_bool()?;
        if !has_item {
            slots.push((slot, None));
            continue;
        }
        let _user_id = pkt.read_i32()?;
        let item_id = pkt.read_i32()?;
        let item_count = pkt.read_i32()?;
        let place = pkt.read_i32()?;
        let template_id = pkt.read_i32()?;
        let attack_compose = pkt.read_i32()?;
        let defend_compose = pkt.read_i32()?;
        let agility_compose = pkt.read_i32()?;
        let luck_compose = pkt.read_i32()?;
        let strengthen_level = pkt.read_i32()?;
        let strengthen_exp = pkt.read_i32()?;
        let is_binds = pkt.read_bool()?;
        let _is_judge = pkt.read_bool()?;
        let _begin_date = pkt.read_date()?;
        let valid_date = pkt.read_i32()?;
        let _color = pkt.read_utf()?;
        let _skin = pkt.read_utf()?;
        let is_used = pkt.read_bool()?;
        for _ in 0..6 {
            let _hole = pkt.read_i32()?;
        }
        let _pic = pkt.read_utf()?;
        let _refinery = pkt.read_i32()?;
        let _date2 = pkt.read_date()?;
        let _strengthen_times = pkt.read_i32()?;
        let _hole5_lv = pkt.read_u8()?;
        let _hole5_exp = pkt.read_i32()?;
        let _hole6_lv = pkt.read_u8()?;
        let _hole6_exp = pkt.read_i32()?;
        let is_gold = pkt.read_bool()?;
        if is_gold {
            let _gold_valid = pkt.read_i32()?;
            let _gold_begin = pkt.read_date()?;
        }
        let _latent1 = pkt.read_utf()?;
        let _latent2 = pkt.read_utf()?;
        let _latent_end = pkt.read_date()?;

        slots.push((
            slot,
            Some(InventoryItem {
                item_id,
                template_id,
                count: item_count,
                place,
                attack_compose,
                defend_compose,
                agility_compose,
                luck_compose,
                strengthen_level,
                strengthen_exp,
                is_binds,
                valid_date,
                is_used,
                is_gold,
            }),
        ));
    }
    Ok(InventoryUpdate { bag_type, slots })
}

/// Moves, equips, or unequips an item (`CHANGE_PLACE_GOODS`, code 49).
///
/// Passing `to_place = -1` asks the server to pick the appropriate target slot automatically.
pub fn build_change_item_place(
    bag_type: u8,
    place: i32,
    to_bag_type: u8,
    to_place: i32,
    count: i32,
    all_move: bool,
) -> PackageOut {
    let mut pkt = PackageOut::new(code::CHANGE_PLACE_GOODS);
    pkt.write_u8(bag_type);
    pkt.write_i32(place);
    pkt.write_u8(to_bag_type);
    pkt.write_i32(to_place);
    pkt.write_i32(count);
    pkt.write_bool(all_move);
    pkt
}

/// Buys a single item from the shop (`BUY_GOODS`, code 44).
///
/// `buy_option`: `1` = AUnit, `2` = BUnit, `3` = CUnit.
pub fn build_buy_goods(goods_id: i32, buy_option: i32, dress: bool) -> PackageOut {
    let mut pkt = PackageOut::new(code::BUY_GOODS);
    pkt.write_i32(1); // item count
    pkt.write_i32(goods_id);
    pkt.write_i32(buy_option);
    pkt.write_utf(""); // color
    pkt.write_bool(dress);
    pkt.write_utf(""); // skin
    pkt.write_i32(-1); // auto place
    pkt
}

/// Strengthens the item in `StoreBag` slot 5 using stones in slots 0..2 (`ITEM_STRENGTHEN`, code 59).
pub fn build_item_strengthen(is_consortia: bool) -> PackageOut {
    let mut pkt = PackageOut::new(code::ITEM_STRENGTHEN);
    pkt.write_bool(is_consortia);
    pkt
}
