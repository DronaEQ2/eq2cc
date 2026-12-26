//! Keeps finished fights on disk, on a thread of its own so that the meter never waits for it.
use crate::follow;
use eq2_parser::{fight::Fight, line::split_time, Tracker};
use eq2_store::Store;
use std::path::{Path, PathBuf};
use std::sync::{mpsc::{Receiver, RecvTimeoutError}, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// Before where a log was read up to last time, this much is read again: a fight may have been running just then.
const AGAIN: u64 = 8 << 20;
/// The list of fights is only written now and then. It can always be made again from the files.
const LIST: Duration = Duration::from_secs(300);

pub enum Job { Fight(String, Fight), Import(PathBuf), /** A log was put aside: from here to there. */ Moved(PathBuf, PathBuf) }
#[derive(Default)]
pub struct Shelf { pub store: Option<Store>,
    /// Old logs are being read.
    pub busy: bool,
    pub error: Option<String> }
pub type Shared = Mutex<Shelf>;

pub fn run(app: AppHandle, jobs: Receiver<Job>) {
    let store = Store::open(&crate::home::fights());                                                 // may take a while with years of fights, so the lock is not held
    let shelf = app.state::<Shared>(); shelf.lock().unwrap().store = Some(store); let _ = app.emit("saved", ());
    let mut listed = Instant::now();
    loop {
        match jobs.recv_timeout(Duration::from_secs(60)) {
            Ok(Job::Fight(server, f)) => { put(&app, &server, vec![f]); crate::triggers::remember(&app); }
            Ok(Job::Import(game)) => {
                shelf.lock().unwrap().busy = true; let _ = app.emit("saved", ());
                // The old ones first: where the reading stopped is known under the name they had before.
                if let Some(s) = shelf.lock().unwrap().store.as_mut() { s.read_misnamed_again(); }
                for log in follow::old_logs(&game).into_iter().chain(follow::logs(&game)) { import(&app, &log); }
                if let Some(s) = shelf.lock().unwrap().store.as_mut() { let _ = s.drop_misnamed(); }
                shelf.lock().unwrap().busy = false; list(&app); crate::triggers::remember(&app); let _ = app.emit("saved", ());
                let _ = app.emit("changed", ());                                          // more is known now, also about the fight on the screen
            }
            Ok(Job::Moved(from, to)) => { if let Some(s) = shelf.lock().unwrap().store.as_mut() { let (a, b) = (from.to_string_lossy(), to.to_string_lossy()); let n = s.log_read(&a); s.set_log_read(&b, n); s.set_log_read(&a, 0); } import(&app, &to); list(&app); }
            Err(RecvTimeoutError::Timeout) => {} Err(RecvTimeoutError::Disconnected) => return,
        }
        if listed.elapsed() > LIST { listed = Instant::now(); list(&app); }
    }
}
/// Also called when the meter closes.
pub fn list(app: &AppHandle) { if let Some(s) = app.state::<Shared>().lock().unwrap().store.as_mut() { let _ = s.flush(); } }

fn put(app: &AppHandle, server: &str, f: Vec<Fight>) {
    if f.is_empty() { return; }
    let shelf = app.state::<Shared>(); let mut a = shelf.lock().unwrap(); let Some(s) = a.store.as_mut() else { return };
    let (new, error) = match s.save(server, f) { Ok(n) => (n > 0, None), Err(e) => (true, Some(e.to_string())) };
    a.error = error; drop(a); if new { crate::warn::learned(app); let _ = app.emit("saved", ()); }
}

/// Reads what was added to a log since last time, and saves the fights in it that are not there yet.
fn import(app: &AppHandle, log: &Path) {
    let (Some((server, me)), Ok(size)) = (follow::owner(log), std::fs::metadata(log).map(|m| m.len())) else { return };
    let (shelf, name) = (app.state::<Shared>(), log.to_string_lossy().to_string());
    let far = |n: &str| shelf.lock().unwrap().store.as_ref().map_or(0, |s| s.log_read(n)); let mut read = far(&name);
    // Never seen under this name. If the log it comes from is shorter than what was read of it, this is what was read.
    let was = log.with_file_name(format!("eq2log_{me}.txt")); if read == 0 && was != log { let n = far(&was.to_string_lossy()); if n <= size && n > std::fs::metadata(&was).map_or(0, |m| m.len()) { read = n; } }
    let from = if size < read { 0 } else { read };
    if from == size { return; }
    let spells = app.state::<crate::Shared>().lock().unwrap().spells.clone(); let (mut t, mut found, mut last) = (Tracker::new(&me).knowing(&spells), vec![], 0);
    let end = follow::each_line(log, from.saturating_sub(AGAIN), |l| if let Some((at, s)) = split_time(l) { last = at; found.extend(t.feed(at, s)); if found.len() >= 100 { put(app, &server, std::mem::take(&mut found)); } });
    // A fight that is still going on is left to the meter itself.
    if crate::now() - last > 60 { found.extend(t.tick(last + 99)); }
    put(app, &server, found); let quick = t.quick_curses(); if !quick.is_empty() { app.state::<crate::Shared>().lock().unwrap().healers.add(&server, quick, crate::now()); }
    let mut a = shelf.lock().unwrap(); let failed = a.error.is_some(); if let (Some(s), Some(end), false) = (a.store.as_mut(), end, failed) { s.set_log_read(&name, end); }
}
