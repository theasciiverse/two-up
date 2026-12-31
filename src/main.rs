//! Two-up in the terminal: two pennies, a ring, and matchsticks for stakes.

#[cfg(target_os = "linux")]
mod alsa;
mod app;
mod game;
mod paint;
mod scene;
mod sound;
mod store;
mod term;
mod texts;

use std::io::{self, Write};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use log::{debug, info};

use app::App;
use paint::Painter;

const USAGE: &str = "\
Two-up: the Australian penny-tossing game, played for matchsticks.

usage: two-up [options]
  --mute        start with the sound off (m turns it on)
  --no-sound    do not open a sound device
  --seed N      the same pennies every time
  --help, --version

Set LOG_LEVEL=debug and send standard error to a file to see what it does.";

struct Options {
    mute: bool,
    sound: bool,
    seed: Option<u64>,
    /// For pictures: a size, keys to press, and seconds to wait after each.
    still: Option<(usize, usize, String)>,
}

fn options() -> Result<Option<Options>, String> {
    let mut found = Options {
        mute: false,
        sound: true,
        seed: None,
        still: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--mute" => found.mute = true,
            "--no-sound" => found.sound = false,
            "--seed" => found.seed = Some(value()?.parse().map_err(|_| "--seed needs a number")?),
            "--still" => {
                let size = value()?;
                let (cols, rows) = size.split_once('x').ok_or("a size is like 80x24")?;
                let number = |text: &str| text.parse::<usize>().map_err(|_| "a size is like 80x24");
                found.still = Some((number(cols)?, number(rows)?, value()?));
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "--version" | "-V" => {
                println!("two-up {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    Ok(Some(found))
}

fn main() {
    let level = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "off".into());
    env_logger::Builder::new().parse_filters(&level).init();
    let done = match options() {
        Ok(Some(options)) => run(&options).map_err(|error| error.to_string()),
        Ok(None) => Ok(()),
        Err(error) => Err(error),
    };
    if let Err(error) = done {
        let _ = writeln!(io::stderr(), "two-up: {error}");
        std::process::exit(1);
    }
}

fn run(options: &Options) -> io::Result<()> {
    let seed = options.seed.unwrap_or_else(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        now.map_or(1, |now| now.as_nanos() as u64)
    });
    if let Some((cols, rows, script)) = &options.still {
        return still(*cols, *rows, script, seed);
    }
    let mut app = App::new(seed, store::load(), options.mute);
    let sound = options.sound.then(|| sound::Sound::start(options.mute));
    let screen = term::Screen::enter()?;
    let colours = term::colours();
    info!("colors {colours:?}, seed {seed}");
    let mut painter = Painter::new();
    let mut before = Instant::now();
    let mut told = Instant::now();
    while !app.quit && !screen.stopped() {
        let now = Instant::now();
        app.tick((now - before).as_secs_f32().min(0.1));
        before = now;
        let (cols, rows) = terminal::size()?;
        let grid = app.draw(cols.into(), rows.into(), colours);
        let mut out = io::stdout().lock();
        out.write_all(painter.encode(&grid))?;
        out.flush()?;
        drop(out);
        if let Some(sound) = &sound {
            for (noise, loud) in app.noises.drain(..) {
                sound.play(noise, loud);
            }
            sound.mute(app.muted);
        }
        app.noises.clear();
        if std::mem::take(&mut app.changed) {
            store::save(&app.best);
        }
        if told.elapsed() > Duration::from_secs(1) {
            told = Instant::now();
            debug!("picture {cols}x{rows} drawn in {:?}", now.elapsed());
        }
        let end = now + Duration::from_millis(if app.lively() { 16 } else { 66 });
        while term::wait(end)? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if key.code == KeyCode::Char('c')
                        && key.modifiers.contains(KeyModifiers::CONTROL)
                    {
                        app.quit = true;
                    } else {
                        app.key(key.code);
                    }
                    break;
                }
                Event::Resize(..) => break,
                _ => {}
            }
        }
    }
    Ok(())
}

/// Prints one picture. In the script a digit waits that many half seconds,
/// `<` and `>` are the arrow keys, and anything else is that key.
fn still(cols: usize, rows: usize, script: &str, seed: u64) -> io::Result<()> {
    let mut app = App::new(seed, [None; 4], true);
    for sign in script.chars() {
        match sign {
            '0'..='9' => (0..sign as u32 - 48).for_each(|_| (0..10).for_each(|_| app.tick(0.05))),
            '<' => app.key(KeyCode::Left),
            '>' => app.key(KeyCode::Right),
            '_' => app.key(KeyCode::Char(' ')),
            other => app.key(KeyCode::Char(other)),
        }
    }
    let grid = app.draw(cols, rows, term::colours());
    io::stdout().write_all(Painter::new().encode(&grid))
}
