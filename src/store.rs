//! The best night at each place, in a small text file.

use std::path::PathBuf;

use log::warn;

fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let read = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        read("LOCALAPPDATA")?
    } else {
        read("XDG_STATE_HOME").or_else(|| Some(read("HOME")?.join(".local/state")))?
    };
    Some(base.join("two-up"))
}

pub fn load() -> [Option<i32>; 4] {
    let text = folder()
        .and_then(|folder| std::fs::read_to_string(folder.join("best")).ok())
        .unwrap_or_default();
    parse(&text)
}

fn parse(text: &str) -> [Option<i32>; 4] {
    let mut lines = text.lines().map(|line| line.trim().parse().ok());
    std::array::from_fn(|_| lines.next().flatten())
}

fn write(best: &[Option<i32>; 4]) -> String {
    best.iter()
        .map(|b| b.map_or("-\n".into(), |v| format!("{v}\n")))
        .collect()
}

pub fn save(best: &[Option<i32>; 4]) {
    let Some(folder) = folder() else { return };
    let (new, path) = (folder.join("best.new"), folder.join("best"));
    let done = std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&new, write(best)))
        .and_then(|()| std::fs::rename(&new, &path));
    if let Err(error) = done {
        warn!("cannot save {}: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn best_nights_come_back() {
        let best = [Some(44), None, Some(-5), None];
        assert_eq!(super::parse(&super::write(&best)), best);
        assert_eq!(super::parse("what?\n"), [None; 4]);
    }
}
