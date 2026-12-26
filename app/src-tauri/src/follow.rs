//! Follows whichever character's log is being written.
use crate::split::{self, Split};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How much of an existing log to read at the start, so the last fights are there straight away.
const TAIL: u64 = 24 << 20;
const RESCAN: Duration = Duration::from_secs(2);

/// With the program in it, or at least with logs of the game. A folder named "logs" is not enough: Windows has one too.
pub fn is_game(p: &Path) -> bool { p.join("EverQuest2.exe").is_file() || !all(p).is_empty() }
/// Who played there last and when, and how many characters have a log.
pub fn last_played(root: &Path) -> (Option<(String, i64)>, usize) {
    let all = logs(root); let when = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    (all.iter().filter_map(|p| Some((owner(p)?.1, when(state(p)?.1)))).max_by_key(|x| x.1), all.len())
}

/// `eq2log_Name.txt` -> the name, and what stands behind it. A name in the game is only letters, so anything more is an old log that was put aside: ACT calls it `eq2log_Name.2026.12.26.txt`, as we do.
fn named(p: &Path) -> Option<(&str, &str)> {
    let n = p.file_name()?.to_str()?.strip_prefix("eq2log_")?.strip_suffix(".txt")?; let i = n.find(|c: char| !c.is_alphabetic()).unwrap_or(n.len());
    (i > 0).then(|| n.split_at(i))
}
/// `logs\Server\eq2log_Name.txt` -> (Server, Name), and the same for an old one.
pub fn owner(p: &Path) -> Option<(String, String)> { Some((p.parent()?.file_name()?.to_str()?.into(), named(p)?.0.into())) }
/// The logs the game writes, one for each character.
pub fn logs(root: &Path) -> Vec<PathBuf> { all(root).into_iter().filter(|p| named(p).is_some_and(|n| n.1.is_empty())).collect() }
/// Those that were put aside.
pub fn old_logs(root: &Path) -> Vec<PathBuf> { all(root).into_iter().filter(|p| named(p).is_some_and(|n| !n.1.is_empty())).collect() }
/// Those put aside from this log with a date behind the name, the newest first. Only these: a copy somebody made has the same lines again.
fn dated(log: &Path) -> Vec<PathBuf> {
    let day = |s: &str| s.len() == 11 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 0 | 5 | 8) { b == b'.' } else { b.is_ascii_digit() }); let Some((name, _)) = named(log) else { return vec![] };
    let mut v: Vec<PathBuf> = log.parent().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| named(p).is_some_and(|(n, s)| n == name && day(s))).collect();
    v.sort_by(|a, b| b.file_name().cmp(&a.file_name())); v
}
fn all(root: &Path) -> Vec<PathBuf> {
    let dir = root.join("logs");
    let sub = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir());
    sub.chain([dir.clone()]).flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path())).filter(|p| owner(p).is_some()).collect()
}
/// Asked through an open handle: Windows leaves the folder listing out of date while the game has the file open.
fn state(p: &Path) -> Option<(u64, SystemTime)> { let m = File::open(p).ok()?.metadata().ok()?; Some((m.len(), m.modified().ok()?)) }

/// The last line before this place that says which zone we entered. Without it, fights near the start of what is read would not know where they were.
fn zone_before(file: &mut File, pos: u64) -> Option<String> {
    const STEP: u64 = 1 << 20; const MARK: &[u8] = b"] You have entered "; let (mut end, mut buf) = (pos, vec![]);
    while end > 0 && pos - end < 64 * STEP {
        // A little overlap, or a line across two pieces would be missed.
        let from = end.saturating_sub(STEP); let to = (end + 400).min(pos);
        buf.clear(); file.seek(SeekFrom::Start(from)).ok()?; file.take(to - from).read_to_end(&mut buf).ok()?;
        let line = |i: usize| { let a = buf[..i].iter().rposition(|b| *b == b'\n')? + 1; let z = i + buf[i..].iter().position(|b| *b == b'\n')?; Some(String::from_utf8_lossy(&buf[a..z]).trim_end().to_string()) };
        // Only the game writes it straight after the time. In chat somebody's name comes first.
        if let Some(l) = buf.windows(MARK.len()).enumerate().rev().filter(|(_, w)| *w == MARK).find_map(|(i, _)| line(i)) { return Some(l); }
        end = from;
    }
    None
}
/// Goes through a log from about `from` to its end, a line at a time, starting with the zone we were in. Returns how far it got.
pub fn each_line(path: &Path, from: u64, mut f: impl FnMut(&str)) -> Option<u64> {
    let mut file = File::open(path).ok()?; let len = file.metadata().ok()?.len(); let from = from.min(len);
    if let Some(z) = zone_before(&mut file, from) { f(&z); }
    file.seek(SeekFrom::Start(from.saturating_sub(1))).ok()?; let mut r = BufReader::with_capacity(1 << 20, file.take(len - from.saturating_sub(1))); let (mut at, mut buf) = (from.saturating_sub(1), vec![]);
    if from > 0 { at += r.read_until(b'\n', &mut buf).ok()? as u64; }
    loop { buf.clear(); let n = r.read_until(b'\n', &mut buf).ok()?; if n == 0 || buf.last() != Some(&b'\n') { return Some(at); } at += n as u64; f(String::from_utf8_lossy(&buf).trim_end()); }
}

/// The end of what was put aside from this log, the oldest line first.
fn aside(log: &Path, most: u64, mut f: impl FnMut(&str)) {
    let (mut left, mut v) = (most, vec![]);
    for p in dated(log) { if left == 0 { break; } let n = fs::metadata(&p).map_or(0, |m| m.len()); v.push((p, n.saturating_sub(left))); left = left.saturating_sub(n); }
    for (p, from) in v.iter().rev() { each_line(p, *from, &mut f); }
}
/// The last lines of a log, this many bytes of them, also where it was put aside in between.
pub fn recent(log: &Path, most: u64, mut f: impl FnMut(&str)) { let n = state(log).map_or(0, |s| s.0); aside(log, most.saturating_sub(n), &mut f); each_line(log, n.saturating_sub(most), f); }

/// Which file this really is, whatever its name is by now.
#[cfg(windows)]
fn id(f: &File) -> Option<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle; use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION}}; let mut i = BY_HANDLE_FILE_INFORMATION::default();
    // The handle is open as long as `f` is.
    unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i) }.ok()?; Some((i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow))
}
#[cfg(not(windows))]
fn id(f: &File) -> Option<(u64, u64)> { use std::os::unix::fs::MetadataExt; let m = f.metadata().ok()?; Some((m.dev(), m.ino())) }

pub struct Log { pub server: String, pub name: String, pub path: PathBuf, file: File, pos: u64, rest: Vec<u8>, skip_first: bool, /** Lines that come before the first one of the file. */ first: Vec<String> }
impl Log {
    fn open(path: &Path, tail: u64) -> Option<Self> {
        let (server, name) = owner(path)?;
        let mut file = File::open(path).ok()?;
        // One byte early, so that when we land exactly on the start of a line, what gets thrown away is only the line break before it.
        let len = file.metadata().ok()?.len();
        let pos = if tail >= len { 0 } else { len - tail - 1 };
        let first = zone_before(&mut file, pos).into_iter().collect();
        Some(Log { server, name, path: path.into(), file, pos, rest: vec![], skip_first: pos > 0, first })
    }
    /// The one we read was renamed, moved or deleted, and there is a new one in its place. As long as that is empty we stay: the game could still be writing into the old one.
    fn replaced(&self) -> bool {
        let len = || self.file.metadata().map_or(0, |m| m.len()); let before = len(); let Some(new) = File::open(&self.path).ok() else { return false }; let Ok(n) = new.metadata().map(|m| m.len()) else { return false };
        // Some network drives give a file another number each time. The size tells then that it is the same.
        n > 2 && id(&new) != id(&self.file) && !(before..=len()).contains(&n)
    }
    /// The complete lines written since the last call. Half a line is kept until the rest of it arrives.
    fn read(&mut self) -> Vec<String> {
        let len = self.file.metadata().map_or(self.pos, |m| m.len());
        if len < self.pos { self.pos = 0; self.rest.clear(); self.skip_first = false; }           // emptied or replaced
        let mut out = std::mem::take(&mut self.first);
        if len == self.pos || self.file.seek(SeekFrom::Start(self.pos)).is_err() { return out; }
        let mut new = Vec::with_capacity((len - self.pos) as usize);
        let Ok(n) = (&mut self.file).take(len - self.pos).read_to_end(&mut new) else { return out };
        self.pos += n as u64;
        self.rest.append(&mut new);
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return out };
        let whole: Vec<u8> = self.rest.drain(..=end).collect();
        let skip = usize::from(std::mem::take(&mut self.skip_first));
        out.extend(String::from_utf8_lossy(&whole).lines().skip(skip).map(String::from)); out
    }
}

pub struct Follower { root: PathBuf, pub log: Option<Log>, sizes: HashMap<PathBuf, u64>, scanned: Option<Instant> }
impl Follower {
    pub fn new(root: PathBuf) -> Self { Follower { root, log: None, sizes: HashMap::new(), scanned: None } }

    /// New lines, and whether they come from a different character than before.
    pub fn poll(&mut self) -> (bool, Vec<String>) {
        let switched = self.scanned.is_none_or(|t| t.elapsed() >= RESCAN) && self.rescan();
        (switched, self.log.as_mut().map(Log::read).unwrap_or_default())
    }
    /// Puts every log aside that is bigger than this many MB. Not the one the game may be writing: that waits until the game is closed. Says what it moved from where to where, and what went wrong.
    pub fn split(&mut self, mb: u32, playing: impl FnOnce() -> bool) -> (Vec<(PathBuf, PathBuf)>, Option<String>) {
        let mut big: Vec<(PathBuf, u64, SystemTime)> = logs(&self.root).into_iter().filter_map(|p| { let (n, t) = state(&p)?; Some((p, n, t)) }).collect(); let newest = big.iter().max_by_key(|x| x.2).map(|x| x.0.clone());
        big.retain(|x| x.1 > u64::from(mb) << 20); if big.is_empty() { return (vec![], None); }
        if playing() { let mine = self.log.as_ref().map(|l| l.path.clone()); big.retain(|x| Some(&x.0) != mine.as_ref() && Some(&x.0) != newest.as_ref()); }
        let (mut moved, mut wrong) = (vec![], None);
        for (p, ..) in big {
            // Ours has to be closed first. What it still had to say is kept.
            let ours = if self.log.as_ref().is_some_and(|l| l.path == p) { self.log.take().map(|mut l| { let v = l.read(); (l.server, l.name, l.pos, l.rest, v) }) } else { None };
            let done = split::split(&p, mb, split::today()); let new = matches!(done, Split::Done(_));
            if let (Some((server, name, pos, rest, first)), Ok(file)) = (ours, File::open(&p)) { self.log = Some(Log { server, name, path: p.clone(), file, pos: if new { 0 } else { pos }, rest: if new { vec![] } else { rest }, skip_first: false, first }); }
            match done { Split::Done(to) => { self.sizes.insert(p.clone(), 2); moved.push((p, to)); } Split::Failed(e) => wrong = Some(e), Split::Not | Split::Busy => {} }
        }
        (moved, wrong)
    }
    fn rescan(&mut self) -> bool {
        self.scanned = Some(Instant::now());
        // The same character and perhaps the same fight: no reason to start over.
        if self.log.as_ref().is_some_and(Log::replaced) { let new = self.log.as_ref().and_then(|l| Log::open(&l.path, u64::MAX)); if let (Some(mut n), Some(old)) = (new, self.log.as_mut()) { n.first = old.read(); self.log = Some(n); } }
        let all: Vec<(PathBuf, u64, SystemTime)> = logs(&self.root).into_iter().filter_map(|p| { let (n, t) = state(&p)?; Some((p, n, t)) }).collect();
        let grown = |p: &PathBuf, n: u64| self.sizes.get(p).is_none_or(|old| n > *old);
        let next = match &self.log {
            None => all.iter().max_by_key(|x| x.2).map(|x| (x.0.clone(), TAIL)),
            // Someone else's log is growing and this one is not: another character has logged in. Read only what is new.
            Some(l) if all.iter().any(|(p, n, _)| *p == l.path && grown(p, *n)) => None,
            Some(l) => all.iter().find(|(p, n, _)| *p != l.path && grown(p, *n)).map(|(p, n, _)| (p.clone(), (n - self.sizes.get(p).copied().unwrap_or(0)).min(TAIL))),
        }; let start = self.log.is_none();
        self.sizes = all.into_iter().map(|(p, n, _)| (p, n)).collect();
        let Some(log) = next.and_then(|(p, tail)| Log::open(&p, tail)) else { return false };
        // It was put aside lately: the last fights are in the one before.
        let mut log = log; if start && log.pos == 0 { let mut v = vec![]; aside(&log.path, TAIL.saturating_sub(state(&log.path).map_or(0, |s| s.0)), |l| v.push(l.to_string())); log.first = v; }
        self.log = Some(log);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn game(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eq2meter-{}-{name}", std::process::id())); let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("logs/Server")).unwrap(); d
    }
    fn add(d: &Path, who: &str, s: &str) { fs::OpenOptions::new().create(true).append(true).open(d.join(format!("logs/Server/eq2log_{who}.txt"))).unwrap().write_all(s.as_bytes()).unwrap(); }
    fn again(f: &mut Follower) -> (bool, Vec<String>) { f.scanned = None; f.poll() }

    #[test] fn half_a_line_waits_for_the_rest() {
        let d = game("half"); add(&d, "Hero", "one\r\ntw"); let mut f = Follower::new(d);
        assert_eq!(f.poll(), (true, vec!["one".to_string()])); add(&f.root, "Hero", "o\r\n"); assert_eq!(f.poll(), (false, vec!["two".to_string()])); assert!(f.poll().1.is_empty());
    }
    #[test] fn starts_near_the_end_on_a_whole_line() {
        let d = game("tail"); add(&d, "Hero", "aaaa\nbbbb\ncccc\n"); let mut l = Log::open(&d.join("logs/Server/eq2log_Hero.txt"), 7).unwrap(); assert_eq!(l.read(), ["cccc"]);
        assert_eq!(Log::open(&d.join("logs/Server/eq2log_Hero.txt"), 10).unwrap().read(), ["bbbb", "cccc"], "exactly on a line start");
    }
    #[test] fn knows_the_zone_from_before_where_it_starts() {
        let z = "(5)[Sun Dec 20 20:54:51 2026] You have entered Pit [Heroic]."; let far = "x\n".repeat(700_000);
        let d = game("zone"); add(&d, "Hero", &format!("(1)[a b] You have entered Hall.\r\n{z}\r\n(6)[a b] \\aPC 1 A:A\\/a says, \"] You are\"\n{far}aaaa\nbbbb\n")); let p = d.join("logs/Server/eq2log_Hero.txt");
        assert_eq!(Log::open(&p, 7).unwrap().read(), [z, "bbbb"]);
        let len = fs::metadata(&p).unwrap().len(); let mut l = vec![]; assert_eq!(each_line(&p, len - 7, |s| l.push(s.to_string())), Some(len)); assert_eq!(l, [z, "bbbb"]);
        l.clear(); each_line(&p, 0, |s| l.push(s.to_string())); assert_eq!((l.len(), l[1].as_str()), (700_005, z));
        add(&d, "Hero", "half"); assert_eq!(each_line(&p, len, |_| {}), Some(len), "half a line is left for later");
    }
    #[test] fn moves_to_the_character_being_played() {
        let d = game("switch"); add(&d, "Hero", "h1\n"); let mut f = Follower::new(d); f.poll(); again(&mut f);
        add(&f.root, "Alt", "a1\n"); assert_eq!(again(&mut f), (true, vec!["a1".to_string()])); assert_eq!(f.log.as_ref().unwrap().name, "Alt");
        assert!(!again(&mut f).0); add(&f.root, "Hero", "h2\n"); assert_eq!(again(&mut f), (true, vec!["h2".to_string()]));
    }
    #[test] fn an_emptied_log_starts_over() {
        let d = game("empty"); add(&d, "Hero", "long line here\n"); let mut f = Follower::new(d); f.poll();
        fs::write(f.root.join("logs/Server/eq2log_Hero.txt"), "x\n").unwrap(); assert_eq!(f.poll().1, ["x"]);
    }
    fn path(d: &Path, who: &str) -> PathBuf { d.join(format!("logs/Server/eq2log_{who}.txt")) }
    fn first(f: &mut Follower) -> Vec<String> { again(f).1 }
    #[test] fn an_old_log_is_not_somebody_else() {
        let d = game("old"); add(&d, "Hero", "n\n"); for w in ["Hero.2026.12.26", "Hero.2026.12.27", "Hero - Copy", "Alt.2026.12.26"] { add(&d, w, &format!("{w}\n")); }
        assert_eq!((logs(&d).len(), old_logs(&d).len()), (1, 4)); assert!(old_logs(&d).iter().chain(&logs(&d)).all(|p| ["Hero", "Alt"].contains(&owner(p).unwrap().1.as_str()))); assert_eq!(last_played(&d).1, 1);
        let mut v = vec![]; recent(&path(&d, "Hero"), 999, |l| v.push(l.to_string())); assert_eq!(v, ["Hero.2026.12.26", "Hero.2026.12.27", "n"], "in order, and nothing twice"); v.clear(); recent(&path(&d, "Hero"), 2 + 16, |l| v.push(l.to_string())); assert_eq!(v, ["Hero.2026.12.27", "n"]);
        let mut f = Follower::new(d); assert_eq!(f.poll(), (true, vec!["Hero.2026.12.26".into(), "Hero.2026.12.27".into(), "n".into()]), "the last fights are there after a split"); assert_eq!(f.log.as_ref().unwrap().name, "Hero");
    }
    #[test] fn act_renames_the_log_we_read() {
        let d = game("renamed"); add(&d, "Hero", "old\n"); let mut f = Follower::new(d.clone()); f.poll(); again(&mut f); add(&d, "Hero", "last\n"); fs::rename(path(&d, "Hero"), path(&d, "Hero.2026.12.26")).unwrap(); add(&d, "Hero", "\r\n");
        assert_eq!(again(&mut f), (false, vec!["last".into()]), "still the same person"); add(&d, "Hero.2026.12.26", "late\n"); assert_eq!(first(&mut f), ["late"], "the game still writes into the old one");
        for i in 0..4 { add(&d, "Hero", &format!("new{i}\n")); let (s, v) = again(&mut f); assert!(!s); assert_eq!(v.last().unwrap(), &format!("new{i}")); } assert_eq!(f.log.as_ref().unwrap().name, "Hero");
    }
    #[test] fn the_log_we_read_is_moved_away() {
        let d = game("moved"); add(&d, "Hero", "a long line from before\n"); let mut f = Follower::new(d.clone()); f.poll(); again(&mut f); fs::rename(path(&d, "Hero"), d.join("elsewhere.txt")).unwrap(); assert!(first(&mut f).is_empty());
        add(&d, "Hero", "new1\n"); assert_eq!(again(&mut f), (false, vec!["new1".into()])); add(&d, "Hero", "new2\n"); assert_eq!(first(&mut f), ["new2"]);
    }
    #[test] fn splits_what_nobody_writes() {
        let d = game("split"); let long = format!("{}\n", "x".repeat((1 << 20) + 9)); add(&d, "Alt", &long); std::thread::sleep(Duration::from_millis(30)); add(&d, "Hero", &long); let mut f = Follower::new(d.clone()); f.poll(); again(&mut f); let day = split::today().format("%Y.%m.%d");
        assert!(f.split(2, || true).0.is_empty()); let (m, e) = f.split(1, || true); assert_eq!((m.len(), e), (1, None), "the game is running: only the one of the other character"); assert_eq!(m[0].1, path(&d, &format!("Alt.{day}")));
        add(&d, "Hero", "tail\n"); let (m, _) = f.split(1, || false); assert_eq!(m, [(path(&d, "Hero"), path(&d, &format!("Hero.{day}")))]); assert_eq!(again(&mut f), (false, vec!["tail".into(), "".into()]), "nothing is lost");
        add(&d, "Hero", "new\n"); assert_eq!(again(&mut f), (false, vec!["new".into()])); assert!(!again(&mut f).0); assert_eq!(logs(&d).len(), 2);
    }
    #[test] fn no_logs_yet() { let mut f = Follower::new(game("none")); assert_eq!(f.poll(), (false, vec![])); assert!(f.log.is_none()); }
}
