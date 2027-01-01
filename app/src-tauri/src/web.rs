//! Gets one file from the internet, with what Windows has for that: its proxy, its certificates. Only the library and the look for a new version use it, and only while they are switched on.
//! It says "eq2cc" and which file it wants, nothing else.
/// Why there is nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Why { /** Nothing at this address. */ Missing, /** No connection, or no good answer. */ Offline, TooBig, /** Whoever asked does not want it any more. */ Stopped }

/// `url`: http or https, a host, maybe a port, a path.
fn parts(url: &str) -> Option<(bool, &str, u16, String)> {
    let (secure, r) = if let Some(r) = url.strip_prefix("https://") { (true, r) } else { (false, url.strip_prefix("http://")?) }; let (host, path) = r.split_once('/').unwrap_or((r, ""));
    let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().ok()?), None => (host, if secure { 443 } else { 80 }) }; (!host.is_empty()).then(|| (secure, host, port, format!("/{path}")))
}

pub fn get(url: &str, most: usize) -> Result<Vec<u8>, Why> { get_slowly(url, most, &mut |_| true) }
/// `step` hears how many bytes are there, and says whether to go on.
#[cfg(windows)]
pub fn get_slowly(url: &str, most: usize, step: &mut dyn FnMut(usize) -> bool) -> Result<Vec<u8>, Why> {
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::Networking::WinHttp::*};
    struct H(*mut core::ffi::c_void); impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { let _ = unsafe { WinHttpCloseHandle(self.0) }; } } }
    let h = |p: *mut core::ffi::c_void| if p.is_null() { Err(Why::Offline) } else { Ok(H(p)) }; let no = |_: windows::core::Error| Why::Offline;
    let (secure, host, port, path) = parts(url).ok_or(Why::Missing)?; let (host, path) = (HSTRING::from(host), HSTRING::from(path));
    // Every handle is closed by its `H`, and the texts live until the end of this function.
    unsafe {
        let s = h(WinHttpOpen(w!("eq2cc"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?; let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 8000, 15000);
        let c = h(WinHttpConnect(s.0, &host, port, 0))?; let r = h(WinHttpOpenRequest(c.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&3u32.to_le_bytes()));
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(no)?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(no)?;
        let (mut code, mut n) = (0u32, 4u32); WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&raw mut code).cast()), &mut n, std::ptr::null_mut()).map_err(no)?;
        match code { 200 => {} 400..=499 if code != 429 && code != 407 => return Err(Why::Missing), _ => return Err(Why::Offline) }
        let (mut all, mut part) = (vec![], vec![0u8; 1 << 16]);
        loop { let mut n = 0u32; WinHttpReadData(r.0, part.as_mut_ptr().cast(), part.len() as u32, &mut n).map_err(no)?; if n == 0 { return Ok(all); } all.extend_from_slice(&part[..n as usize]); if all.len() > most { return Err(Why::TooBig); } if !step(all.len()) { return Err(Why::Stopped); } }
    }
}
#[cfg(not(windows))]
pub fn get_slowly(url: &str, _: usize, _: &mut dyn FnMut(usize) -> bool) -> Result<Vec<u8>, Why> { parts(url).ok_or(Why::Missing)?; Err(Why::Offline) }

/// Text in an address.
pub fn escaped(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect() }
/// Opens a page in the player's own browser. Never while testing: then the address is written into a file.
pub fn open(url: &str) {
    if crate::testing() { let _ = std::fs::write(crate::home::beside().join("opened.txt"), url); return; }
    #[cfg(windows)] { if url.starts_with("https://github.com/") { browse(url); } }
}
/// Only for addresses that stand in our own source.
pub fn browse(url: &str) {
    #[cfg(windows)] { use windows::{core::{w, HSTRING, PCWSTR}, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}; unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) }; }
}

#[cfg(test)]
mod tests {
    use super::*; use std::io::{Read, Write};
    #[test] fn addresses() {
        assert_eq!(parts("https://a.b/c/d"), Some((true, "a.b", 443, "/c/d".into()))); assert_eq!(parts("http://127.0.0.1:81"), Some((false, "127.0.0.1", 81, "/".into()))); for bad in ["", "ftp://x/y", "https:///x", "http://a:b/"] { assert_eq!(parts(bad), None, "{bad}"); }
        assert_eq!(escaped("a b&c=ä\n"), "a%20b%26c%3D%C3%A4%0A");
    }
    /// GitHub sends every download on to another host. `cargo test -p eq2cc really -- --ignored`
    #[cfg(windows)]
    #[test] #[ignore = "asks the real GitHub"] fn really_from_github() { let b = String::from_utf8(get("https://github.com/DronaEQ2/eq2cc/releases/download/v0.5.0/eq2cc.exe.sha256", 4096).unwrap()).unwrap(); assert!(b.starts_with("544e9e88087a") && b.trim_end().ends_with("eq2cc.exe"), "{b}"); }
    #[cfg(windows)]
    #[test] fn a_file_that_is_there_one_that_is_not_and_one_that_never_ends() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for c in l.incoming() { let mut c = c.unwrap(); let mut b = [0; 2000]; let n = c.read(&mut b).unwrap_or(0); let q = String::from_utf8_lossy(&b[..n]).into_owned();
            let (code, body) = if q.starts_with("GET /here ") { ("200 OK", "hello".to_string()) } else if q.starts_with("GET /big ") { ("200 OK", "x".repeat(200_000)) } else if q.starts_with("GET /asks ") { ("200 OK", q.clone()) } else if q.starts_with("GET /broken ") { ("500 Oh", String::new()) } else { ("404 Not Found", "nothing".into()) };
            let _ = c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()); });
        assert_eq!(get(&format!("{at}/here"), 100), Ok(b"hello".to_vec())); assert_eq!(get(&format!("{at}/gone"), 100), Err(Why::Missing)); assert_eq!(get(&format!("{at}/big"), 100_000), Err(Why::TooBig)); assert_eq!(get(&format!("{at}/broken"), 100), Err(Why::Offline)); assert_eq!(get("http://127.0.0.1:9/x", 100), Err(Why::Offline));
        let mut seen = vec![]; assert_eq!(get_slowly(&format!("{at}/big"), 300_000, &mut |n| { seen.push(n); true }).unwrap().len(), 200_000); assert_eq!(seen.last(), Some(&200_000)); assert_eq!(get_slowly(&format!("{at}/big"), 300_000, &mut |_| false), Err(Why::Stopped));
        // What is sent: the file that is wanted, and that it is us. No name of a player, computer or language.
        let q = String::from_utf8(get(&format!("{at}/asks"), 5000).unwrap()).unwrap(); let mut names: Vec<String> = q.lines().skip(1).filter_map(|l| Some(l.split_once(':')?.0.to_lowercase())).collect(); names.sort(); assert_eq!(names, ["accept-encoding", "connection", "host", "user-agent"], "{q}"); assert!(q.contains("User-Agent: eq2cc\r\n"), "{q}");
    }
}
