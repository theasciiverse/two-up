//! The terminal: what it can show, and how it is left.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::time::Duration;
use std::time::Instant;

use crossterm::{cursor, event, execute, terminal};

use crate::paint::Colours;

/// Full colour when the terminal says so or is known to have it.
pub fn colours() -> Colours {
    let read = |name| std::env::var(name).unwrap_or_default().to_lowercase();
    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return Colours::None;
    }
    let (says, name) = (read("COLORTERM"), read("TERM"));
    let known = [
        "direct",
        "kitty",
        "ghostty",
        "alacritty",
        "foot",
        "wezterm",
        "contour",
    ];
    if says.contains("truecolor")
        || says.contains("24bit")
        || known.iter().any(|word| name.contains(word))
        || std::env::var_os("WT_SESSION").is_some()
    {
        Colours::True
    } else {
        Colours::Palette
    }
}

/// What `poll` says about the input after at most `wait` milliseconds: whether
/// there is some, and whether the terminal is gone.
#[cfg(unix)]
fn look(wait: libc::c_int) -> io::Result<(bool, bool)> {
    // macOS tells of a closed terminal only to those who ask for input.
    let mut input = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd, and the count says so.
    let ready = unsafe { libc::poll(&mut input, 1, wait) };
    if ready < 0 {
        let error = io::Error::last_os_error();
        // A signal: a new size, or the end, which the caller looks for.
        return if error.kind() == io::ErrorKind::Interrupted {
            Ok((false, false))
        } else {
            Err(error)
        };
    }
    let gone = input.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0;
    Ok((input.revents & libc::POLLIN != 0, gone))
}

/// Waits for input until `end`; an error when the terminal is gone.
/// Crossterm's own wait never comes back from a closed terminal, so it is only
/// asked after a look.
pub fn wait(end: Instant) -> io::Result<bool> {
    #[cfg(unix)]
    {
        if look(0)?.1 {
            return Err(io::Error::other("the terminal is gone"));
        }
        if event::poll(Duration::ZERO)? {
            return Ok(true);
        }
        let left = end.saturating_duration_since(Instant::now());
        let rounded = left + Duration::from_micros(999);
        if look(rounded.as_millis() as libc::c_int)?.1 {
            return Err(io::Error::other("the terminal is gone"));
        }
        event::poll(Duration::ZERO)
    }
    #[cfg(not(unix))]
    event::poll(end.saturating_duration_since(Instant::now()))
}

/// Ends the program when the terminal has gone and the show does not notice:
/// Crossterm reads for ever if that happens just while it looks for input.
#[cfg(unix)]
fn watch(stop: &AtomicBool) {
    // Time for the show to end by itself.
    let grace = Duration::from_millis(500);
    loop {
        // While the show writes to a terminal that does not listen, it cannot.
        let gone = look(200).is_ok_and(|(_, gone)| gone);
        if gone || stop.load(Ordering::Relaxed) {
            std::thread::sleep(grace);
            std::process::exit(1);
        }
        // Input is for the show; look again a little later.
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The full screen without a cursor; dropping it brings the shell's screen
/// back, also after a panic or a signal.
pub struct Screen {
    stop: Arc<AtomicBool>,
}

impl Screen {
    pub fn enter() -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        {
            use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
            for signal in [SIGHUP, SIGINT, SIGTERM] {
                signal_hook::flag::register(signal, Arc::clone(&stop))?;
            }
        }
        #[cfg(unix)]
        {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || watch(&stop));
        }
        let screen = Self { stop };
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            leave();
            before(panic);
        }));
        terminal::enable_raw_mode()?;
        execute!(
            io::stdout(),
            terminal::EnterAlternateScreen,
            cursor::Hide,
            terminal::DisableLineWrap
        )?;
        Ok(screen)
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        leave();
    }
}

fn leave() {
    let mut out = io::stdout();
    let _ = out.write_all(b"\x1b[?2026l\x1b[0m");
    let _ = execute!(
        out,
        terminal::EnableLineWrap,
        cursor::Show,
        terminal::LeaveAlternateScreen
    );
    let _ = terminal::disable_raw_mode();
}
