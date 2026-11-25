//! Hand-written bindings for the ten libxmp-lite 4.7.4 calls the launcher music uses (design
//! leg 9, section 4), mirroring `vendor/libxmp-lite/include/libxmp-lite/xmp.h`. The context is
//! created, used and freed on one thread only.
#![allow(non_camel_case_types)]

use std::ffi::{c_int, c_long, c_void};

/// `typedef char *xmp_context;`
pub type xmp_context = *mut c_void;

/// `#define XMP_PLAYER_INTERP 2`: the interpolation type.
pub const XMP_PLAYER_INTERP: c_int = 2;
/// `#define XMP_INTERP_SPLINE 2`: cubic spline interpolation.
pub const XMP_INTERP_SPLINE: c_int = 2;
/// `#define XMP_PLAYER_VOLUME 7`: the master volume, 0..100.
pub const XMP_PLAYER_VOLUME: c_int = 7;
/// `#define XMP_END 1`: `xmp_play_buffer` returns `-XMP_END` at the end of a non-looping module.
pub const XMP_END: c_int = 1;

/// Frames in one 100 ms buffer at 44,100 Hz.
pub const BUFFER_FRAMES: usize = 4_410;
/// Bytes in one buffer: frames x 2 channels x 2 bytes.
pub const BUFFER_BYTES: usize = BUFFER_FRAMES * 4;

unsafe extern "C" {
    /// `xmp_context xmp_create_context(void);`
    pub fn xmp_create_context() -> xmp_context;
    /// `void xmp_free_context(xmp_context);`
    pub fn xmp_free_context(c: xmp_context);
    /// `int xmp_load_module_from_memory(xmp_context, const void *, long);` 0 on success.
    pub fn xmp_load_module_from_memory(c: xmp_context, mem: *const c_void, size: c_long) -> c_int;
    /// `void xmp_release_module(xmp_context);`
    pub fn xmp_release_module(c: xmp_context);
    /// `int xmp_start_player(xmp_context, int, int);` rate in Hz; format 0 = 16-bit signed stereo.
    pub fn xmp_start_player(c: xmp_context, rate: c_int, format: c_int) -> c_int;
    /// `void xmp_end_player(xmp_context);`
    pub fn xmp_end_player(c: xmp_context);
    /// `int xmp_play_buffer(xmp_context, void *, int, int);` loop 0 = never stop.
    pub fn xmp_play_buffer(c: xmp_context, buf: *mut c_void, size: c_int, loop_: c_int) -> c_int;
    /// `int xmp_set_player(xmp_context, int, int);`
    pub fn xmp_set_player(c: xmp_context, param: c_int, val: c_int) -> c_int;
    /// `int xmp_get_player(xmp_context, int);`
    pub fn xmp_get_player(c: xmp_context, param: c_int) -> c_int;
}
