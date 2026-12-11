//! Layout persistence: save the pane tree to a local JSON file on exit and
//! restore it on launch (issue #7).
//!
//! Location: `$HACKERGAME_LAYOUT_FILE` if set, otherwise
//! `<config>/hackergame/layout.json`, where `<config>` is chosen by
//! [`config_base`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::layout::Layout;

const CURRENT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SavedLayout {
    version: u32,
    layout: Layout,
}

/// The base config directory, shared by the layout file, the save file
/// and the scripts directory: `$XDG_CONFIG_HOME` if set; on Windows,
/// `%APPDATA%`; otherwise `$HOME/.config`; and only as a last resort a
/// `.config` folder in the current directory.
///
/// Windows doesn't set `HOME` for programs started from Explorer, so
/// relying on it put the game's files next to wherever it was launched.
/// `%APPDATA%` comes before `HOME` there so the game finds the same
/// files whether it was started from Explorer or from a shell that does
/// set `HOME`.
pub fn config_base() -> PathBuf {
    config_base_from(|k| std::env::var(k).ok(), cfg!(windows))
}

fn config_base_from(var: impl Fn(&str) -> Option<String>, windows: bool) -> PathBuf {
    let set = |k: &str| var(k).filter(|v| !v.is_empty());
    if let Some(xdg) = set("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg);
    }
    if windows {
        if let Some(appdata) = set("APPDATA") {
            return PathBuf::from(appdata);
        }
    }
    match set("HOME") {
        Some(home) => PathBuf::from(home).join(".config"),
        None => PathBuf::from(".config"),
    }
}

/// Where the layout file lives.
pub fn layout_path() -> PathBuf {
    if let Ok(path) = std::env::var("HACKERGAME_LAYOUT_FILE") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    config_base().join("hackergame").join("layout.json")
}

/// Save `layout` to the default location, creating parent directories.
pub fn save(layout: &Layout) -> io::Result<()> {
    save_to(layout, &layout_path())
}

/// Save `layout` to an explicit path (used by tests).
pub fn save_to(layout: &Layout, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let saved = SavedLayout {
        version: CURRENT_VERSION,
        layout: layout.clone(),
    };
    let json = serde_json::to_string_pretty(&saved)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, json)
}

/// Load the layout from the default location. `Ok(None)` when no saved
/// layout exists yet.
pub fn load() -> io::Result<Option<Layout>> {
    load_from(&layout_path())
}

/// Load the layout from an explicit path (used by tests).
pub fn load_from(path: &Path) -> io::Result<Option<Layout>> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let saved: SavedLayout = serde_json::from_str(&text)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            if saved.version != CURRENT_VERSION {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported layout version {}", saved.version),
                ));
            }
            Ok(Some(saved.layout))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::SplitDirection;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("hackergame-layout-test-{}-{}.json", std::process::id(), n))
    }

    #[test]
    fn save_load_round_trip_preserves_the_tree() {
        let path = temp_path();
        let mut layout = Layout::default_dashboard();
        layout.split_focused(SplitDirection::TopBottom);
        layout.cycle_focused_content();
        layout.focused = 2;

        save_to(&layout, &path).expect("save");
        let loaded = load_from(&path).expect("load").expect("layout present");
        assert_eq!(loaded.leaves(), layout.leaves());
        assert_eq!(loaded.focused, layout.focused);
        assert_eq!(
            loaded.pane_content(loaded.focused),
            layout.pane_content(layout.focused)
        );
        assert_eq!(
            loaded.leaf_rects(ratatui::layout::Rect::new(0, 0, 80, 24)),
            layout.leaf_rects(ratatui::layout::Rect::new(0, 0, 80, 24))
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn load_missing_file_returns_none() {
        let path = temp_path();
        assert!(load_from(&path).expect("load").is_none());
    }

    #[test]
    fn load_corrupt_file_is_an_error() {
        let path = temp_path();
        fs::write(&path, "{not json").expect("write");
        assert!(load_from(&path).is_err());
        let _ = fs::remove_file(&path);
    }

    // One test for the env override: env vars are process-global, so two
    // tests touching HACKERGAME_LAYOUT_FILE could race each other.
    #[test]
    fn layout_path_env_override_and_default() {
        std::env::set_var("HACKERGAME_LAYOUT_FILE", "/tmp/hg-test-override.json");
        assert_eq!(
            layout_path(),
            PathBuf::from("/tmp/hg-test-override.json")
        );
        std::env::remove_var("HACKERGAME_LAYOUT_FILE");
        assert!(layout_path().ends_with("hackergame/layout.json"));
    }

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(name, _)| *name == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn config_base_prefers_xdg_everywhere() {
        let vars = [("XDG_CONFIG_HOME", "/x"), ("APPDATA", "C:/a"), ("HOME", "/h")];
        assert_eq!(config_base_from(env(&vars), true), PathBuf::from("/x"));
        assert_eq!(config_base_from(env(&vars), false), PathBuf::from("/x"));
    }

    #[test]
    fn config_base_uses_appdata_on_windows_even_when_home_is_set() {
        let vars = [("APPDATA", "C:/a"), ("HOME", "/h")];
        assert_eq!(config_base_from(env(&vars), true), PathBuf::from("C:/a"));
        assert_eq!(config_base_from(env(&vars), false), PathBuf::from("/h/.config"));
    }

    #[test]
    fn config_base_ignores_empty_vars_and_falls_back_last_to_relative() {
        let vars = [("XDG_CONFIG_HOME", ""), ("APPDATA", "")];
        assert_eq!(config_base_from(env(&vars), true), PathBuf::from(".config"));
    }

}
