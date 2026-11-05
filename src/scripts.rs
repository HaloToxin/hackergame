//! Script storage: Pipe scripts saved to the homelab (slice 01.6,
//! issues #105, #106).
//!
//! Scripts live as plain text files in the homelab's scripts
//! directory: `$XDG_CONFIG_HOME/hackergame/scripts/` (or
//! `$HOME/.config/hackergame/scripts/`), overridable with
//! `$HACKERGAME_SCRIPTS_DIR` (used by tests). A script is one Pipe
//! program, one file, named `<name>.pipe`. Names are sanitized — no
//! path separators, no `..` — so a script name can never escape the
//! directory.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where scripts live.
pub fn scripts_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("HACKERGAME_SCRIPTS_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    crate::persist::config_base()
        .join("hackergame")
        .join("scripts")
}

/// Turn a player-typed name into a safe filename (`<name>.pipe`).
/// Rejects empty names, path separators, and parent-directory escapes.
pub fn normalize_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a script needs a name — try 'edit recon'".to_string());
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(format!(
            "'{name}' is not a safe script name — letters, numbers, '-' and '_' only"
        ));
    }
    if name.ends_with(".pipe") {
        Ok(name.to_string())
    } else {
        Ok(format!("{name}.pipe"))
    }
}

/// Path of a script inside `dir` (already normalized name).
pub fn script_path(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let file = normalize_name(name)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    Ok(dir.join(file))
}

/// Save `text` as a script in `dir`, creating the directory.
pub fn save_script(dir: &Path, name: &str, text: &str) -> io::Result<PathBuf> {
    let path = script_path(dir, name)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, text)?;
    Ok(path)
}

/// Load a script's text. `Err` (NotFound) when no script has that name.
pub fn load_script(dir: &Path, name: &str) -> io::Result<String> {
    let path = script_path(dir, name)?;
    fs::read_to_string(path)
}

/// Saved scripts, sorted by name: (filename, line count).
pub fn list_scripts(dir: &Path) -> Vec<(String, usize)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(String, usize)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            if path.extension().is_some_and(|ext| ext == "pipe") && path.is_file() {
                let name = path.file_name()?.to_string_lossy().into_owned();
                let lines = fs::read_to_string(&path)
                    .map(|t| t.lines().count())
                    .unwrap_or(0);
                Some((name, lines))
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "hackergame-scripts-test-{}-{}",
            std::process::id(),
            n
        ))
    }

    #[test]
    fn normalize_appends_pipe_and_rejects_escapes() {
        assert_eq!(normalize_name("recon").unwrap(), "recon.pipe");
        assert_eq!(normalize_name("recon.pipe").unwrap(), "recon.pipe");
        assert_eq!(normalize_name("  breach-2 ").unwrap(), "breach-2.pipe");
        assert!(normalize_name("").is_err());
        assert!(normalize_name("   ").is_err());
        assert!(normalize_name("../secret").is_err());
        assert!(normalize_name("a/b").is_err());
        assert!(normalize_name("a\\b").is_err());
        assert!(normalize_name("..").is_err());
    }

    #[test]
    fn save_load_round_trip() {
        let dir = temp_dir();
        let text = "servers | grep db | count\n";
        let path = save_script(&dir, "recon", text).expect("save");
        assert!(path.ends_with("recon.pipe"));
        assert_eq!(load_script(&dir, "recon").expect("load"), text);
        // Loading by the full name works too.
        assert_eq!(load_script(&dir, "recon.pipe").expect("load"), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_script_is_not_found() {
        let dir = temp_dir();
        let err = load_script(&dir, "nope").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_rejects_an_unsafe_name() {
        let dir = temp_dir();
        let err = save_script(&dir, "../escape", "x").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_scripts_sorts_by_name_and_counts_lines() {
        let dir = temp_dir();
        save_script(&dir, "zeta", "a\nb\nc\n").expect("save");
        save_script(&dir, "alpha", "only one\n").expect("save");
        // A non-.pipe file is not a script.
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("notes.txt"), "hello").expect("write");
        let listed = list_scripts(&dir);
        assert_eq!(
            listed,
            vec![
                ("alpha.pipe".to_string(), 1),
                ("zeta.pipe".to_string(), 3),
            ]
        );
        assert!(list_scripts(&temp_dir()).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
