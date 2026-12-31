//! Sound output on Linux through the system's ALSA library, which is loaded
//! when sound starts. The program itself does not need the library, so it
//! starts and stays silent on machines without one.
//!
//! The device is opened in non-blocking mode: a stalled sound server can never
//! hold up the end of the program. This file comes from 130R.

#![allow(
    unsafe_code,
    reason = "ALSA is a C library loaded at run time; every block carries a SAFETY comment"
)]

use std::ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::ptr;
use std::sync::OnceLock;

use crate::sound::RATE;

pub const CHANNELS: usize = 2;
/// Sound buffered in the device, in microseconds.
const LATENCY_US: c_uint = 50_000;

// Constants of alsa/pcm.h.
const STREAM_PLAYBACK: c_int = 0;
const MODE_NONBLOCK: c_int = 1;
#[cfg(target_endian = "little")]
const FORMAT_S16: c_int = 2;
#[cfg(target_endian = "big")]
const FORMAT_S16: c_int = 3;
const ACCESS_RW_INTERLEAVED: c_int = 3;

type Handle = *mut c_void;
type ErrorHandler = unsafe extern "C" fn(*const c_char, c_int, *const c_char, c_int, *const c_char);

/// The library's functions this module calls.
struct Library {
    open: unsafe extern "C" fn(*mut Handle, *const c_char, c_int, c_int) -> c_int,
    set_params: unsafe extern "C" fn(Handle, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int,
    writei: unsafe extern "C" fn(Handle, *const c_void, c_ulong) -> c_long,
    recover: unsafe extern "C" fn(Handle, c_int, c_int) -> c_int,
    drop_frames: unsafe extern "C" fn(Handle) -> c_int,
    close: unsafe extern "C" fn(Handle) -> c_int,
}

/// ALSA prints its errors to the terminal by default, over the picture.
unsafe extern "C" fn stay_quiet(
    _file: *const c_char,
    _line: c_int,
    _function: *const c_char,
    _error: c_int,
    _format: *const c_char,
) {
}

fn library() -> Result<&'static Library, String> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn load() -> Result<Library, String> {
    // SAFETY: a constant, terminated name; loading ALSA runs no code of ours.
    let handle = unsafe { libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW) };
    if handle.is_null() {
        return Err("the ALSA library is not installed".to_string());
    }
    let symbol = |name: &CStr| -> Result<*mut c_void, String> {
        // SAFETY: `handle` is a library that stays loaded; `name` is terminated.
        let address = unsafe { libc::dlsym(handle, name.as_ptr()) };
        if address.is_null() {
            return Err(format!(
                "the ALSA library has no {}",
                name.to_string_lossy()
            ));
        }
        Ok(address)
    };
    let set_handler = symbol(c"snd_lib_error_set_handler")?;
    // SAFETY: every address is the ALSA function of that name, and the types
    // are those of alsa/pcm.h and alsa/error.h. The error handler takes more
    // arguments in C; on the supported ABIs a function that ignores them may
    // be called that way. Function pointers are never null here.
    unsafe {
        let set_handler: unsafe extern "C" fn(Option<ErrorHandler>) -> c_int =
            std::mem::transmute(set_handler);
        set_handler(Some(stay_quiet));
        Ok(Library {
            open: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(*mut Handle, *const c_char, c_int, c_int) -> c_int,
            >(symbol(c"snd_pcm_open")?),
            set_params: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int,
            >(symbol(c"snd_pcm_set_params")?),
            writei: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, *const c_void, c_ulong) -> c_long,
            >(symbol(c"snd_pcm_writei")?),
            recover: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, c_int, c_int) -> c_int,
            >(symbol(c"snd_pcm_recover")?),
            drop_frames: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> c_int>(
                symbol(c"snd_pcm_drop")?,
            ),
            close: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> c_int>(
                symbol(c"snd_pcm_close")?,
            ),
        })
    }
}

/// The open default output device.
pub struct Output {
    library: &'static Library,
    handle: Handle,
}

impl Output {
    /// Opens the default device for 16-bit stereo.
    pub fn open() -> Result<Self, String> {
        let library = library()?;
        let mut handle: Handle = ptr::null_mut();
        // SAFETY: `handle` is a valid place for the result and the name is
        // terminated.
        let error = unsafe {
            (library.open)(
                &raw mut handle,
                c"default".as_ptr(),
                STREAM_PLAYBACK,
                MODE_NONBLOCK,
            )
        };
        if error < 0 || handle.is_null() {
            return Err(format!("no default output device (ALSA error {error})"));
        }
        let output = Self { library, handle };
        // SAFETY: the handle was opened above and is closed only on drop.
        let error = unsafe {
            (library.set_params)(
                output.handle,
                FORMAT_S16,
                ACCESS_RW_INTERLEAVED,
                CHANNELS as c_uint,
                RATE,
                1,
                LATENCY_US,
            )
        };
        if error < 0 {
            return Err(format!("the output device refused 48 kHz ({error})"));
        }
        Ok(output)
    }

    /// Hands interleaved samples to the device and returns how many frames it
    /// took: none when its buffer is full.
    pub fn write(&mut self, samples: &[i16]) -> Result<usize, String> {
        // SAFETY: the pointer and the frame count describe `samples`, which
        // ALSA only reads during the call.
        let written = unsafe {
            (self.library.writei)(
                self.handle,
                samples.as_ptr().cast(),
                (samples.len() / CHANNELS) as c_ulong,
            )
        };
        if written >= 0 {
            return Ok(written as usize);
        }
        if written == -c_long::from(libc::EAGAIN) {
            return Ok(0);
        }
        // SAFETY: the handle is open; the error is the one ALSA returned.
        let error = unsafe { (self.library.recover)(self.handle, written as c_int, 1) };
        if error < 0 {
            return Err(format!("the output device failed ({error})"));
        }
        Ok(0)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: the handle is open and is not used after this.
        unsafe {
            let _ = (self.library.drop_frames)(self.handle);
            let _ = (self.library.close)(self.handle);
        }
    }
}
