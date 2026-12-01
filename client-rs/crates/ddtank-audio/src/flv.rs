/// Extracts raw MP3 frames from a Flash FLV container (`resource/sound/*.flv`).
///
/// DDTank's BGM tracks are FLV files containing audio tags (`tag_type == 8`) with
/// `SoundFormat == 2` (MP3). Returns `None` if the input is not a valid FLV or has no MP3 audio.
pub fn extract_mp3_from_flv(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 13 || &data[0..3] != b"FLV" {
        return None;
    }
    let header_len = u32::from_be_bytes([data[5], data[6], data[7], data[8]]) as usize;
    let mut off = header_len + 4; // skip PreviousTagSize0
    let mut mp3 = Vec::with_capacity(data.len());

    while off + 11 <= data.len() {
        let tag_type = data[off];
        let data_size = ((data[off + 1] as usize) << 16)
            | ((data[off + 2] as usize) << 8)
            | (data[off + 3] as usize);
        let payload_start = off + 11;
        let payload_end = payload_start.checked_add(data_size)?;
        if payload_end > data.len() {
            break;
        }
        if tag_type == 8 && data_size > 1 {
            let sound_header = data[payload_start];
            let codec_id = sound_header >> 4;
            if codec_id == 2 {
                // MP3 payload follows the 1-byte FLV sound header.
                mp3.extend_from_slice(&data[payload_start + 1..payload_end]);
            }
        }
        off = payload_end + 4; // skip PreviousTagSize
    }

    if mp3.is_empty() {
        None
    } else {
        Some(mp3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_mp3_from_minimal_flv() {
        let mut flv = Vec::new();
        flv.extend_from_slice(b"FLV");
        flv.push(1); // version
        flv.push(4); // audio flag
        flv.extend_from_slice(&9u32.to_be_bytes()); // header size
        flv.extend_from_slice(&0u32.to_be_bytes()); // prev tag size 0

        // Audio tag: 1-byte sound header (codec 2 = MP3 => 0x2F) + 4 bytes dummy MP3
        let payload = [0x2F, 0xFF, 0xFB, 0x90, 0x00];
        flv.push(8); // audio tag
        let sz = payload.len();
        flv.push(((sz >> 16) & 0xFF) as u8);
        flv.push(((sz >> 8) & 0xFF) as u8);
        flv.push((sz & 0xFF) as u8);
        flv.extend_from_slice(&[0u8; 7]); // timestamp + stream id
        flv.extend_from_slice(&payload);
        flv.extend_from_slice(&((11 + sz) as u32).to_be_bytes());

        let mp3 = extract_mp3_from_flv(&flv).unwrap();
        assert_eq!(mp3, &[0xFF, 0xFB, 0x90, 0x00]);
    }
}
