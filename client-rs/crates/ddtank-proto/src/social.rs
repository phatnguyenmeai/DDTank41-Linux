use crate::codes::code;
use crate::packet::{PackageIn, PackageOut};
use crate::ProtoError;

/// Active quest progress entry from `QUEST_UPDATE` (code 178).
#[derive(Debug, Clone)]
pub struct QuestProgress {
    pub quest_id: i32,
    pub is_complete: bool,
    pub conditions: [i32; 4],
    pub repeat_finish: i32,
    pub is_exist: bool,
}

/// Parses `QUEST_UPDATE` (178) (`AbstractPacketLib.SendUpdateQuests`).
pub fn parse_quest_update(pkt: &mut PackageIn) -> Result<Vec<QuestProgress>, ProtoError> {
    let count = pkt.read_i32()?.max(0) as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let quest_id = pkt.read_i32()?;
        let is_complete = pkt.read_bool()?;
        let c1 = pkt.read_i32()?;
        let c2 = pkt.read_i32()?;
        let c3 = pkt.read_i32()?;
        let c4 = pkt.read_i32()?;
        let _completed_date = pkt.read_date()?;
        let repeat_finish = pkt.read_i32()?;
        let _rand_double = pkt.read_i32()?;
        let is_exist = pkt.read_bool()?;
        out.push(QuestProgress {
            quest_id,
            is_complete,
            conditions: [c1, c2, c3, c4],
            repeat_finish,
            is_exist,
        });
    }
    Ok(out)
}

/// Claims a completed quest (`QUEST_FINISH`, code 179).
pub fn build_quest_finish(quest_id: i32, reward_item_id: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::QUEST_FINISH);
    pkt.write_i32(quest_id);
    pkt.write_i32(reward_item_id);
    pkt
}

/// Claims all attachments (gold, money, annex items) from a mail (`GET_MAIL_ATTACHMENT`, code 113).
pub fn build_mail_get_attach(mail_id: i32, attach_type: u8) -> PackageOut {
    let mut pkt = PackageOut::new(code::GET_MAIL_ATTACHMENT);
    pkt.write_i32(mail_id);
    pkt.write_u8(attach_type);
    pkt
}

/// Deletes a mail (`DELETE_MAIL`, code 112).
pub fn build_mail_delete(mail_id: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::DELETE_MAIL);
    pkt.write_i32(mail_id);
    pkt
}
