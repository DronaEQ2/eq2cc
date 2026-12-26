//! Puts a log that has grown too big aside, as ACT does: `eq2log_Name.txt` becomes `eq2log_Name.2026.12.26.txt` in the same folder, and an empty one takes its place.
//! Off unless the player wants it. The game never does this itself, so a log only grows. Nothing is ever deleted or written over.
use chrono::{Local, NaiveDate};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What ACT suggests for EverQuest II, and the most it accepts.
pub const USUAL: u32 = 64;
pub const MOST: u32 = 1024;

#[derive(Debug, PartialEq)]
pub enum Split { Done(PathBuf), /** Small enough, or there is one of today already. */ Not, /** The game, ACT or we ourselves have it open. */ Busy, Failed(String) }

pub fn today() -> NaiveDate { Local::now().date_naive() }
fn name(log: &Path, day: NaiveDate) -> Option<PathBuf> { Some(log.with_file_name(format!("{}.{}.txt", log.file_stem()?.to_str()?, day.format("%Y.%m.%d")))) }
/// Opened for ourselves alone, which only works while nobody else has it. Without this the game could go on writing into the old one.
#[cfg(windows)]
fn alone(log: &Path) -> std::io::Result<()> { use std::os::windows::fs::OpenOptionsExt; OpenOptions::new().read(true).write(true).share_mode(0).open(log).map(drop) }
#[cfg(not(windows))]
fn alone(log: &Path) -> std::io::Result<()> { OpenOptions::new().read(true).write(true).open(log).map(drop) }

pub fn split(log: &Path, mb: u32, day: NaiveDate) -> Split {
    if fs::metadata(log).map_or(0, |m| m.len()) <= u64::from(mb) << 20 { return Split::Not; }
    let Some(to) = name(log, day).filter(|t| !t.exists()) else { return Split::Not };
    // 32: somebody else has it open.
    match alone(log) { Err(e) if e.raw_os_error() == Some(32) => return Split::Busy, Err(e) => return Split::Failed(e.to_string()), Ok(()) => {} }
    if let Err(e) = fs::rename(log, &to) { return Split::Failed(e.to_string()); }
    // A line break and nothing else, as from ACT. Should the game have been quicker, its file stays as it is.
    if let Ok(mut f) = OpenOptions::new().write(true).create_new(true).open(log) { let _ = f.write_all(b"\r\n"); }
    Split::Done(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("eq2split-{}-{n}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d.join("eq2log_Hero.txt") }
    const DAY: NaiveDate = NaiveDate::from_ymd_opt(2026, 3, 7).unwrap();
    fn big(p: &Path, c: u8) { fs::write(p, vec![c; (1 << 20) + 1]).unwrap(); }

    #[test] fn like_act() {
        let p = at("act"); fs::write(&p, vec![b'a'; 1 << 20]).unwrap(); assert_eq!(split(&p, 1, DAY), Split::Not, "exactly 1 MB is not over it");
        big(&p, b'a'); let to = p.with_file_name("eq2log_Hero.2026.03.07.txt"); assert_eq!(split(&p, 1, DAY), Split::Done(to.clone())); assert_eq!(fs::read(&p).unwrap(), b"\r\n"); assert_eq!(fs::read(&to).unwrap(), vec![b'a'; (1 << 20) + 1]);
        // Too big again on the same day: it waits, and the first one stays as it is.
        big(&p, b'b'); assert_eq!(split(&p, 1, DAY), Split::Not); assert_eq!((fs::read(&to).unwrap()[0], fs::read(&p).unwrap()[0]), (b'a', b'b')); assert!(matches!(split(&p, 1, DAY.succ_opt().unwrap()), Split::Done(_)));
    }
    #[cfg(windows)]
    #[test] fn never_while_somebody_has_it_open() {
        let p = at("open"); big(&p, b'a'); let f = OpenOptions::new().append(true).open(&p).unwrap(); assert_eq!(split(&p, 1, DAY), Split::Busy); assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
        drop(f); assert!(matches!(split(&p, 1, DAY), Split::Done(_)));
    }
    #[test] fn one_that_is_not_there() { assert_eq!(split(&at("none"), 1, DAY), Split::Not); }
}
