//! The newer version: looked up once at startup, downloaded, checked and put in
//! place of this program when the user says so.
//!
//! With WinHTTP and CNG, which are in Windows: no library is added.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::util::{self, wide};

const LATEST: &str = "https://api.github.com/repos/Le-Syl21/services_finder/releases/latest";
const FILE: &str = "services_finder.exe";

/// A release newer than this program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Its page, with what is new.
    pub page: String,
    url: String,
    sha256: String,
}

/// The latest release, when it is newer. No network, no answer: nothing to say.
pub fn look_up() -> Option<Release> {
    // To see the offer before there is something to offer: a debug build takes
    // itself for the version of this variable.
    let pretended = if cfg!(debug_assertions) {
        std::env::var("SF_UPDATE_AS").ok()
    } else {
        None
    };
    let current = pretended.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"));
    let json = get(LATEST).ok()?;
    newer(&String::from_utf8_lossy(&json), current)
}

fn newer(json: &str, current: &str) -> Option<Release> {
    let version = text(json, "tag_name")?.trim_start_matches('v').to_owned();
    if numbers(&version)? <= numbers(current)? {
        return None;
    }
    // The file's own fields come after its name.
    let file = json
        .match_indices("\"name\"")
        .map(|(i, _)| &json[i..])
        .find(|rest| text(rest, "name") == Some(FILE))?;
    Some(Release {
        version,
        page: text(json, "html_url")?.to_owned(),
        url: text(file, "browser_download_url")?.to_owned(),
        sha256: text(file, "digest")?
            .strip_prefix("sha256:")
            .filter(|hex| !hex.is_empty())?
            .to_owned(),
    })
}

/// The first text value of `key`. What GitHub gives for the keys read here has
/// nothing to unescape.
fn text<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let key = format!("\"{key}\"");
    let rest = json[json.find(&key)? + key.len()..].trim_start();
    let value = rest.strip_prefix(':')?.trim_start().strip_prefix('"')?;
    value.split('"').next()
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|n| n.parse().ok()).collect()
}

/// Downloads `release`, checks it against the SHA-256 GitHub gives, and puts it
/// in place of this program, which keeps running until it is closed.
pub fn install(release: &Release) -> Result<(), String> {
    let data = get(&release.url)?;
    if !sha256(&data).eq_ignore_ascii_case(&release.sha256) {
        return Err("SHA-256".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    replace(&exe, &data).map_err(|e| e.to_string())
}

fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

/// A running program cannot be written over, but it can be renamed.
fn replace(exe: &Path, data: &[u8]) -> std::io::Result<()> {
    let new = exe.with_extension("new.exe");
    std::fs::write(&new, data)?;
    let _ = std::fs::remove_file(old(exe));
    let done = std::fs::rename(exe, old(exe)).and_then(|()| {
        std::fs::rename(&new, exe).inspect_err(|_| {
            let _ = std::fs::rename(old(exe), exe);
        })
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}

/// Removes the version before this one, once it no longer runs.
pub fn remove_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old(&exe));
    }
}

/// Starts the program again, now the new version.
pub fn restart() -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?)
        .spawn()
        .map(drop)
}

fn sha256(data: &[u8]) -> String {
    let mut hash = [0u8; 32];
    // SAFETY: both lengths are those of the buffers; the algorithm handle is one of
    // the constants of Windows 10 and later.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null_mut(),
            0,
            data.as_ptr(),
            data.len() as u32,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    if status != 0 {
        return String::new(); // equal to no checksum: `newer` refuses empty ones
    }
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A WinHTTP handle, closed when it goes.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self, String> {
        if h.is_null() {
            return Err(last_error());
        }
        Ok(Self(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP gave us, closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last_error() -> String {
    // SAFETY: no arguments.
    util::error_text(unsafe { GetLastError() })
}

/// The content of an https address, redirections followed.
fn get(url: &str) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("https")?;
    let (host, path) = rest.split_once('/').ok_or("https")?;
    let (host, path) = (wide(host), wide(&format!("/{path}")));
    let agent = wide(concat!("services_finder/", env!("CARGO_PKG_VERSION")));
    let verb = wide("GET");
    let ok = |done: i32| if done == 0 { Err(last_error()) } else { Ok(()) };
    // SAFETY: every string is NUL-terminated and outlives its call, every handle is
    // checked, and the lengths are those of the buffers.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(
            session.0, 20_000, 20_000, 30_000, 30_000,
        ))?;
        let server = Handle::new(WinHttpConnect(
            session.0,
            host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            verb.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        ok(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(request.0, null_mut()))?;
        let (mut status, mut size) = (0u32, 4u32);
        ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        let mut data = Vec::new();
        let mut buffer = [0u8; 16384];
        loop {
            let mut read = 0;
            ok(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                return Ok(data);
            }
            data.extend_from_slice(&buffer[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{
  "html_url": "https://github.com/Le-Syl21/services_finder/releases/tag/v0.10.0",
  "tag_name": "v0.10.0", "name": "Services Finder 0.10.0",
  "assets": [{"name": "notes.txt", "digest": "sha256:00", "browser_download_url": "https://x/notes.txt"},
    {"name":"services_finder.exe","uploader":{"login":"bot"},"digest":"sha256:ab","browser_download_url":"https://x/services_finder.exe"}],
  "body": "Say \"name\": hello"
}"#;

    #[test]
    fn a_newer_release_is_found_with_its_file() {
        let release = newer(JSON, "0.9.0").unwrap();
        assert_eq!(release.version, "0.10.0");
        assert_eq!(release.sha256, "ab");
        assert_eq!(release.url, "https://x/services_finder.exe");
        assert!(release.page.ends_with("/v0.10.0"));
    }

    #[test]
    fn nothing_to_offer() {
        assert_eq!(newer(JSON, "0.10.0"), None);
        assert_eq!(newer(JSON, "1.0.0"), None);
        assert_eq!(newer(&JSON.replace("sha256:ab", "sha256:"), "0.9.0"), None);
        assert_eq!(newer(r#"{"message":"rate limit"}"#, "0.9.0"), None);
    }

    #[test]
    fn the_checksum_is_sha256() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_program_is_replaced_and_the_old_one_kept_aside() {
        let dir = std::env::temp_dir().join(format!("sf-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("my finder.exe");
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(old(&exe), "older").unwrap();
        replace(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old(&exe)).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
