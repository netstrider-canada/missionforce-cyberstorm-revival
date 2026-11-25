//! The music thread (design leg 9, section 5): libxmp-lite renders the built-in module into
//! three 100 ms buffers that waveOut plays, refilled as each comes back, every 25 ms. The rest of
//! the launcher talks to it only through [`Player`]'s commands, each answered within 2 s.
//!
//! Stopping (muting, or Play starting the game) closes the sound device but keeps the module's
//! place, so playing again carries on from there and the game never meets an open device.

use super::xmp::*;
use super::{RATE, VOLUME, track_bytes};
use std::cell::Cell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose,
    waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows::Win32::Media::MMSYSERR_NOERROR;
use windows::core::PSTR;

/// How long `play` and `stop` wait for the thread's answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// How often the playing thread looks for a finished buffer and a command.
const POLL: Duration = Duration::from_millis(25);
/// Buffers queued at once (300 ms of sound).
const BUFFERS: usize = 3;

/// What the launcher asks of the thread.
enum Cmd {
    /// Open the device and play; answered with the reason when it cannot.
    Play(Sender<Result<(), String>>),
    /// Close the device, keeping the place in the tune; answered when done.
    Stop(Sender<()>),
    /// End the thread.
    Quit,
}

/// The launcher's handle on the music thread. Its methods take `&self`, so the screens can
/// share it through `&App`.
pub struct Player {
    tx: Sender<Cmd>,
    playing: Cell<bool>,
}

impl Player {
    /// Start the thread and load the built-in module. Errors, in plain words, when the thread
    /// could not start or the module did not load (the caller logs it).
    pub fn start() -> Result<Player, String> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("music".into())
            .spawn(move || run(rx, ready_tx))
            .map_err(|_| "the music thread could not be started".to_string())?;
        match ready_rx.recv_timeout(ANSWER_WITHIN) {
            Ok(Ok(())) => Ok(Player { tx, playing: Cell::new(false) }),
            Ok(Err(why)) => Err(why),
            Err(_) => Err("the music thread did not answer in 2 s".into()),
        }
    }

    /// Open the sound device and play (or carry on). Errors with the reason, e.g. no device.
    pub fn play(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.tx.send(Cmd::Play(tx)).map_err(|_| "the music thread has ended".to_string())?;
        let r = rx.recv_timeout(ANSWER_WITHIN).unwrap_or_else(|_| Err("the music thread did not answer in 2 s".into()));
        self.playing.set(r.is_ok());
        r
    }

    /// Stop and close the sound device; never fails (a thread that does not answer is left to end
    /// with the process).
    pub fn stop(&self) {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(Cmd::Stop(tx)).is_ok() {
            let _ = rx.recv_timeout(ANSWER_WITHIN);
        }
        self.playing.set(false);
    }

    /// Whether the music is playing now.
    pub fn playing(&self) -> bool {
        self.playing.get()
    }
}

impl Drop for Player {
    /// Ask the thread to end, without waiting: a stuck sound driver must never hold the process
    /// open, and Windows ends the thread with the process anyway.
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
    }
}

/// The open device and its three buffers. The headers and buffers are boxed so their addresses
/// stay put while Windows holds them.
struct Device {
    handle: HWAVEOUT,
    headers: Vec<Box<WAVEHDR>>,
    buffers: Vec<Vec<i16>>,
}

/// The thread: load, answer `ready`, then serve commands until `Quit` or the launcher is gone.
fn run(rx: Receiver<Cmd>, ready: Sender<Result<(), String>>) {
    let track = track_bytes();
    // SAFETY: the context is created, used and freed on this thread only; `track` is 'static.
    let ctx = unsafe { xmp_create_context() };
    if ctx.is_null() {
        let _ = ready.send(Err("the built-in track could not be loaded (no memory for the player)".into()));
        return;
    }
    let loaded = unsafe { xmp_load_module_from_memory(ctx, track.as_ptr().cast(), track.len() as std::ffi::c_long) };
    if loaded != 0 {
        unsafe { xmp_free_context(ctx) };
        let _ = ready.send(Err(format!("the built-in track could not be loaded (libxmp error {loaded})")));
        return;
    }
    unsafe {
        xmp_start_player(ctx, RATE as i32, 0);
        xmp_set_player(ctx, XMP_PLAYER_VOLUME, VOLUME);
        xmp_set_player(ctx, XMP_PLAYER_INTERP, XMP_INTERP_SPLINE);
    }
    let _ = ready.send(Ok(()));

    let mut device: Option<Device> = None;
    loop {
        let cmd = if device.is_some() {
            match rx.try_recv() {
                Ok(c) => Some(c),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Cmd::Quit),
            }
        } else {
            Some(rx.recv().unwrap_or(Cmd::Quit))
        };
        match cmd {
            Some(Cmd::Play(answer)) => {
                if device.is_none() {
                    match open(ctx) {
                        Ok(d) => device = Some(d),
                        Err(why) => {
                            let _ = answer.send(Err(why));
                            continue;
                        }
                    }
                }
                let _ = answer.send(Ok(()));
            }
            Some(Cmd::Stop(answer)) => {
                if let Some(d) = device.take() {
                    close(d);
                }
                let _ = answer.send(());
            }
            Some(Cmd::Quit) => break,
            None => {}
        }
        if let Some(d) = device.as_mut() {
            if !refill(ctx, d) {
                // The player refused to render (an invalid state): stop rather than loop on it.
                if let Some(d) = device.take() {
                    close(d);
                }
            }
            std::thread::sleep(POLL);
        }
    }
    if let Some(d) = device.take() {
        close(d);
    }
    unsafe {
        xmp_end_player(ctx);
        xmp_release_module(ctx);
        xmp_free_context(ctx);
    }
}

/// Open the default device for 44,100 Hz 16-bit stereo and queue three freshly rendered buffers.
fn open(ctx: xmp_context) -> Result<Device, String> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut handle = HWAVEOUT::default();
    // SAFETY: `format` and `handle` outlive the call; CALLBACK_NULL means no callback.
    let r = unsafe { waveOutOpen(Some(&mut handle), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) };
    if r != MMSYSERR_NOERROR {
        return Err(format!("no sound device (waveOutOpen returned {r})"));
    }
    let mut d = Device { handle, headers: Vec::new(), buffers: Vec::new() };
    for _ in 0..BUFFERS {
        let mut buf = vec![0i16; BUFFER_FRAMES * 2];
        let mut hdr = Box::new(WAVEHDR {
            lpData: PSTR(buf.as_mut_ptr().cast()),
            dwBufferLength: BUFFER_BYTES as u32,
            ..Default::default()
        });
        // SAFETY: the header and buffer are boxed / heap-allocated and kept in `d` until close.
        unsafe { waveOutPrepareHeader(handle, &mut *hdr, size_of::<WAVEHDR>() as u32) };
        d.buffers.push(buf);
        d.headers.push(hdr);
    }
    for i in 0..BUFFERS {
        render(ctx, &mut d.buffers[i]);
        unsafe { waveOutWrite(handle, &mut *d.headers[i], size_of::<WAVEHDR>() as u32) };
    }
    Ok(d)
}

/// Render the next 100 ms into `buf`; false when libxmp refuses (an invalid player state).
fn render(ctx: xmp_context, buf: &mut [i16]) -> bool {
    // SAFETY: `buf` holds BUFFER_BYTES bytes; loop 0 never ends the tune.
    unsafe { xmp_play_buffer(ctx, buf.as_mut_ptr().cast(), BUFFER_BYTES as i32, 0) == 0 }
}

/// Refill and requeue every buffer Windows has finished with. False when rendering failed.
fn refill(ctx: xmp_context, d: &mut Device) -> bool {
    for i in 0..BUFFERS {
        let hdr: *mut WAVEHDR = &mut *d.headers[i];
        // SAFETY: the header is packed and written by the driver; read its flags unaligned.
        let flags = unsafe { std::ptr::addr_of!((*hdr).dwFlags).read_unaligned() };
        if flags & WHDR_DONE != 0 {
            if !render(ctx, &mut d.buffers[i]) {
                return false;
            }
            unsafe { waveOutWrite(d.handle, hdr, size_of::<WAVEHDR>() as u32) };
        }
    }
    true
}

/// Stop the sound at once, hand the buffers back and close the device.
fn close(mut d: Device) {
    // SAFETY: reset returns every queued buffer before the headers are unprepared and freed.
    unsafe {
        waveOutReset(d.handle);
        for h in d.headers.iter_mut() {
            waveOutUnprepareHeader(d.handle, &mut **h, size_of::<WAVEHDR>() as u32);
        }
        waveOutClose(d.handle);
    }
}
