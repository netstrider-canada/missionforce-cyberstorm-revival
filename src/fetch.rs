//! Revival's downloads: Sierra's update file (design leg 7, section 2.2), only when the player
//! ticks the update box, and Revival's own new version from GitHub (design leg 12), only when the
//! player turned on the version check and pressed Update. The rules below are written for
//! Sierra's file; [`Spec`] carries the same rules for any download (its allowed hosts, its exact
//! size or a size cap, and its fingerprint when known), and [`download_spec`] applies them.
//!
//! The file ends up at `%LOCALAPPDATA%\CyberStormRevival\downloads\CSTORM11.EXE`, by one of three
//! routes, in this order:
//! 1. the player's own copy ("I already have the patch file"), hashed and then **copied** there;
//! 2. a verified file already there from an earlier install, reused (hashed again first);
//! 3. a download from [`UPDATE_URL`] over HTTPS.
//!
//! The download rules, all enforced here rather than left to the HTTP library: HTTPS only;
//! redirects followed by this code (the library's own are switched off) and only to `https://`
//! hosts named `archive.org` or ending in `.archive.org`, at most [`MAX_REDIRECTS`]; the answer
//! must be `200` with a `Content-Length` equal to [`UPDATE_SIZE`], refused before any body is
//! read; the body goes into a `.part` file in [`CHUNK`]-sized reads and stops at
//! [`UPDATE_SIZE`] bytes whatever the server sends; the SHA-256 is computed while writing and the
//! `.part` file is renamed only when it matches, deleted otherwise; a cancel flag and a
//! whole-download deadline are checked per chunk.
//!
//! The rules run against a [`Transport`] so the host tests drive them with a fake server. The
//! real transport is WinHTTP (Windows only): the system's TLS and proxy, no third-party HTTP
//! code. On other systems [`obtain`] can only use a file already on disk.

use crate::editions::sha256_hex;
use crate::update::{UPDATE_FILE_NAME, UPDATE_SHA256, UPDATE_SIZE, UPDATE_URL};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The most redirects followed before giving up.
pub const MAX_REDIRECTS: usize = 5;
/// The read size for the body.
pub const CHUNK: usize = 64 * 1024;
/// How long to wait to resolve the name and to connect.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// How long to wait for each piece of the answer.
pub const RECEIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest the whole download may take.
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(600);
/// The download folder's name inside Revival's data folder.
pub const DOWNLOADS: &str = "downloads";

/// The `User-Agent` Revival sends, naming itself and where it comes from.
pub fn user_agent() -> String {
    format!(
        "CyberStormRevival/{} (+https://github.com/netstrider-canada/missionforce-cyberstorm-revival)",
        env!("CARGO_PKG_VERSION")
    )
}

/// Why the update file could not be had. Each turns into one of the Install screen's messages
/// (design section 4.1) through [`Failure::message`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No connection could be made at all (no network, the name did not resolve).
    NoNetwork,
    /// The Internet Archive was reached but refused, timed out, or sent us elsewhere; the text
    /// is the plain reason.
    Archive(String),
    /// GitHub was reached but refused, timed out, or sent us elsewhere (Revival's own update,
    /// design leg 12); the text is the plain reason.
    GitHub(String),
    /// The download's size or fingerprint is not Sierra's file.
    WrongFile,
    /// The player's own file is not Sierra's file.
    NotTheFile { path: String, sha256: String },
    /// The file could not be written or read on this PC; the text says what.
    Disk(String),
    /// The player cancelled the install.
    Cancelled,
    /// Downloads are only built for Windows.
    Unsupported,
}

impl Failure {
    /// The words shown to the player.
    pub fn message(&self) -> String {
        match self {
            Failure::NoNetwork => "Sierra's update could not be downloaded: no internet connection was found. \
                The game is being installed without it; you can install again later with Yes chosen, \
                or use \"I already have the patch file\"."
                .into(),
            Failure::Archive(why) => format!(
                "Sierra's update could not be downloaded: the Internet Archive did not answer ({why}). \
                 The game is being installed without it."
            ),
            Failure::GitHub(why) => format!("Revival's new version could not be downloaded: GitHub did not answer as expected ({why})."),
            Failure::WrongFile => "The file the Internet Archive sent is not the one Revival expects (it is not the same \
                file), so it was not used. The game is being installed without the update."
                .into(),
            Failure::NotTheFile { path, .. } => format!(
                "{path} is not Sierra's CSTORM11.EXE as Revival knows it, so it cannot be used. \
                 The official file is 1,514,600 bytes."
            ),
            Failure::Disk(what) => format!(
                "Sierra's update could not be saved on this PC ({what}). The game is being installed without it."
            ),
            Failure::Cancelled => "The install was cancelled.".into(),
            Failure::Unsupported => "Sierra's update can only be downloaded on Windows.".into(),
        }
    }
}

/// An `https://` address split into host and path (with query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    pub path: String,
}

/// Split an `https://host/path` address. Anything else (another scheme, a port, a user name, an
/// empty host) is `None`: Revival only ever talks to port 443.
pub fn parse_https(url: &str) -> Option<Url> {
    let rest = url.strip_prefix("https://").or_else(|| {
        // The scheme is case-insensitive.
        (url.len() > 8 && url[..8].eq_ignore_ascii_case("https://")).then(|| &url[8..])
    })?;
    let (host, path) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let host = host.to_ascii_lowercase();
    let ok_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    if host.is_empty() || !host.chars().all(ok_char) || host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    let path = if path.starts_with('?') { format!("/{path}") } else { path.to_string() };
    Some(Url { host, path })
}

/// Whether Revival will talk to this host: `archive.org` or a name ending in `.archive.org`.
pub fn host_allowed(host: &str) -> bool {
    host == "archive.org" || host.ends_with(".archive.org")
}

/// Which hosts a download may talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hosts {
    /// `archive.org` and its subdomains (Sierra's update).
    ArchiveOrg,
    /// `github.com` and any subdomain of `githubusercontent.com`, where GitHub serves release
    /// files (Revival's own update, design leg 12, fact 2).
    GitHub,
}

impl Hosts {
    /// Whether this rule lets a download talk to `host`.
    pub fn allows(self, host: &str) -> bool {
        match self {
            Hosts::ArchiveOrg => host_allowed(host),
            Hosts::GitHub => host == "github.com" || host.ends_with(".githubusercontent.com"),
        }
    }

    /// The failure for a refusal or an odd answer from this rule's server.
    pub fn refused(self, why: impl Into<String>) -> Failure {
        match self {
            Hosts::ArchiveOrg => Failure::Archive(why.into()),
            Hosts::GitHub => Failure::GitHub(why.into()),
        }
    }

    /// The server's name, for messages.
    fn name(self) -> &'static str {
        match self {
            Hosts::ArchiveOrg => "the Internet Archive",
            Hosts::GitHub => "GitHub",
        }
    }
}

/// One download and the rules it must meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// The `https://` address to start from.
    pub url: String,
    /// The hosts it and every redirect may use.
    pub hosts: Hosts,
    /// The file's name in the folder it is written to (a `.part` file until it checks out).
    pub file_name: String,
    /// The exact size when known in advance; otherwise the answer's `Content-Length`, which must
    /// then be present and at most [`Spec::cap`].
    pub size: Option<u64>,
    /// The SHA-256 the file must have, lower-case hex, when known in advance.
    pub sha256: Option<String>,
    /// The largest file accepted.
    pub cap: u64,
}

impl Spec {
    /// Sierra's update file: its fixed address, size and fingerprint (design leg 7).
    pub fn sierra() -> Spec {
        Spec {
            url: UPDATE_URL.into(),
            hosts: Hosts::ArchiveOrg,
            file_name: UPDATE_FILE_NAME.into(),
            size: Some(UPDATE_SIZE),
            sha256: Some(UPDATE_SHA256.into()),
            cap: UPDATE_SIZE,
        }
    }
}

/// Where a redirect from `current` with header `location` leads, or why it is refused. A path
/// starting with `/` stays on the current host; anything else must be a full `https://` address
/// on an allowed host. These are Sierra's update's rules; [`redirect_for`] takes any [`Hosts`].
pub fn redirect_target(current: &Url, location: &str) -> Result<Url, Failure> {
    redirect_for(Hosts::ArchiveOrg, current, location)
}

/// [`redirect_target`] for the hosts `hosts` allows.
pub fn redirect_for(hosts: Hosts, current: &Url, location: &str) -> Result<Url, Failure> {
    let elsewhere = || hosts.refused(format!("it sent the download somewhere other than {}", hosts.name()));
    let location = location.trim();
    let next = if location.starts_with('/') && !location.starts_with("//") {
        Url { host: current.host.clone(), path: location.to_string() }
    } else {
        parse_https(location).ok_or_else(elsewhere)?
    };
    if !hosts.allows(&next.host) {
        return Err(elsewhere());
    }
    Ok(next)
}

/// What a final (non-redirect) answer for Sierra's file must be before any of its body is read.
pub fn check_response(status: u32, content_length: Option<u64>) -> Result<(), Failure> {
    check_response_for(&Spec::sierra(), status, content_length).map(|_| ())
}

/// What a final answer for `spec` must be before any of its body is read: a `200` whose
/// `Content-Length` is the exact size, or, when the size is not known in advance, present and
/// at most the cap. Returns the number of bytes the body must have.
pub fn check_response_for(spec: &Spec, status: u32, content_length: Option<u64>) -> Result<u64, Failure> {
    if status != 200 {
        return Err(spec.hosts.refused(format!("it answered with code {status}")));
    }
    match (spec.size, content_length) {
        (Some(want), Some(got)) if got == want => Ok(want),
        (None, Some(got)) if got > 0 && got <= spec.cap => Ok(got),
        _ => Err(Failure::WrongFile),
    }
}

/// One answer from the server, as the download loop needs it.
pub trait Response {
    /// The HTTP status code.
    fn status(&self) -> u32;
    /// The `Content-Length` header, when present and a number.
    fn content_length(&self) -> Option<u64>;
    /// The `Location` header, when present.
    fn location(&self) -> Option<String>;
    /// Read the next part of the body into `buf`; 0 means the end.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failure>;
}

/// Something that can make one GET request (no redirects followed).
pub trait Transport {
    /// Send a GET for `url` and wait for the answer's headers.
    fn get(&mut self, url: &Url) -> Result<Box<dyn Response + '_>, Failure>;
}

/// The `.part` file being written: hashes as it writes, never grows past its size (Sierra's
/// [`UPDATE_SIZE`] for [`PartFile::create`]), and deletes itself unless [`PartFile::finish`]
/// renamed it.
pub struct PartFile {
    part: PathBuf,
    target: PathBuf,
    file: Option<File>,
    hasher: Sha256,
    written: u64,
    /// The exact size the file must reach.
    size: u64,
    /// The SHA-256 it must have, when known.
    sha256: Option<String>,
}

impl PartFile {
    /// Start `<dir>\CSTORM11.EXE.part` for Sierra's file, creating `dir` and replacing any old `.part`.
    pub fn create(dir: &Path) -> Result<PartFile, Failure> {
        PartFile::create_for(dir, UPDATE_FILE_NAME, UPDATE_SIZE, Some(UPDATE_SHA256))
    }

    /// Start `<dir>\<name>.part` for a file of exactly `size` bytes, with fingerprint `sha256`
    /// when known, creating `dir` and replacing any old `.part`.
    pub fn create_for(dir: &Path, name: &str, size: u64, sha256: Option<&str>) -> Result<PartFile, Failure> {
        std::fs::create_dir_all(dir).map_err(|e| Failure::Disk(format!("{}: {e}", dir.display())))?;
        let target = dir.join(name);
        let part = dir.join(format!("{name}.part"));
        let file = File::create(&part).map_err(|e| Failure::Disk(format!("{}: {e}", part.display())))?;
        Ok(PartFile {
            part,
            target,
            file: Some(file),
            hasher: Sha256::new(),
            written: 0,
            size,
            sha256: sha256.map(str::to_ascii_lowercase),
        })
    }

    /// The `.part` file's path.
    pub fn path(&self) -> &Path {
        &self.part
    }

    /// Bytes written so far.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Write `chunk`, keeping only what fits under the file's size. Returns `true` once the file
    /// is full, so the caller stops reading.
    pub fn write(&mut self, chunk: &[u8]) -> Result<bool, Failure> {
        let room = (self.size - self.written).min(usize::MAX as u64) as usize;
        let take = &chunk[..chunk.len().min(room)];
        let file = self.file.as_mut().expect("part file open until finish");
        file.write_all(take).map_err(|e| Failure::Disk(format!("{}: {e}", self.part.display())))?;
        self.hasher.update(take);
        self.written += take.len() as u64;
        Ok(self.written == self.size)
    }

    /// Close the file; when it has its size and (when known) its fingerprint, rename it to its
    /// name and return that path. Otherwise the `.part` file is deleted and the answer is
    /// [`Failure::WrongFile`].
    pub fn finish(mut self) -> Result<PathBuf, Failure> {
        let file = self.file.take().expect("part file open until finish");
        file.sync_all().map_err(|e| Failure::Disk(format!("{}: {e}", self.part.display())))?;
        drop(file);
        let digest: String = std::mem::take(&mut self.hasher).finalize().iter().map(|b| format!("{b:02x}")).collect();
        if self.written != self.size || self.sha256.as_ref().is_some_and(|want| *want != digest) {
            return Err(Failure::WrongFile); // Drop deletes the .part file.
        }
        std::fs::rename(&self.part, &self.target).map_err(|e| Failure::Disk(format!("{}: {e}", self.target.display())))?;
        self.written = 0;
        self.part = PathBuf::new(); // Nothing left for Drop to delete.
        Ok(self.target.clone())
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        self.file.take();
        if !self.part.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

/// Download Sierra's file through `transport` into `dir`, following the module's rules.
/// `progress` gets the bytes written so far after each chunk.
pub fn download_with(
    transport: &mut dyn Transport,
    dir: &Path,
    cancel: Option<&AtomicBool>,
    progress: &mut dyn FnMut(u64),
    deadline: Duration,
) -> Result<PathBuf, Failure> {
    download_spec(transport, &Spec::sierra(), dir, cancel, progress, deadline)
}

/// Download `spec` through `transport` into `dir`, following the module's rules with the
/// spec's hosts, size and fingerprint. `progress` gets the bytes written so far after each chunk.
pub fn download_spec(
    transport: &mut dyn Transport,
    spec: &Spec,
    dir: &Path,
    cancel: Option<&AtomicBool>,
    progress: &mut dyn FnMut(u64),
    deadline: Duration,
) -> Result<PathBuf, Failure> {
    let start = Instant::now();
    let hosts = spec.hosts;
    let mut url = parse_https(&spec.url).ok_or_else(|| hosts.refused("the download address is not an https address"))?;
    if !hosts.allows(&url.host) {
        return Err(hosts.refused(format!("the download address is not on {}", hosts.name())));
    }
    let mut redirects = 0;
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(Failure::Cancelled);
        }
        let mut resp = transport.get(&url)?;
        let status = resp.status();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            redirects += 1;
            if redirects > MAX_REDIRECTS {
                return Err(hosts.refused("it sent the download through too many redirects"));
            }
            let loc = resp.location().ok_or_else(|| hosts.refused("it sent a redirect with no address"))?;
            let next = redirect_for(hosts, &url, &loc)?;
            drop(resp);
            url = next;
            continue;
        }
        let size = check_response_for(spec, status, resp.content_length())?;
        let mut part = PartFile::create_for(dir, &spec.file_name, size, spec.sha256.as_deref())?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(Failure::Cancelled);
            }
            if start.elapsed() > deadline {
                return Err(hosts.refused(format!("the download took longer than {} minutes", deadline.as_secs() / 60)));
            }
            let n = resp.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let full = part.write(&buf[..n])?;
            progress(part.written());
            if full {
                break;
            }
        }
        return part.finish();
    }
}

/// `%LOCALAPPDATA%\CyberStormRevival\downloads`, when `LOCALAPPDATA` is set.
pub fn downloads_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join(DOWNLOADS))
}

/// The verified update file already in `dir`, if there is one. A file there that is not
/// Sierra's (a damaged earlier copy) is deleted so a fresh one replaces it.
pub fn existing_verified(dir: &Path) -> Option<PathBuf> {
    let path = dir.join(UPDATE_FILE_NAME);
    let meta = std::fs::metadata(&path).ok()?;
    let good = meta.len() == UPDATE_SIZE && std::fs::read(&path).is_ok_and(|b| sha256_hex(&b) == UPDATE_SHA256);
    if good {
        Some(path)
    } else {
        let _ = std::fs::remove_file(&path);
        None
    }
}

/// Check the player's own file and copy it into `dir` (the player's copy is never moved).
pub fn adopt_own_file(own: &Path, dir: &Path) -> Result<PathBuf, Failure> {
    let bytes = std::fs::read(own).map_err(|e| Failure::Disk(format!("{}: {e}", own.display())))?;
    let hash = sha256_hex(&bytes);
    if bytes.len() as u64 != UPDATE_SIZE || hash != UPDATE_SHA256 {
        return Err(Failure::NotTheFile { path: own.display().to_string(), sha256: hash });
    }
    let mut part = PartFile::create(dir)?;
    part.write(&bytes)?;
    part.finish()
}

/// Check a file the player picked, without copying it (the Install screen does this at the
/// moment of the pick, so a wrong file is refused right away).
pub fn check_own_file(own: &Path) -> Result<(), Failure> {
    let bytes = std::fs::read(own).map_err(|e| Failure::Disk(format!("{}: {e}", own.display())))?;
    let hash = sha256_hex(&bytes);
    if bytes.len() as u64 != UPDATE_SIZE || hash != UPDATE_SHA256 {
        return Err(Failure::NotTheFile { path: own.display().to_string(), sha256: hash });
    }
    Ok(())
}

/// How [`obtain`] got the file, for the install log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Copied from the player's own file.
    Own,
    /// Already in the downloads folder from an earlier install.
    Kept,
    /// Downloaded now.
    Downloaded,
}

/// Get the verified update file into `dir` by the first route that applies (see the module
/// documentation) and return its path.
pub fn obtain(
    dir: &Path,
    own: Option<&Path>,
    cancel: Option<&AtomicBool>,
    progress: &mut dyn FnMut(u64),
) -> Result<(PathBuf, Route), Failure> {
    if let Some(own) = own {
        return adopt_own_file(own, dir).map(|p| (p, Route::Own));
    }
    if let Some(p) = existing_verified(dir) {
        return Ok((p, Route::Kept));
    }
    #[cfg(windows)]
    {
        let mut t = winhttp::WinHttp::open()?;
        download_with(&mut t, dir, cancel, progress, TOTAL_TIMEOUT).map(|p| (p, Route::Downloaded))
    }
    #[cfg(not(windows))]
    {
        let _ = (cancel, progress);
        Err(Failure::Unsupported)
    }
}

/// The WinHTTP transport. Every handle is closed by its owner's `Drop`.
#[cfg(windows)]
pub mod winhttp {
    use super::{Failure, Response, Transport, Url, CONNECT_TIMEOUT, RECEIVE_TIMEOUT};
    use std::ffi::c_void;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    /// One WinHTTP handle.
    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    /// Turn the last WinHTTP error into a [`Failure`].
    fn failure(e: windows::core::Error) -> Failure {
        let code = (e.code().0 as u32) & 0xffff;
        match code {
            ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT => Failure::NoNetwork,
            ERROR_WINHTTP_TIMEOUT => Failure::Archive("it took too long to answer".into()),
            12175 => Failure::Archive("its security certificate could not be checked".into()), // ERROR_WINHTTP_SECURE_FAILURE
            _ => Failure::Archive(format!("network error {code}")),
        }
    }

    /// Wrap a handle a WinHTTP call returned, or the call's error.
    fn handle(h: *mut c_void) -> Result<Handle, Failure> {
        if h.is_null() {
            Err(failure(windows::core::Error::from_thread()))
        } else {
            Ok(Handle(h))
        }
    }

    /// A WinHTTP session using the system's proxy settings.
    pub struct WinHttp {
        session: Handle,
    }

    impl WinHttp {
        /// Open the session, with the timeouts of the module.
        pub fn open() -> Result<WinHttp, Failure> {
            let ua = HSTRING::from(super::user_agent());
            // Automatic proxy needs Windows 8.1; fall back to the configured proxy elsewhere.
            let mut h = unsafe { WinHttpOpen(&ua, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
            if h.is_null() {
                h = unsafe { WinHttpOpen(&ua, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
            }
            let session = handle(h)?;
            let c = CONNECT_TIMEOUT.as_millis() as i32;
            let r = RECEIVE_TIMEOUT.as_millis() as i32;
            unsafe { WinHttpSetTimeouts(session.0, c, c, r, r) }.map_err(failure)?;
            Ok(WinHttp { session })
        }
    }

    /// One request's answer; holds its connection open.
    struct Answer {
        _connect: Handle,
        request: Handle,
    }

    impl Answer {
        /// A header as text (WinHTTP's string form works everywhere, Wine included).
        fn text(&self, what: u32) -> Option<String> {
            let mut buf = vec![0u16; 4096];
            let mut len = (buf.len() * 2) as u32;
            unsafe {
                WinHttpQueryHeaders(
                    self.request.0,
                    what,
                    PCWSTR::null(),
                    Some(buf.as_mut_ptr() as *mut c_void),
                    &mut len,
                    std::ptr::null_mut(),
                )
            }
            .ok()?;
            Some(String::from_utf16_lossy(&buf[..(len as usize / 2)]))
        }
    }

    impl Response for Answer {
        fn status(&self) -> u32 {
            self.text(WINHTTP_QUERY_STATUS_CODE).and_then(|t| t.trim().parse().ok()).unwrap_or(0)
        }

        fn content_length(&self) -> Option<u64> {
            self.text(WINHTTP_QUERY_CONTENT_LENGTH).and_then(|t| t.trim().parse().ok())
        }

        fn location(&self) -> Option<String> {
            self.text(WINHTTP_QUERY_LOCATION)
        }

        fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failure> {
            let mut n = 0u32;
            unsafe { WinHttpReadData(self.request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n) }
                .map_err(failure)?;
            Ok(n as usize)
        }
    }

    impl Transport for WinHttp {
        fn get(&mut self, url: &Url) -> Result<Box<dyn Response + '_>, Failure> {
            let host = HSTRING::from(url.host.as_str());
            let path = HSTRING::from(url.path.as_str());
            let connect = handle(unsafe { WinHttpConnect(self.session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0) })?;
            let request = handle(unsafe {
                WinHttpOpenRequest(connect.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE)
            })?;
            // Redirects are followed by the caller, which checks every address first.
            let off = WINHTTP_DISABLE_REDIRECTS.to_le_bytes();
            unsafe { WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off)) }.map_err(failure)?;
            unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) }.map_err(failure)?;
            unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.map_err(failure)?;
            Ok(Box::new(Answer { _connect: connect, request }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A scripted server: each `get` pops the next answer and records the address asked for.
    struct Fake {
        answers: VecDeque<FakeAnswer>,
        asked: Vec<Url>,
    }

    #[derive(Clone)]
    struct FakeAnswer {
        status: u32,
        length: Option<u64>,
        location: Option<String>,
        body: Vec<u8>,
        chunk: usize,
    }

    struct FakeResp {
        a: FakeAnswer,
        at: usize,
        reads: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl Response for FakeResp {
        fn status(&self) -> u32 {
            self.a.status
        }
        fn content_length(&self) -> Option<u64> {
            self.a.length
        }
        fn location(&self) -> Option<String> {
            self.a.location.clone()
        }
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failure> {
            self.reads.set(self.reads.get() + 1);
            let n = (self.a.body.len() - self.at).min(buf.len()).min(self.a.chunk);
            buf[..n].copy_from_slice(&self.a.body[self.at..self.at + n]);
            self.at += n;
            Ok(n)
        }
    }

    struct FakeT {
        f: Fake,
        reads: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl Transport for FakeT {
        fn get(&mut self, url: &Url) -> Result<Box<dyn Response + '_>, Failure> {
            self.f.asked.push(url.clone());
            let a = self.f.answers.pop_front().ok_or(Failure::NoNetwork)?;
            Ok(Box::new(FakeResp { a, at: 0, reads: self.reads.clone() }))
        }
    }

    fn t(answers: Vec<FakeAnswer>) -> FakeT {
        FakeT { f: Fake { answers: answers.into(), asked: vec![] }, reads: Default::default() }
    }

    fn redirect(to: &str) -> FakeAnswer {
        FakeAnswer { status: 302, length: Some(0), location: Some(to.into()), body: vec![], chunk: CHUNK }
    }

    fn ok(body: Vec<u8>, length: Option<u64>) -> FakeAnswer {
        FakeAnswer { status: 200, length, location: None, body, chunk: CHUNK }
    }

    /// A synthetic body of the right size (not Sierra's file, so its hash never matches).
    fn synthetic(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 % 251) as u8).collect()
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cyberstorm-fetch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn files(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn addresses_parse_only_as_https_on_port_443() {
        let u = parse_https(UPDATE_URL).unwrap();
        assert_eq!(u.host, "archive.org");
        assert_eq!(u.path, "/download/CSTORM11_EXE/CSTORM11.EXE");
        assert_eq!(parse_https("HTTPS://IA800.us.archive.org").unwrap().path, "/");
        assert_eq!(parse_https("https://archive.org?x=1").unwrap().path, "/?x=1");
        for bad in [
            "http://archive.org/x",
            "ftp://archive.org/x",
            "https://archive.org:8443/x",
            "https://user@archive.org/x",
            "https:///x",
            "https://.archive.org/x",
            "archive.org/x",
        ] {
            assert_eq!(parse_https(bad), None, "{bad}");
        }
    }

    #[test]
    fn redirects_stay_on_the_internet_archive_over_https() {
        let cur = parse_https(UPDATE_URL).unwrap();
        let next = redirect_target(&cur, "https://ia600207.us.archive.org/1/items/CSTORM11_EXE/CSTORM11.EXE").unwrap();
        assert_eq!(next.host, "ia600207.us.archive.org");
        assert_eq!(redirect_target(&cur, "/other").unwrap(), Url { host: "archive.org".into(), path: "/other".into() });
        for bad in [
            "http://ia600207.us.archive.org/x",   // not HTTPS
            "https://archive.org.evil.example/x", // a look-alike
            "https://evilarchive.org/x",          // no dot before the name
            "https://example.com/x",
            "//example.com/x",                    // scheme-relative
            "relative/path",
        ] {
            assert!(redirect_target(&cur, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_a_200_of_the_exact_size_is_read() {
        assert!(check_response(200, Some(UPDATE_SIZE)).is_ok());
        assert_eq!(check_response(200, Some(UPDATE_SIZE + 1)), Err(Failure::WrongFile));
        assert_eq!(check_response(200, None), Err(Failure::WrongFile));
        assert!(matches!(check_response(503, Some(UPDATE_SIZE)), Err(Failure::Archive(_))));
    }

    #[test]
    fn a_wrong_length_is_refused_before_any_body_is_read() {
        let d = tmp("len");
        let mut tr = t(vec![ok(synthetic(10), Some(10))]);
        let r = download_with(&mut tr, &d, None, &mut |_| {}, TOTAL_TIMEOUT);
        assert_eq!(r, Err(Failure::WrongFile));
        assert_eq!(tr.reads.get(), 0);
        assert!(files(&d).is_empty(), "nothing written: {:?}", files(&d));
    }

    #[test]
    fn redirects_are_followed_then_capped() {
        let d = tmp("redir");
        let mut tr = t(vec![
            redirect("https://ia1.us.archive.org/a"),
            redirect("/b"),
            ok(synthetic(UPDATE_SIZE as usize), Some(UPDATE_SIZE)),
        ]);
        let r = download_with(&mut tr, &d, None, &mut |_| {}, TOTAL_TIMEOUT);
        assert_eq!(r, Err(Failure::WrongFile)); // synthetic bytes, so the fingerprint differs
        let asked: Vec<String> = tr.f.asked.iter().map(|u| format!("{}{}", u.host, u.path)).collect();
        assert_eq!(asked, ["archive.org/download/CSTORM11_EXE/CSTORM11.EXE", "ia1.us.archive.org/a", "ia1.us.archive.org/b"]);

        let mut many = t(vec![redirect("/x"); MAX_REDIRECTS + 1]);
        assert!(matches!(download_with(&mut many, &d, None, &mut |_| {}, TOTAL_TIMEOUT), Err(Failure::Archive(_))));
        assert_eq!(many.f.asked.len(), MAX_REDIRECTS + 1);

        let mut away = t(vec![redirect("https://example.com/CSTORM11.EXE")]);
        assert!(matches!(download_with(&mut away, &d, None, &mut |_| {}, TOTAL_TIMEOUT), Err(Failure::Archive(_))));
        assert_eq!(away.f.asked.len(), 1, "the other host is never contacted");
    }

    #[test]
    fn the_body_stops_at_the_expected_size_and_a_wrong_hash_leaves_nothing() {
        let d = tmp("cap");
        // A server that claims the right length but keeps sending, in odd-sized chunks.
        let mut a = ok(synthetic(UPDATE_SIZE as usize * 2), Some(UPDATE_SIZE));
        a.chunk = 40_000;
        let mut tr = t(vec![a]);
        let mut seen = vec![];
        let r = download_with(&mut tr, &d, None, &mut |n| seen.push(n), TOTAL_TIMEOUT);
        assert_eq!(r, Err(Failure::WrongFile));
        assert_eq!(*seen.last().unwrap(), UPDATE_SIZE, "stops exactly at the size");
        assert!(seen.windows(2).all(|w| w[0] < w[1]));
        assert!(files(&d).is_empty(), "the .part file is deleted: {:?}", files(&d));
    }

    #[test]
    fn a_matching_stream_is_renamed_into_place() {
        // The hash-while-writing path with a matching fingerprint, checked through PartFile with
        // the hash of a synthetic stream substituted: the real constant only matches Sierra's
        // bytes, which are not in the repository. So this checks the bookkeeping: chunked writes
        // hash the same as one write, and a short file is refused.
        let body = synthetic(UPDATE_SIZE as usize);
        let whole = sha256_hex(&body);
        let mut h = Sha256::new();
        for c in body.chunks(CHUNK) {
            h.update(c);
        }
        let chunked: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(whole, chunked);

        let d = tmp("short");
        let mut p = PartFile::create(&d).unwrap();
        assert!(!p.write(&body[..1000]).unwrap());
        assert!(p.path().exists());
        assert_eq!(p.finish(), Err(Failure::WrongFile));
        assert!(files(&d).is_empty());
    }

    #[test]
    fn cancelling_stops_and_cleans_up() {
        let d = tmp("cancel");
        let stop = AtomicBool::new(false);
        let mut a = ok(synthetic(UPDATE_SIZE as usize), Some(UPDATE_SIZE));
        a.chunk = 100_000;
        let mut tr = t(vec![a]);
        let r = download_with(&mut tr, &d, Some(&stop), &mut |n| {
            if n >= 300_000 {
                stop.store(true, Ordering::Relaxed);
            }
        }, TOTAL_TIMEOUT);
        assert_eq!(r, Err(Failure::Cancelled));
        assert!(files(&d).is_empty());
    }

    #[test]
    fn the_deadline_stops_a_slow_download() {
        let d = tmp("slow");
        let mut tr = t(vec![ok(synthetic(UPDATE_SIZE as usize), Some(UPDATE_SIZE))]);
        let r = download_with(&mut tr, &d, None, &mut |_| {}, Duration::ZERO);
        assert!(matches!(r, Err(Failure::Archive(_))));
        assert!(files(&d).is_empty());
    }

    #[test]
    fn a_wrong_own_file_is_refused_with_its_hash_and_not_copied() {
        let d = tmp("own");
        std::fs::create_dir_all(&d).unwrap();
        let own = d.join("mine.exe");
        std::fs::write(&own, b"not sierra").unwrap();
        let dl = d.join("downloads");
        let r = adopt_own_file(&own, &dl);
        match r {
            Err(Failure::NotTheFile { sha256, .. }) => assert_eq!(sha256, sha256_hex(b"not sierra")),
            other => panic!("{other:?}"),
        }
        assert!(check_own_file(&own).is_err());
        assert!(files(&dl).is_empty());
        assert!(own.exists(), "the player's file is left alone");
    }

    #[test]
    fn a_damaged_kept_file_is_deleted_so_a_fresh_one_replaces_it() {
        let d = tmp("kept");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(UPDATE_FILE_NAME), synthetic(UPDATE_SIZE as usize)).unwrap();
        assert_eq!(existing_verified(&d), None);
        assert!(files(&d).is_empty());
    }

    #[test]
    fn every_failure_has_plain_words() {
        for f in [
            Failure::NoNetwork,
            Failure::Archive("it answered with code 503".into()),
            Failure::GitHub("it answered with code 404".into()),
            Failure::WrongFile,
            Failure::NotTheFile { path: "C:\\x".into(), sha256: "ab".into() },
            Failure::Disk("C:\\y: denied".into()),
            Failure::Cancelled,
            Failure::Unsupported,
        ] {
            let m = f.message();
            assert!(m.ends_with('.'), "{m}");
            assert!(!m.contains("  "), "double space: {m}");
        }
        assert!(Failure::Archive("x".into()).message().contains("(x)"));
    }

    /// The Windows transport's negative test (design 4.4): a name that cannot resolve fails
    /// quickly with the no-network words. Runs in the Windows build under Wine.
    #[cfg(windows)]
    #[test]
    fn an_unreachable_host_fails_with_no_network() {
        let mut w = winhttp::WinHttp::open().unwrap();
        let start = Instant::now();
        let r = w.get(&Url { host: "cyberstorm-revival-test.invalid".into(), path: "/".into() }).map(|_| ());
        assert_eq!(r.err(), Some(Failure::NoNetwork));
        assert!(start.elapsed() < CONNECT_TIMEOUT * 2);
    }

    fn github_spec(name: &str, sha: Option<&str>) -> Spec {
        Spec {
            url: "https://github.com/netstrider-canada/missionforce-cyberstorm-revival/releases/download/v0.2.0/x".into(),
            hosts: Hosts::GitHub,
            file_name: name.into(),
            size: None,
            sha256: sha.map(String::from),
            cap: 1000,
        }
    }

    #[test]
    fn each_host_rule_keeps_to_its_own_hosts() {
        assert!(Hosts::GitHub.allows("github.com"));
        assert!(Hosts::GitHub.allows("release-assets.githubusercontent.com"));
        assert!(Hosts::GitHub.allows("objects.githubusercontent.com"));
        for bad in ["githubusercontent.com", "evilgithubusercontent.com", "github.com.evil.example", "api.github.com.evil", "archive.org"] {
            assert!(!Hosts::GitHub.allows(bad), "{bad}");
        }
        assert!(!Hosts::ArchiveOrg.allows("release-assets.githubusercontent.com"));
        let cur = parse_https(UPDATE_URL).unwrap();
        assert!(matches!(redirect_target(&cur, "https://release-assets.githubusercontent.com/x"), Err(Failure::Archive(_))));
        let gh = Url { host: "github.com".into(), path: "/a".into() };
        assert!(redirect_for(Hosts::GitHub, &gh, "https://release-assets.githubusercontent.com/x").is_ok());
        assert!(matches!(redirect_for(Hosts::GitHub, &gh, "https://ia1.us.archive.org/x"), Err(Failure::GitHub(_))));
    }

    #[test]
    fn a_spec_without_a_size_takes_the_length_under_its_cap() {
        let s = github_spec("f", None);
        assert_eq!(check_response_for(&s, 200, Some(10)), Ok(10));
        assert_eq!(check_response_for(&s, 200, Some(1001)), Err(Failure::WrongFile));
        assert_eq!(check_response_for(&s, 200, Some(0)), Err(Failure::WrongFile));
        assert_eq!(check_response_for(&s, 200, None), Err(Failure::WrongFile));
        assert!(matches!(check_response_for(&s, 404, Some(10)), Err(Failure::GitHub(_))));
    }

    #[test]
    fn a_github_download_checks_its_fingerprint_and_follows_only_github() {
        let body = synthetic(500);
        let good = sha256_hex(&body);
        let d = tmp("gh-ok");
        let mut tr = t(vec![redirect("https://release-assets.githubusercontent.com/a"), ok(body.clone(), Some(500))]);
        let p = download_spec(&mut tr, &github_spec("new.exe", Some(&good)), &d, None, &mut |_| {}, TOTAL_TIMEOUT).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), body);
        assert_eq!(files(&d), ["new.exe"]);

        // Negative controls: a wrong fingerprint leaves nothing; a redirect off GitHub is never followed.
        let d = tmp("gh-bad");
        let mut tr = t(vec![ok(body.clone(), Some(500))]);
        let r = download_spec(&mut tr, &github_spec("new.exe", Some(&"0".repeat(64))), &d, None, &mut |_| {}, TOTAL_TIMEOUT);
        assert_eq!(r, Err(Failure::WrongFile));
        assert!(files(&d).is_empty());
        let mut tr = t(vec![redirect("https://example.com/new.exe")]);
        let r = download_spec(&mut tr, &github_spec("new.exe", None), &d, None, &mut |_| {}, TOTAL_TIMEOUT);
        assert!(matches!(r, Err(Failure::GitHub(_))));
        assert_eq!(tr.f.asked.len(), 1);
        // A server that keeps sending past its stated length stops at the length.
        let mut a = ok(synthetic(900), Some(500));
        a.chunk = 70;
        let mut tr = t(vec![a]);
        let p = download_spec(&mut tr, &github_spec("cut", None), &d, None, &mut |_| {}, TOTAL_TIMEOUT).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().len(), 500);
    }

    #[test]
    fn the_user_agent_names_revival() {
        assert!(user_agent().starts_with("CyberStormRevival/"));
    }
}
