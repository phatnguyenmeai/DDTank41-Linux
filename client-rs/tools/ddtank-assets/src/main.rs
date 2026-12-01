use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Parser;
use flate2::read::ZlibDecoder;
use image::{ImageBuffer, Rgba, RgbaImage};
use serde::Serialize;
use swf::{BitmapFormat, DefineBitsLossless, SoundFormat, Tag};

#[derive(Debug, Parser)]
#[command(name = "ddtank-assets", about = "Offline SWF asset extractor for DDTank Rust client")]
struct Args {
    /// Input SWF file (or DDTank disguised .png SWF) or directory
    #[arg(long)]
    input: PathBuf,

    /// Output directory for extracted PNGs, MP3s, and manifest.json
    #[arg(long)]
    output: PathBuf,
}

#[derive(Debug, Serialize)]
struct AssetEntry {
    id: u16,
    symbol: Option<String>,
    kind: &'static str,
    file: String,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Debug, Serialize)]
struct SwfManifest {
    source: String,
    swf_version: u8,
    frame_rate: f32,
    frame_count: u16,
    shapes: usize,
    sprites: usize,
    symbols: usize,
    extracted: Vec<AssetEntry>,
}

fn find_swf_offset(data: &[u8]) -> Option<usize> {
    data.windows(3)
        .position(|w| w == b"CWS" || w == b"FWS" || w == b"ZWS")
}

fn sanitize_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn decode_lossless(tag: &DefineBitsLossless<'_>) -> Option<RgbaImage> {
    let mut dec = ZlibDecoder::new(tag.data.as_ref());
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw).ok()?;

    let w = tag.width as u32;
    let h = tag.height as u32;
    let has_alpha = tag.version == 2;
    let mut img: RgbaImage = ImageBuffer::new(w, h);

    match tag.format {
        BitmapFormat::ColorMap8 { num_colors } => {
            let color_count = num_colors as usize + 1;
            let entry_size = if has_alpha { 4 } else { 3 };
            let palette_len = color_count * entry_size;
            if raw.len() < palette_len {
                return None;
            }
            let palette = &raw[..palette_len];
            let indices = &raw[palette_len..];
            let stride = ((w as usize) + 3) & !3;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let idx = *indices.get(y * stride + x)? as usize;
                    let off = idx * entry_size;
                    if off + entry_size > palette.len() {
                        continue;
                    }
                    let px = if has_alpha {
                        // Lossless2 palette is RGBA (premultiplied)
                        unpremultiply(palette[off], palette[off + 1], palette[off + 2], palette[off + 3])
                    } else {
                        Rgba([palette[off], palette[off + 1], palette[off + 2], 255])
                    };
                    img.put_pixel(x as u32, y as u32, px);
                }
            }
            Some(img)
        }
        BitmapFormat::Rgb32 => {
            let mut off = 0usize;
            for y in 0..h {
                for x in 0..w {
                    if off + 4 > raw.len() {
                        return Some(img);
                    }
                    let px = if has_alpha {
                        // Lossless2 32-bit is ARGB premultiplied
                        let a = raw[off];
                        let r = raw[off + 1];
                        let g = raw[off + 2];
                        let b = raw[off + 3];
                        unpremultiply(r, g, b, a)
                    } else {
                        Rgba([raw[off + 1], raw[off + 2], raw[off + 3], 255])
                    };
                    img.put_pixel(x, y, px);
                    off += 4;
                }
            }
            Some(img)
        }
        BitmapFormat::Rgb15 => {
            let stride = ((w as usize) * 2 + 3) & !3;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let off = y * stride + x * 2;
                    if off + 2 > raw.len() {
                        continue;
                    }
                    let val = u16::from_be_bytes([raw[off], raw[off + 1]]);
                    let r = (((val >> 10) & 0x1F) * 255 / 31) as u8;
                    let g = (((val >> 5) & 0x1F) * 255 / 31) as u8;
                    let b = ((val & 0x1F) * 255 / 31) as u8;
                    img.put_pixel(x as u32, y as u32, Rgba([r, g, b, 255]));
                }
            }
            Some(img)
        }
    }
}

fn unpremultiply(r: u8, g: u8, b: u8, a: u8) -> Rgba<u8> {
    if a == 0 {
        Rgba([0, 0, 0, 0])
    } else if a == 255 {
        Rgba([r, g, b, 255])
    } else {
        let af = a as u16;
        let ur = ((r as u16 * 255) / af).min(255) as u8;
        let ug = ((g as u16 * 255) / af).min(255) as u8;
        let ub = ((b as u16 * 255) / af).min(255) as u8;
        Rgba([ur, ug, ub, a])
    }
}

/// Strips legacy Flash erroneous `FF D9 FF D8` prefix in JPEG2/3 payloads.
fn clean_swf_jpeg(data: &[u8]) -> &[u8] {
    if data.starts_with(&[0xFF, 0xD9, 0xFF, 0xD8]) {
        &data[4..]
    } else {
        data
    }
}

fn extract_swf(input: &Path, output_dir: &Path) -> Result<SwfManifest, Box<dyn std::error::Error>> {
    let raw_file = fs::read(input)?;
    let offset = find_swf_offset(&raw_file)
        .ok_or_else(|| format!("No SWF signature (FWS/CWS/ZWS) found in {}", input.display()))?;
    let swf_buf = swf::decompress_swf(&raw_file[offset..])?;
    let swf = swf::parse_swf(&swf_buf)?;

    let mut symbols: HashMap<u16, String> = HashMap::new();
    let mut shapes = 0usize;
    let mut sprites = 0usize;

    for tag in &swf.tags {
        match tag {
            Tag::SymbolClass(list) => {
                for sym in list {
                    let name = sym.class_name.to_string_lossy(swf::UTF_8);
                    symbols.insert(sym.id, name);
                }
            }
            Tag::DefineShape(_) => shapes += 1,
            Tag::DefineSprite(_) => sprites += 1,
            _ => {}
        }
    }

    fs::create_dir_all(output_dir)?;
    let mut extracted = Vec::new();

    for tag in &swf.tags {
        match tag {
            Tag::DefineBitsLossless(bits) => {
                if let Some(img) = decode_lossless(bits) {
                    let sym = symbols.get(&bits.id).cloned();
                    let stem = sym
                        .as_deref()
                        .map(sanitize_name)
                        .unwrap_or_else(|| format!("img_{}", bits.id));
                    let filename = format!("{stem}.png");
                    let path = output_dir.join(&filename);
                    img.save(&path)?;
                    extracted.push(AssetEntry {
                        id: bits.id,
                        symbol: sym,
                        kind: "image_lossless",
                        file: filename,
                        width: Some(img.width()),
                        height: Some(img.height()),
                    });
                }
            }
            Tag::DefineBitsJpeg2 { id, jpeg_data } => {
                let data = clean_swf_jpeg(jpeg_data);
                let sym = symbols.get(id).cloned();
                let stem = sym
                    .as_deref()
                    .map(sanitize_name)
                    .unwrap_or_else(|| format!("img_{id}"));
                let (filename, dims) = if let Ok(dyn_img) = image::load_from_memory(data) {
                    let f = format!("{stem}.png");
                    dyn_img.save(output_dir.join(&f))?;
                    (f, Some((dyn_img.width(), dyn_img.height())))
                } else {
                    let f = format!("{stem}.jpg");
                    fs::write(output_dir.join(&f), data)?;
                    (f, None)
                };
                extracted.push(AssetEntry {
                    id: *id,
                    symbol: sym,
                    kind: "image_jpeg2",
                    file: filename,
                    width: dims.map(|d| d.0),
                    height: dims.map(|d| d.1),
                });
            }
            Tag::DefineBitsJpeg3(jpeg3) => {
                let data = clean_swf_jpeg(jpeg3.data);
                let sym = symbols.get(&jpeg3.id).cloned();
                let stem = sym
                    .as_deref()
                    .map(sanitize_name)
                    .unwrap_or_else(|| format!("img_{}", jpeg3.id));
                if let Ok(dyn_img) = image::load_from_memory(data) {
                    let mut rgba = dyn_img.to_rgba8();
                    if !jpeg3.alpha_data.is_empty() {
                        let mut dec = ZlibDecoder::new(jpeg3.alpha_data);
                        let mut alpha = Vec::new();
                        if dec.read_to_end(&mut alpha).is_ok() {
                            for (px, &a) in rgba.pixels_mut().zip(alpha.iter()) {
                                px.0[3] = a;
                            }
                        }
                    }
                    let filename = format!("{stem}.png");
                    rgba.save(output_dir.join(&filename))?;
                    extracted.push(AssetEntry {
                        id: jpeg3.id,
                        symbol: sym,
                        kind: "image_jpeg3",
                        file: filename,
                        width: Some(rgba.width()),
                        height: Some(rgba.height()),
                    });
                }
            }
            Tag::DefineSound(sound) => {
                let ext = match sound.format.compression {
                    swf::AudioCompression::Mp3 => "mp3",
                    _ => "bin",
                };
                let sym = symbols.get(&sound.id).cloned();
                let stem = sym
                    .as_deref()
                    .map(sanitize_name)
                    .unwrap_or_else(|| format!("sound_{}", sound.id));
                let filename = format!("{stem}.{ext}");
                // MP3 in DefineSound has a 2-byte SeekSamples header before the MPEG frames.
                let payload = if matches!(sound.format, SoundFormat { compression: swf::AudioCompression::Mp3, .. })
                    && sound.data.len() > 2
                {
                    &sound.data[2..]
                } else {
                    sound.data
                };
                fs::write(output_dir.join(&filename), payload)?;
                extracted.push(AssetEntry {
                    id: sound.id,
                    symbol: sym,
                    kind: "sound",
                    file: filename,
                    width: None,
                    height: None,
                });
            }
            _ => {}
        }
    }

    let manifest = SwfManifest {
        source: input.display().to_string(),
        swf_version: swf.header.version(),
        frame_rate: swf.header.frame_rate().to_f32(),
        frame_count: swf.header.num_frames(),
        shapes,
        sprites,
        symbols: symbols.len(),
        extracted,
    };

    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    fs::write(output_dir.join("manifest.json"), manifest_json)?;
    Ok(manifest)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let manifest = extract_swf(&args.input, &args.output)?;
    println!(
        "Extracted {} assets from {} (SWF v{}, {} shapes, {} sprites, {} symbols) -> {}",
        manifest.extracted.len(),
        manifest.source,
        manifest.swf_version,
        manifest.shapes,
        manifest.sprites,
        manifest.symbols,
        args.output.display()
    );
    Ok(())
}
