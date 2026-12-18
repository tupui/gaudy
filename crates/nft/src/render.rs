//! A token's picture, its metadata, and their IPFS content ids: the files the
//! campaign's server pins before it mints, and that anyone can make again
//! from the chain's fields and the manifest with this same code.
//!
//! The rule (`crate::rule`, in the manifest): fill the draw's background, then
//! blend each layer, bottom first, onto the opaque picture with
//! `(Cs·a + Cb·(255 − a) + 127) / 255`; the word's patch is drawn where the
//! draw puts it, as `web/src/campaign/token.js` draws it on the card. Layers
//! are lossless WebP, so every decoder gives the same pixels; the patch is
//! drawn by tiny-skia without SIMD, the picture encoded as an RGB PNG.
//! The versions of the crates that do this are pinned exactly.

use ab_glyph::{Font, FontRef, OutlineCurve};
use sha2::{Digest, Sha256};
use tiny_skia::{FillRule, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, StrokeDash, Transform};

use crate::rule::{CLOTH, FRAME, SIZE, THREADS};
use crate::{Draw, Layer};

/// What a token's picture shows besides its draw: the word on its patch.
pub struct Patch<'a> {
    /// As stitched, in the case the card shows.
    pub word: &'a str,
    /// Centre x, y and rotation in degrees on the 1000-wide frame.
    pub at: [i32; 3],
    /// 0 plain, 1 cool, 2 legendary.
    pub tier: u32,
}

fn rgb(hex: &str) -> Result<[u8; 3], String> {
    let bad = || format!("'{hex}' is no #rrggbb colour");
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6).ok_or_else(bad)?;
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_err(|_| bad());
    Ok([byte(0)?, byte(2)?, byte(4)?])
}

/// `(src·a + dst·(255 − a) + 127) / 255`, the one blend.
fn blend(dst: u8, src: u8, a: u8) -> u8 {
    ((u32::from(src) * u32::from(a) + u32::from(dst) * (255 - u32::from(a)) + 127) / 255) as u8
}

/// The picture of `draw` with `patch`, as PNG bytes. `file` gives a layer's
/// bytes by its manifest path; `font` is the patch's TrueType font.
pub fn picture(
    draw: &Draw,
    patch: &Patch,
    file: &dyn Fn(&str) -> Option<&[u8]>,
    font: &[u8],
) -> Result<Vec<u8>, String> {
    let n = SIZE as usize;
    let [r, g, b] = rgb(draw.background)?;
    let mut canvas: Vec<u8> = [r, g, b].repeat(n * n);
    let mut rgba = vec![0u8; n * n * 4];
    for layer in &draw.layers {
        match layer {
            Layer::File(path) => {
                let bytes = file(path).ok_or_else(|| format!("no layer {path}"))?;
                let mut webp =
                    image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| format!("{path}: {e}"))?;
                if webp.is_lossy() || webp.dimensions() != (SIZE, SIZE) || !webp.has_alpha() {
                    return Err(format!(
                        "{path}: every layer is a lossless {SIZE}×{SIZE} WebP with alpha"
                    ));
                }
                webp.read_image(&mut rgba).map_err(|e| format!("{path}: {e}"))?;
                for (px, src) in canvas.chunks_exact_mut(3).zip(rgba.chunks_exact(4)) {
                    let a = src[3];
                    if a == 0 {
                        continue;
                    }
                    for c in 0..3 {
                        px[c] = blend(px[c], src[c], a);
                    }
                }
            }
            Layer::Patch => {
                let stitched = stitch(patch, font)?;
                // premultiplied: dst·(255 − a) / 255 + src
                for (px, src) in canvas.chunks_exact_mut(3).zip(stitched.data().chunks_exact(4)) {
                    let a = u32::from(src[3]);
                    if a == 0 {
                        continue;
                    }
                    for c in 0..3 {
                        px[c] = ((u32::from(px[c]) * (255 - a) + 127) / 255 + u32::from(src[c])).min(255) as u8;
                    }
                }
            }
        }
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Balanced);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&canvas).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(png)
}

/// The patch alone, on a transparent picture, premultiplied.
fn stitch(patch: &Patch, font: &[u8]) -> Result<Pixmap, String> {
    let font = FontRef::try_from_slice(font).map_err(|_| "the patch's font does not read".to_string())?;
    let mut pixmap = Pixmap::new(SIZE, SIZE).ok_or("no picture")?;
    let len = patch.word.chars().count().max(1) as f32;
    // the letters' size and the cloth's width, as on the card
    let q = 31f32.min(230.0 / len);
    let wd = len * q + 30.0;
    let [x, y, rot] = patch.at;
    let frame = SIZE as f32 / FRAME as f32;
    let at = Transform::from_scale(frame, frame)
        .pre_translate(x as f32, y as f32)
        .pre_rotate(rot as f32);
    let paint = |hex: &str| -> Result<Paint<'static>, String> {
        let [r, g, b] = rgb(hex)?;
        let mut p = Paint::default();
        p.set_color_rgba8(r, g, b, 255);
        p.anti_alias = true;
        Ok(p)
    };
    let cloth = paint(CLOTH)?;
    let thread = paint(THREADS.get(patch.tier as usize).ok_or("no such tier")?)?;

    let body = PathBuilder::from_rect(Rect::from_xywh(-wd / 2.0, -27.0, wd, 54.0).ok_or("no cloth")?);
    pixmap.fill_path(&body, &cloth, FillRule::Winding, at, None);
    let hem = Stroke {
        width: 10.0,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&body, &cloth, &hem, at, None);
    let seam = PathBuilder::from_rect(Rect::from_xywh(-wd / 2.0 + 7.0, -20.0, wd - 14.0, 40.0).ok_or("no seam")?);
    let dashes = Stroke {
        width: 3.0,
        dash: StrokeDash::new(vec![8.0, 5.0], 0.0),
        ..Stroke::default()
    };
    pixmap.stroke_path(&seam, &thread, &dashes, at, None);

    // The word: centred on (0, 2), its em box's middle there, squeezed to
    // the cloth's width less 30 if it is wider.
    let em = font.units_per_em().ok_or("the font has no em")?;
    let size = q * 1.1;
    let s = size / em;
    let ids: Vec<_> = patch.word.chars().map(|c| font.glyph_id(c)).collect();
    let advance: f32 = ids.iter().map(|&id| font.h_advance_unscaled(id)).sum::<f32>() * s;
    let squeeze = ((wd - 30.0) / advance).min(1.0);
    let baseline = 2.0 + (font.ascent_unscaled() + font.descent_unscaled()) / 2.0 * s;
    let mut pen = -advance * squeeze / 2.0;
    let mut path = PathBuilder::new();
    for &id in &ids {
        if let Some(outline) = font.outline(id) {
            let place = |p: ab_glyph::Point| (pen + p.x * s * squeeze, baseline - p.y * s);
            let mut last: Option<(f32, f32)> = None;
            for curve in &outline.curves {
                let (start, end) = match curve {
                    OutlineCurve::Line(a, b) | OutlineCurve::Quad(a, _, b) | OutlineCurve::Cubic(a, _, _, b) => {
                        (place(*a), place(*b))
                    }
                };
                if last != Some(start) {
                    if last.is_some() {
                        path.close();
                    }
                    path.move_to(start.0, start.1);
                }
                match curve {
                    OutlineCurve::Line(..) => path.line_to(end.0, end.1),
                    OutlineCurve::Quad(_, c, _) => {
                        let c = place(*c);
                        path.quad_to(c.0, c.1, end.0, end.1);
                    }
                    OutlineCurve::Cubic(_, c1, c2, _) => {
                        let (c1, c2) = (place(*c1), place(*c2));
                        path.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                    }
                }
                last = Some(end);
            }
            if last.is_some() {
                path.close();
            }
        }
        pen += font.h_advance_unscaled(id) * s * squeeze;
    }
    if let Some(letters) = path.finish() {
        pixmap.fill_path(&letters, &thread, FillRule::Winding, at, None);
    }
    Ok(pixmap)
}

/// The IPFS content id of `bytes` stored as one raw block: CIDv1, raw codec,
/// SHA-256, in base32 (`b…`). Anyone can compute it from the bytes alone.
pub fn cid(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let id = cid_bytes(bytes);
    let mut out = String::from("b");
    let (mut acc, mut bits) = (0u32, 0u32);
    for &byte in &id {
        acc = acc << 8 | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[(acc >> bits & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[(acc << (5 - bits) & 31) as usize] as char);
    }
    out
}

fn cid_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut id = vec![0x01, 0x55, 0x12, 0x20];
    id.extend_from_slice(&Sha256::digest(bytes));
    id
}

fn varint(mut n: usize, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push((n as u8 & 0x7f) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// `bytes` as a CAR (v1) of one raw block whose root is [`cid`]: what a pinning
/// service imports to pin exactly that id.
pub fn car(bytes: &[u8]) -> Vec<u8> {
    let id = cid_bytes(bytes);
    // DAG-CBOR {"roots": [CID], "version": 1}
    let mut header = vec![0xa2, 0x65];
    header.extend_from_slice(b"roots");
    header.extend_from_slice(&[0x81, 0xd8, 0x2a, 0x58, (id.len() + 1) as u8, 0x00]);
    header.extend_from_slice(&id);
    header.push(0x67);
    header.extend_from_slice(b"version");
    header.push(0x01);
    let mut out = Vec::with_capacity(bytes.len() + 128);
    varint(header.len(), &mut out);
    out.extend_from_slice(&header);
    varint(id.len() + bytes.len(), &mut out);
    out.extend_from_slice(&id);
    out.extend_from_slice(bytes);
    out
}

/// A JSON string, escaped.
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a token's metadata says, besides its picture.
pub struct About<'a> {
    pub word: &'a str,
    pub address: &'a str,
    pub crew: &'a str,
    pub level: &'a str,
    pub tier: &'a str,
    /// The traits luck drew, as the card lists them.
    pub traits: &'a [(&'a str, &'a str)],
}

/// The token's metadata (SEP-50), as bytes: its picture through `gateway`,
/// at `image_cid`. Nothing in it depends on the token's id, so it is pinned
/// before the mint that assigns one.
pub fn metadata(about: &About, gateway: &str, image_cid: &str) -> Vec<u8> {
    let mut attributes = vec![
        ("Crew", about.crew),
        ("Level", about.level),
        ("Tier", about.tier),
        ("Word", about.word),
    ];
    attributes.extend(about.traits.iter().copied());
    let attributes: Vec<String> = attributes
        .iter()
        .map(|(t, v)| format!("{{\"trait_type\":{},\"value\":{}}}", json(t), json(v)))
        .collect();
    format!(
        "{{\"name\":{},\"description\":{},\"image\":{},\"external_url\":\"https://gaudy.dev/\",\"attributes\":[{}]}}",
        json(&format!("GAUDY · {}", about.word)),
        json(&format!(
            "{} of the {}, dripped by GAUDY on the address its buyer's machine ground out: {}. It is bound to that address.",
            about.word, about.crew, about.address
        )),
        json(&format!("{gateway}{image_cid}")),
        attributes.join(",")
    )
    .into_bytes()
}

#[cfg(feature = "art")]
/// A layer of the compiled art, by its manifest path.
pub fn layer(path: &str) -> Option<&'static [u8]> {
    crate::ART.iter().find(|(p, _)| *p == path).map(|(_, b)| *b)
}
