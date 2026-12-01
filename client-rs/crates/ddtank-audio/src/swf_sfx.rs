use std::collections::HashMap;

use swf::{AudioCompression, Tag};

/// Decoded sound clip extracted from `audio.swf`.
#[derive(Debug, Clone)]
pub enum SoundClip {
    Mp3(Vec<u8>),
    Pcm {
        samples: Vec<i16>,
        channels: u16,
        sample_rate: u32,
    },
}

/// Extracts named `DefineSound` clips (MP3 and Flash ADPCM) from an SWF buffer (`audio.swf`).
pub fn extract_sounds_from_swf(raw: &[u8]) -> HashMap<String, SoundClip> {
    let Some(offset) = raw
        .windows(3)
        .position(|w| w == b"CWS" || w == b"FWS" || w == b"ZWS")
    else {
        return HashMap::new();
    };
    let Ok(swf_buf) = swf::decompress_swf(&raw[offset..]) else {
        return HashMap::new();
    };
    let Ok(swf) = swf::parse_swf(&swf_buf) else {
        return HashMap::new();
    };

    let mut symbols: HashMap<u16, String> = HashMap::new();
    for tag in &swf.tags {
        if let Tag::SymbolClass(list) = tag {
            for sym in list {
                symbols.insert(sym.id, sym.class_name.to_string_lossy(swf::UTF_8));
            }
        }
    }

    let mut out = HashMap::new();
    for tag in &swf.tags {
        if let Tag::DefineSound(s) = tag {
            let name = symbols
                .get(&s.id)
                .cloned()
                .unwrap_or_else(|| format!("Sound{:03}", s.id));
            let channels = if s.format.is_stereo { 2 } else { 1 };
            let sample_rate = s.format.sample_rate as u32;
            match s.format.compression {
                AudioCompression::Mp3 if s.data.len() > 2 => {
                    out.insert(name, SoundClip::Mp3(s.data[2..].to_vec()));
                }
                AudioCompression::Adpcm => {
                    let samples = decode_flash_adpcm(s.data, channels as usize);
                    if !samples.is_empty() {
                        out.insert(
                            name,
                            SoundClip::Pcm {
                                samples,
                                channels,
                                sample_rate,
                            },
                        );
                    }
                }
                AudioCompression::Uncompressed | AudioCompression::UncompressedUnknownEndian => {
                    if s.format.is_16_bit {
                        let samples: Vec<i16> = s
                            .data
                            .chunks_exact(2)
                            .map(|c| i16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        out.insert(
                            name,
                            SoundClip::Pcm {
                                samples,
                                channels,
                                sample_rate,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
    }
    out
}

const INDEX_TABLES: [&[i32]; 4] = [
    &[-1, 2],
    &[-1, -1, 2, 4],
    &[-1, -1, -1, -1, 2, 4, 6, 8],
    &[-1, -1, -1, -1, -1, -1, -1, -1, 1, 2, 4, 6, 8, 10, 13, 16],
];

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn read_bits(&mut self, n: usize) -> Option<u32> {
        if self.bit_pos + n > self.data.len() * 8 {
            return None;
        }
        let mut val = 0u32;
        for _ in 0..n {
            let byte = self.data[self.bit_pos / 8];
            let bit = (byte >> (7 - (self.bit_pos % 8))) & 1;
            val = (val << 1) | (bit as u32);
            self.bit_pos += 1;
        }
        Some(val)
    }
}

/// Decodes Flash SWF ADPCM (2, 3, 4, or 5 bits per sample) into interleaved 16-bit PCM.
fn decode_flash_adpcm(data: &[u8], channels: usize) -> Vec<i16> {
    let mut br = BitReader::new(data);
    let Some(code_size) = br.read_bits(2) else {
        return Vec::new();
    };
    let n_bits = (code_size + 2) as usize;
    let sign_mask = 1u32 << (n_bits - 1);
    let idx_table = INDEX_TABLES[code_size as usize];

    let mut samples = Vec::new();
    let mut pred = [0i32; 2];
    let mut step_idx = [0i32; 2];

    loop {
        // Block header: initial 16-bit signed sample + 6-bit step index per channel
        for ch in 0..channels.min(2) {
            let Some(raw_s) = br.read_bits(16) else {
                return samples;
            };
            let Some(raw_i) = br.read_bits(6) else {
                return samples;
            };
            pred[ch] = (raw_s as u16) as i16 as i32;
            step_idx[ch] = (raw_i as i32).clamp(0, 88);
            samples.push(pred[ch] as i16);
        }

        // Up to 4095 delta samples per block
        for _ in 0..4095 {
            for ch in 0..channels.min(2) {
                let Some(delta) = br.read_bits(n_bits) else {
                    return samples;
                };
                let step = STEP_TABLE[step_idx[ch] as usize];
                let mut diff = step >> (n_bits - 1);
                for b in 0..(n_bits - 1) {
                    if (delta & (1 << b)) != 0 {
                        diff += step >> (n_bits - 2 - b);
                    }
                }
                if (delta & sign_mask) != 0 {
                    pred[ch] = (pred[ch] - diff).clamp(-32768, 32767);
                } else {
                    pred[ch] = (pred[ch] + diff).clamp(-32768, 32767);
                }
                let mag = (delta & (sign_mask - 1)) as usize;
                step_idx[ch] = (step_idx[ch] + idx_table[mag]).clamp(0, 88);
                samples.push(pred[ch] as i16);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_repo_audio_swf_if_present() {
        let path = std::path::Path::new("../../../Source Flash/FlashSV1/audio.swf");
        if let Ok(bytes) = std::fs::read(path) {
            let clips = extract_sounds_from_swf(&bytes);
            assert!(clips.len() >= 90, "expected >= 90 SFX clips, got {}", clips.len());
            assert!(clips.contains_key("Sound001") || clips.contains_key("Sound007"));
        }
    }
}
