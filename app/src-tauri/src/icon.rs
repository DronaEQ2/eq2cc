//! The program's own icon. Tauri gives the tray and the windows the biggest picture of `icon.ico`, and Windows shrinks that to a smudge.
//! The small pictures are drawn for their size, so each place gets the one that fits.
use std::io::Cursor;
use tauri::{image::Image, WebviewWindow};

const ICO: &[u8] = include_bytes!("../icons/icon.ico");

/// Size, start and length of every picture in the file.
fn list() -> Vec<(u32, usize, usize)> {
    let n = |at: usize, len: usize| ICO[at..at + len].iter().rev().fold(0usize, |a, b| a << 8 | *b as usize);
    (0..n(4, 2)).map(|i| 6 + i * 16).map(|e| (if ICO[e] == 0 { 256 } else { ICO[e] as u32 }, n(e + 12, 4), n(e + 8, 4))).collect()
}
/// The picture of this size, or else the next bigger one.
fn picture(size: u32) -> Option<Image<'static>> {
    let (_, at, len) = list().into_iter().filter(|p| p.0 >= size.min(256)).min_by_key(|p| p.0)?;
    let mut r = png::Decoder::new(Cursor::new(&ICO[at..at + len])).read_info().ok()?; let mut b = vec![0; r.output_buffer_size()?]; let i = r.next_frame(&mut b).ok()?;
    (i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight).then(|| Image::new_owned(b, i.width, i.height))
}

#[cfg(windows)]
pub fn tray() -> Option<Image<'static>> { use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON}; picture(unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32) }
#[cfg(not(windows))]
pub fn tray() -> Option<Image<'static>> { picture(32) }

/// The icon of a window: the small one, and the one on the taskbar, which is one and a half times as big.
/// Windows takes both out of the exe. It keeps them itself (`LR_SHARED`), so nothing has to be given back.
pub fn window(w: &WebviewWindow) {
    #[cfg(windows)] {
        use windows::{core::PCWSTR, Win32::{Foundation::{LPARAM, WPARAM}, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::{GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, SM_CXSMICON, WM_SETICON}}};
        let Ok(h) = w.hwnd() else { return };
        unsafe {
            let (Ok(exe), small) = (GetModuleHandleW(None), GetSystemMetrics(SM_CXSMICON).max(16)) else { return };
            for (what, size) in [(ICON_SMALL, small), (ICON_BIG, small * 3 / 2)] {
                // 32512 is the number Tauri gives the icon in the exe.
                if let Ok(i) = LoadImageW(Some(exe.into()), PCWSTR(32512 as _), IMAGE_ICON, size, size, LR_SHARED) { SendMessageW(h, WM_SETICON, Some(WPARAM(what as usize)), Some(LPARAM(i.0 as isize))); }
            }
        }
    }
    #[cfg(not(windows))] let _ = w;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_place_gets_a_picture_of_its_own_size() {
        // The tray and the taskbar at 100, 125, 150 and 200%, and the desktop.
        for s in [16, 20, 24, 30, 32, 36, 48, 256] { let p = picture(s).unwrap(); assert_eq!((p.width(), p.height(), p.rgba().len()), (s, s, (s * s * 4) as usize)); }
        assert_eq!(picture(28).unwrap().width(), 30, "the next bigger one"); assert_eq!(picture(400).unwrap().width(), 256);
        let p = picture(24).unwrap(); let at = |x: usize, y: usize| &p.rgba()[(y * 24 + x) * 4..][..4]; assert_eq!(at(0, 23)[3], 0, "a round corner"); assert_eq!((at(8, 19), at(13, 19)), (&[255, 217, 122, 255][..], &[255, 217, 122, 255][..]), "the two gold Cs, drawn for the tray");
    }
}
