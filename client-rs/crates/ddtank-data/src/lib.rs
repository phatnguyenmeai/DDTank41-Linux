use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use flate2::read::ZlibDecoder;
use quick_xml::events::Event;
use quick_xml::Reader;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum DataError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("XML error: {0}")]
    Xml(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemTemplate {
    pub template_id: i32,
    pub name: String,
    pub category_id: i32,
    pub description: String,
    pub pic: String,
    pub level: i32,
    pub need_level: i32,
    pub attack: i32,
    pub defence: i32,
    pub agility: i32,
    pub luck: i32,
    pub can_equip: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapInfo {
    pub id: i32,
    pub name: String,
    pub description: String,
    pub foreground_width: i32,
    pub foreground_height: i32,
    pub background_width: i32,
    pub background_height: i32,
    pub dead_width: i32,
    pub dead_height: i32,
    pub weight: i32,
    pub drag_index: i32,
    pub fore_pic: String,
    pub back_pic: String,
    pub dead_pic: String,
    pub pic: String,
    pub back_music: String,
    pub map_type: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BallInfo {
    pub id: i32,
    pub power: f64,
    pub radii: i32,
    pub amount: i32,
    pub wind: i32,
    pub drag_index: i32,
    pub weight: i32,
    pub mass: i32,
    pub shake: bool,
    pub flying_particle: String,
    pub bomb_particle: String,
    pub crater: String,
    pub shoot_sound: String,
    pub bomb_sound: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopItem {
    pub id: i32,
    pub shop_id: i32,
    pub template_id: i32,
    pub buy_type: i32,
    pub a_unit: i32,
    /// Currency type: `-1` = Xu (Money), `-2` = Vàng (Gold), `-3` = Huân chương, `-4` = Lễ kim.
    pub a_price1: i32,
    pub a_value1: i32,
    pub b_unit: i32,
    pub b_price1: i32,
    pub b_value1: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestTemplate {
    pub id: i32,
    pub title: String,
    pub detail: String,
    pub reward_gp: i32,
    pub reward_gold: i32,
    pub reward_money: i32,
}

/// Static game data loaded from `Tank.Web`'s `/Request/*.xml` endpoints.
#[derive(Debug, Default, Clone)]
pub struct GameData {
    pub items: HashMap<i32, ItemTemplate>,
    pub maps: HashMap<i32, MapInfo>,
    pub balls: HashMap<i32, BallInfo>,
    pub shop_items: Vec<ShopItem>,
    pub quests: HashMap<i32, QuestTemplate>,
}

impl GameData {
    /// Fetches (or loads from `cache_dir` if present) `TemplateAllList.xml`,
    /// `LoadMapsItems.xml`, `BallList.xml`, `ShopItemList.xml`, and `QuestList.xml` from `base_url`.
    pub async fn load_from_server(
        base_url: &Url,
        cache_dir: Option<&Path>,
    ) -> Result<Self, DataError> {
        let http = Client::new();
        let (items_xml, maps_xml, balls_xml, shop_xml, quests_xml) = tokio::try_join!(
            fetch_xml(&http, base_url, "Request/TemplateAllList.xml", cache_dir),
            fetch_xml(&http, base_url, "Request/LoadMapsItems.xml", cache_dir),
            fetch_xml(&http, base_url, "Request/BallList.xml", cache_dir),
            fetch_xml(&http, base_url, "Request/ShopItemList.xml", cache_dir),
            fetch_xml(&http, base_url, "Request/QuestList.xml", cache_dir),
        )?;

        Ok(Self {
            items: parse_items(&items_xml)?,
            maps: parse_maps(&maps_xml)?,
            balls: parse_balls(&balls_xml)?,
            shop_items: parse_shop_items(&shop_xml)?,
            quests: parse_quests(&quests_xml)?,
        })
    }
}

/// Decompresses zlib-packed XML if needed; falls back to plain UTF-8 if already uncompressed.
pub fn maybe_decompress_zlib(raw: &[u8]) -> String {
    let mut decoder = ZlibDecoder::new(raw);
    let mut out = Vec::new();
    if decoder.read_to_end(&mut out).is_ok() && !out.is_empty() {
        String::from_utf8_lossy(&out).into_owned()
    } else {
        String::from_utf8_lossy(raw).into_owned()
    }
}

async fn fetch_xml(
    http: &Client,
    base_url: &Url,
    rel_path: &str,
    cache_dir: Option<&Path>,
) -> Result<String, DataError> {
    let cache_file = cache_dir.map(|dir| {
        let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
        dir.join(name)
    });

    if let Some(path) = &cache_file {
        if path.exists() {
            let raw = std::fs::read(path)?;
            return Ok(maybe_decompress_zlib(&raw));
        }
    }

    let url = base_url
        .join(rel_path)
        .map_err(|e| DataError::InvalidUrl(e.to_string()))?;
    let bytes = http
        .get(url)
        .send()
        .await
        .map_err(|e| DataError::Http(e.to_string()))?
        .error_for_status()
        .map_err(|e| DataError::Http(e.to_string()))?
        .bytes()
        .await
        .map_err(|e| DataError::Http(e.to_string()))?;

    if let Some(path) = &cache_file {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, &bytes);
    }

    Ok(maybe_decompress_zlib(&bytes))
}

pub fn parse_items(xml: &str) -> Result<HashMap<i32, ItemTemplate>, DataError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut map = HashMap::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut item = ItemTemplate {
                    template_id: 0,
                    name: String::new(),
                    category_id: 0,
                    description: String::new(),
                    pic: String::new(),
                    level: 0,
                    need_level: 0,
                    attack: 0,
                    defence: 0,
                    agility: 0,
                    luck: 0,
                    can_equip: false,
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"TemplateID" => item.template_id = v.parse().unwrap_or(0),
                        b"Name" => item.name = v.into_owned(),
                        b"CategoryID" => item.category_id = v.parse().unwrap_or(0),
                        b"Description" => item.description = v.into_owned(),
                        b"Pic" => item.pic = v.into_owned(),
                        b"Level" => item.level = v.parse().unwrap_or(0),
                        b"NeedLevel" => item.need_level = v.parse().unwrap_or(0),
                        b"Attack" => item.attack = v.parse().unwrap_or(0),
                        b"Defence" => item.defence = v.parse().unwrap_or(0),
                        b"Agility" => item.agility = v.parse().unwrap_or(0),
                        b"Luck" => item.luck = v.parse().unwrap_or(0),
                        b"CanEquip" => item.can_equip = v.eq_ignore_ascii_case("true"),
                        _ => {}
                    }
                }
                if item.template_id != 0 {
                    map.insert(item.template_id, item);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DataError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(map)
}

pub fn parse_maps(xml: &str) -> Result<HashMap<i32, MapInfo>, DataError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut map = HashMap::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut m = MapInfo {
                    id: 0,
                    name: String::new(),
                    description: String::new(),
                    foreground_width: 0,
                    foreground_height: 0,
                    background_width: 0,
                    background_height: 0,
                    dead_width: 0,
                    dead_height: 0,
                    weight: 0,
                    drag_index: 0,
                    fore_pic: String::new(),
                    back_pic: String::new(),
                    dead_pic: String::new(),
                    pic: String::new(),
                    back_music: String::new(),
                    map_type: 0,
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => m.id = v.parse().unwrap_or(0),
                        b"Name" => m.name = v.into_owned(),
                        b"Description" => m.description = v.into_owned(),
                        b"ForegroundWidth" => m.foreground_width = v.parse().unwrap_or(0),
                        b"ForegroundHeight" => m.foreground_height = v.parse().unwrap_or(0),
                        // Note: original server XML spells this "BackroundWidht".
                        b"BackroundWidht" | b"BackgroundWidth" => {
                            m.background_width = v.parse().unwrap_or(0)
                        }
                        b"BackroundHeight" | b"BackgroundHeight" => {
                            m.background_height = v.parse().unwrap_or(0)
                        }
                        b"DeadWidth" => m.dead_width = v.parse().unwrap_or(0),
                        b"DeadHeight" => m.dead_height = v.parse().unwrap_or(0),
                        b"Weight" => m.weight = v.parse().unwrap_or(0),
                        b"DragIndex" => m.drag_index = v.parse().unwrap_or(0),
                        b"ForePic" => m.fore_pic = v.into_owned(),
                        b"BackPic" => m.back_pic = v.into_owned(),
                        b"DeadPic" => m.dead_pic = v.into_owned(),
                        b"Pic" => m.pic = v.into_owned(),
                        b"BackMusic" => m.back_music = v.into_owned(),
                        b"Type" => m.map_type = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                if m.id != 0 {
                    map.insert(m.id, m);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DataError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(map)
}

pub fn parse_balls(xml: &str) -> Result<HashMap<i32, BallInfo>, DataError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut map = HashMap::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut b = BallInfo {
                    id: 0,
                    power: 1.0,
                    radii: 0,
                    amount: 1,
                    wind: 0,
                    drag_index: 1,
                    weight: 0,
                    mass: 10,
                    shake: false,
                    flying_particle: String::new(),
                    bomb_particle: String::new(),
                    crater: String::new(),
                    shoot_sound: String::new(),
                    bomb_sound: String::new(),
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => b.id = v.parse().unwrap_or(0),
                        b"Power" => b.power = v.parse().unwrap_or(1.0),
                        b"Radii" => b.radii = v.parse().unwrap_or(0),
                        b"Amount" => b.amount = v.parse().unwrap_or(1),
                        b"Wind" => b.wind = v.parse().unwrap_or(0),
                        b"DragIndex" => b.drag_index = v.parse().unwrap_or(1),
                        b"Weight" => b.weight = v.parse().unwrap_or(0),
                        b"Mass" => b.mass = v.parse().unwrap_or(10),
                        b"Shake" => b.shake = v.eq_ignore_ascii_case("true"),
                        b"FlyingPartical" => b.flying_particle = v.into_owned(),
                        b"BombPartical" => b.bomb_particle = v.into_owned(),
                        b"Crater" => b.crater = v.into_owned(),
                        b"ShootSound" => b.shoot_sound = v.into_owned(),
                        b"BombSound" => b.bomb_sound = v.into_owned(),
                        _ => {}
                    }
                }
                if b.id != 0 {
                    map.insert(b.id, b);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DataError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(map)
}

pub fn parse_shop_items(xml: &str) -> Result<Vec<ShopItem>, DataError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut s = ShopItem {
                    id: 0,
                    shop_id: 0,
                    template_id: 0,
                    buy_type: 0,
                    a_unit: 0,
                    a_price1: 0,
                    a_value1: 0,
                    b_unit: 0,
                    b_price1: 0,
                    b_value1: 0,
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => s.id = v.parse().unwrap_or(0),
                        b"ShopID" => s.shop_id = v.parse().unwrap_or(0),
                        b"TemplateID" => s.template_id = v.parse().unwrap_or(0),
                        b"BuyType" => s.buy_type = v.parse().unwrap_or(0),
                        b"AUnit" => s.a_unit = v.parse().unwrap_or(0),
                        b"APrice1" => s.a_price1 = v.parse().unwrap_or(0),
                        b"AValue1" => s.a_value1 = v.parse().unwrap_or(0),
                        b"BUnit" => s.b_unit = v.parse().unwrap_or(0),
                        b"BPrice1" => s.b_price1 = v.parse().unwrap_or(0),
                        b"BValue1" => s.b_value1 = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                if s.id != 0 && s.template_id != 0 && s.a_value1 > 0 {
                    out.push(s);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DataError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

pub fn parse_quests(xml: &str) -> Result<HashMap<i32, QuestTemplate>, DataError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut map = HashMap::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut q = QuestTemplate {
                    id: 0,
                    title: String::new(),
                    detail: String::new(),
                    reward_gp: 0,
                    reward_gold: 0,
                    reward_money: 0,
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => q.id = v.parse().unwrap_or(0),
                        b"Title" => q.title = v.into_owned(),
                        b"Detail" => q.detail = v.into_owned(),
                        b"RewardGP" => q.reward_gp = v.parse().unwrap_or(0),
                        b"RewardGold" => q.reward_gold = v.parse().unwrap_or(0),
                        b"RewardMoney" => q.reward_money = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                if q.id != 0 {
                    map.insert(q.id, q);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DataError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sample_xmls() {
        let balls = parse_balls(
            r#"<Result value="true"><Item ID="73" Power="0.5" Radii="65" Wind="240" Weight="70" Mass="10" Shake="true" /></Result>"#,
        )
        .unwrap();
        assert_eq!(balls[&73].radii, 65);
        assert!(balls[&73].shake);

        let maps = parse_maps(
            r#"<Result value="true"><Item ID="1072" Name="Cầu Đá" ForegroundWidth="1600" ForegroundHeight="800" BackroundWidht="1100" BackroundHeight="698" /></Result>"#,
        )
        .unwrap();
        assert_eq!(maps[&1072].name, "Cầu Đá");
        assert_eq!(maps[&1072].background_width, 1100);
    }

    #[tokio::test]
    #[ignore = "requires local Tank.Web on http://127.0.0.1:16200"]
    async fn live_fetch_from_local_server() {
        let url = Url::parse("http://127.0.0.1:16200/").unwrap();
        let data = GameData::load_from_server(&url, None).await.unwrap();
        println!(
            "Loaded from live server: {} items, {} maps, {} balls, {} shop items, {} quests",
            data.items.len(),
            data.maps.len(),
            data.balls.len(),
            data.shop_items.len(),
            data.quests.len()
        );
        assert!(data.items.len() > 1000);
        assert!(data.maps.len() > 50);
        assert!(data.balls.len() > 50);
        assert!(data.shop_items.len() > 100);
        assert!(data.quests.len() > 50);
    }
}
