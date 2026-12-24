//! Follows whichever character's log is being written.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How much of an existing log to read at the start, so the last fights are there straight away.
const TAIL: u64 = 24 << 20;
const RESCAN: Duration = Duration::from_secs(2);

/// With the program in it, or at least with logs of the game. A folder named "logs" is not enough: Windows has one too.
pub fn is_game(p: &Path) -> bool { p.join("EverQuest2.exe").is_file() || !logs(p).is_empty() }
/// Who played there last and when, and how many characters have a log.
pub fn last_played(root: &Path) -> (Option<(String, i64)>, usize) {
    let all = logs(root); let when = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    (all.iter().filter_map(|p| Some((owner(p)?.1, when(state(p)?.1)))).max_by_key(|x| x.1), all.len())
}

/// `logs\Server\eq2log_Name.txt` -> (Server, Name)
pub fn owner(p: &Path) -> Option<(String, String)> {
    let name = p.file_name()?.to_str()?.strip_prefix("eq2log_")?.strip_suffix(".txt")?;
    Some((p.parent()?.file_name()?.to_str()?.into(), name.into()))
}
pub fn logs(root: &Path) -> Vec<PathBuf> {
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

pub struct Log { pub server: String, pub name: String, path: PathBuf, file: File, pos: u64, rest: Vec<u8>, skip_first: bool, zone: Option<String> }
impl Log {
    fn open(path: &Path, tail: u64) -> Option<Self> {
        let (server, name) = owner(path)?;
        let mut file = File::open(path).ok()?;
        // One byte early, so that when we land exactly on the start of a line, what gets thrown away is only the line break before it.
        let len = file.metadata().ok()?.len();
        let pos = if tail >= len { 0 } else { len - tail - 1 };
        let zone = zone_before(&mut file, pos);
        Some(Log { server, name, path: path.into(), file, pos, rest: vec![], skip_first: pos > 0, zone })
    }
    /// The complete lines written since the last call. Half a line is kept until the rest of it arrives.
    fn read(&mut self) -> Vec<String> {
        let len = self.file.metadata().map_or(self.pos, |m| m.len());
        if len < self.pos { self.pos = 0; self.rest.clear(); self.skip_first = false; }           // emptied or replaced
        if len == self.pos || self.file.seek(SeekFrom::Start(self.pos)).is_err() { return vec![]; }
        let mut new = Vec::with_capacity((len - self.pos) as usize);
        let Ok(n) = (&mut self.file).take(len - self.pos).read_to_end(&mut new) else { return vec![] };
        self.pos += n as u64;
        self.rest.append(&mut new);
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return vec![] };
        let whole: Vec<u8> = self.rest.drain(..=end).collect();
        let skip = usize::from(std::mem::take(&mut self.skip_first));
        self.zone.take().into_iter().chain(String::from_utf8_lossy(&whole).lines().skip(skip).map(String::from)).collect()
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
    fn rescan(&mut self) -> bool {
        self.scanned = Some(Instant::now());
        let all: Vec<(PathBuf, u64, SystemTime)> = logs(&self.root).into_iter().filter_map(|p| { let (n, t) = state(&p)?; Some((p, n, t)) }).collect();
        let grown = |p: &PathBuf, n: u64| self.sizes.get(p).is_none_or(|old| n > *old);
        let next = match &self.log {
            None => all.iter().max_by_key(|x| x.2).map(|x| (x.0.clone(), TAIL)),
            // Someone else's log is growing and this one is not: another character has logged in. Read only what is new.
            Some(l) if all.iter().any(|(p, n, _)| *p == l.path && grown(p, *n)) => None,
            Some(l) => all.iter().find(|(p, n, _)| *p != l.path && grown(p, *n)).map(|(p, n, _)| (p.clone(), n - self.sizes.get(p).copied().unwrap_or(0))),
        };
        self.sizes = all.into_iter().map(|(p, n, _)| (p, n)).collect();
        let Some(log) = next.and_then(|(p, tail)| Log::open(&p, tail)) else { return false };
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
    #[test] fn no_logs_yet() { let mut f = Follower::new(game("none")); assert_eq!(f.poll(), (false, vec![])); assert!(f.log.is_none()); }
}
