//! Reads class and spell pictures out of the player's own EverQuest 2 folder. Nothing of Daybreak's is shipped with the app.
use base64::Engine;
use std::{fs, path::Path};

const UI: &str = "UI/Default";

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> { let i = s.find(a)? + a.len(); Some(&s[i..i + s[i..].find(b)?]) }

/// A plain 32-bit DDS picture: a 128 byte header, then blue, green, red, alpha.
fn dds32(b: &[u8]) -> Option<(usize, usize, &[u8])> {
    let u = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    if b.get(..4)? != b"DDS " || u(88)? != 32 || u(92)? != 0x00ff_0000 { return None; }
    let (h, w) = (u(12)?, u(16)?);
    Some((w, h, b.get(128..128 + w * h * 4)?))
}

/// The class symbol as a picture the page can show.
pub fn class_icon(game: &Path, class: &str) -> Option<String> {
    if class.is_empty() || !class.bytes().all(|c| c.is_ascii_lowercase()) { return None; }
    let ui = game.join(UI);
    let xml = String::from_utf8_lossy(&fs::read(ui.join("eq2ui_ImageStyles.xml")).ok()?).into_owned();
    let xml = &xml[xml.find("Namespace Name=\"subclass\"")?..];
    let style = &xml[xml.find(&format!("ImageStyle Name=\"{class}\""))?..];
    let rect: Vec<usize> = between(style, "SourceRect=\"", "\"")?.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let [x0, y0, x1, y1] = rect[..] else { return None };
    let raw = fs::read(ui.join(between(style, " Source=\"", "\"")?)).ok()?;
    let (w, h, px) = dds32(&raw)?;
    if x1 > w || y1 > h || x0 >= x1 || y0 >= y1 { return None; }
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 { for p in px[(y * w + x0) * 4..(y * w + x1) * 4].chunks(4) { out.extend([p[2], p[1], p[0], p[3]]); } }
    png_url(x1 - x0, y1 - y0, &out)
}

fn png_url(w: usize, h: usize, rgba: &[u8]) -> Option<String> {
    let mut file = vec![];
    let mut e = png::Encoder::new(&mut file, w as u32, h as u32);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(file)))
}

const CELL: usize = 42;

/// One 42 by 42 picture. Number n is in sheet n / 36 + 1, six to a row. The sheets are DXT3: blocks of 4 by 4 pixels, 16 bytes each,
/// first 4 bits of alpha per pixel, then two colours and 2 bits per pixel choosing between them and two mixes.
fn cell(game: &Path, n: i32) -> Option<Vec<[u8; 4]>> {
    let n = usize::try_from(n).ok()?;
    let b = fs::read(game.join(UI).join(format!("images/icons/icon_ss{}.dds", n / 36 + 1))).ok()?;
    let u = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let (h, w) = (u(12)?, u(16)?);
    let (x0, y0) = (n % 36 % 6 * CELL, n % 36 / 6 * CELL);
    if b.get(84..88)? != b"DXT3" || x0 + CELL > w || y0 + CELL > h || b.len() < 128 + w * h { return None; }
    let rgb = |c: u16| [(c >> 11 & 31) as u32, (c >> 5 & 63) as u32, (c & 31) as u32];
    let full = |c: [u32; 3]| [c[0] << 3 | c[0] >> 2, c[1] << 2 | c[1] >> 4, c[2] << 3 | c[2] >> 2];
    let mut out = Vec::with_capacity(CELL * CELL);
    for y in y0..y0 + CELL { for x in x0..x0 + CELL {
        let k = &b[128 + (y / 4 * (w / 4) + x / 4) * 16..][..16];
        let i = y % 4 * 4 + x % 4;
        let a = k[i / 2] >> (i % 2 * 4) & 15;
        let (c0, c1) = (full(rgb(u16::from_le_bytes([k[8], k[9]]))), full(rgb(u16::from_le_bytes([k[10], k[11]]))));
        let mix = |p: u32, q: u32| [0, 1, 2].map(|j| ((c0[j] * p + c1[j] * q) / (p + q)) as u8);
        let c = match k[12 + y % 4] >> (x % 4 * 2) & 3 { 0 => mix(1, 0), 1 => mix(0, 1), 2 => mix(2, 1), _ => mix(1, 2) };
        out.push([c[0], c[1], c[2], a * 17]);
    } }
    Some(out)
}

/// A spell's picture on its backdrop. -1 means there is no backdrop.
pub fn spell_icon(game: &Path, icon: i32, backdrop: i32) -> Option<String> {
    let mut out = cell(game, backdrop).unwrap_or_else(|| vec![[0; 4]; CELL * CELL]);
    for (o, t) in out.iter_mut().zip(cell(game, icon)?) {
        let (a, b) = (f32::from(t[3]) / 255.0, f32::from(o[3]) / 255.0);
        let all = a + b * (1.0 - a);
        for j in 0..3 { o[j] = if all > 0.0 { ((f32::from(t[j]) * a + f32::from(o[j]) * b * (1.0 - a)) / all).round() as u8 } else { 0 }; }
        o[3] = (all * 255.0).round() as u8;
    }
    png_url(CELL, CELL, &out.concat())
}
