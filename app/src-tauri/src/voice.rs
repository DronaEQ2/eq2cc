//! The Windows voice, on a thread of its own: speaking takes longer than the next line of the log.
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// The same words again within this time are not said.
const AGAIN: Duration = Duration::from_secs(3);
/// `asked`: somebody pressed a button to hear it.
pub struct Say { pub words: String, pub loud: u8, pub asked: bool }

pub fn start() -> Sender<Say> { let (tx, rx) = channel(); std::thread::spawn(move || run(rx)); tx }
fn run(rx: Receiver<Say>) {
    let mut said: HashMap<String, Instant> = HashMap::new();
    while let Ok(mut s) = rx.recv() {
        // It was still talking while more came: only the newest two are worth hearing.
        let mut more: Vec<Say> = rx.try_iter().collect(); if !more.is_empty() { more.insert(0, s); let n = more.len().saturating_sub(2); let mut m = more.into_iter().skip(n); s = m.next().unwrap(); for x in m { one(s, &mut said); s = x; } }
        one(s, &mut said);
    }
}
fn one(s: Say, said: &mut HashMap<String, Instant>) {
    if s.words.trim().is_empty() || s.loud == 0 || !s.asked && said.get(&s.words).is_some_and(|t| t.elapsed() < AGAIN) { return; }
    said.insert(s.words.clone(), Instant::now()); let t = Instant::now(); let r = speak(&s.words, if crate::testing() { 0 } else { s.loud });
    // While trying things out it is silent, and writes down what it would have said.
    if crate::testing() { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("eq2cc-test-voice.txt")) { let _ = writeln!(f, "{}\t{}\t{r:?}\t{} ms", crate::warn::ms(), s.words, t.elapsed().as_millis()); } }
}
/// One of the sounds that come with Windows. Only these: a trigger from somebody else can name no other file.
pub fn sound(name: &str) {
    let file = match name { "Ding" => "ding.wav", "Chimes" => "chimes.wav", "Chord" => "chord.wav", "Notify" => "notify.wav", "Alarm" => "Alarm01.wav", _ => return }; if crate::testing() { return; }
    #[cfg(windows)] { use windows::{core::HSTRING, Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT}}; let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()); let _ = unsafe { PlaySoundW(&HSTRING::from(format!("{dir}\\Media\\{file}")), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT) }; }
    #[cfg(not(windows))] let _ = file;
}
#[cfg(windows)]
fn speak(words: &str, loud: u8) -> windows::core::Result<()> {
    use windows::{core::HSTRING, Win32::{Media::Speech::{ISpVoice, SpVoice, SPF_IS_NOT_XML, SPVPRI_OVER}, System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED}}};
    // A new one each time: it then speaks through whatever is the sound device by now.
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let v: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
        // Over the voices of other programs. Without this Windows lets it wait until those have finished, seconds later.
        v.SetPriority(SPVPRI_OVER)?; v.SetVolume(loud.into())?; v.SetRate(1)?; v.Speak(&HSTRING::from(words), SPF_IS_NOT_XML.0 as u32, None) }
}
#[cfg(not(windows))]
fn speak(_: &str, _: u8) -> Result<(), String> { Ok(()) }
