//! Local game save (slice 01.7, issue #209).
//!
//! Issue #209 asks for player state persisted on the server, but the
//! server architecture is still undecided (see SLICES.md) — so this
//! slice builds the local save that covers everything a player would
//! expect to survive between sessions at this stage of the game:
//! routing keys, wallet credits, the open subnet and the parked one,
//! and tutorial progress. No server-side or cloud persistence: that
//! belongs to a later milestone, once the server exists.
//!
//! A subnet is fully determined by its seed (slice 01.4), so the save
//! stores the seed plus the mutable deltas only: where the player is,
//! what they have discovered, the Trace level, and each vault's lock
//! and drain state. Loading regenerates the subnet from the seed and
//! re-applies the deltas. The dive window keeps running across
//! sessions — the elapsed time is stored, so a save loaded after the
//! window ran out finds the collapse waiting, exactly as a parked
//! subnet does.
//!
//! Slice 02.1 adds the hardware rack and storage, stored as item ids.
//! A save written before the rack existed has no rack record and
//! loads with the starter rack.
//!
//! Location: `$HACKERGAME_SAVE_FILE` if set, otherwise
//! `<config>/hackergame/save.json`, where `<config>` is chosen by
//! `crate::persist::config_base`. The file is versioned JSON.
//! A corrupt file, an unknown version, or a save whose contents do
//! not match what its seed regenerates is rejected with an error —
//! the client then starts fresh with a warning, never a crash and
//! never a silently half-loaded game.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::game::Game;
use crate::rack::{self, Rack};
use crate::subnet::{Subnet, TRACE_MAX};
use crate::tutorial::TutorialState;

const CURRENT_VERSION: u32 = 1;

/// Where the save file lives.
pub fn save_path() -> PathBuf {
    if let Ok(path) = std::env::var("HACKERGAME_SAVE_FILE") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    crate::persist::config_base()
        .join("hackergame")
        .join("save.json")
}

/// One vault's mutable state: which server holds it, how much of its
/// lock is cracked, whether it has been drained.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultSave {
    pub server: usize,
    pub stages_cracked: u8,
    pub drained: bool,
}

/// A subnet, as saved: the seed that regenerates it, plus the deltas
/// the player made. `server_count` is an integrity check — the seed
/// must regenerate exactly that many servers, or the save does not
/// match the game that wrote it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubnetSave {
    pub seed: u64,
    pub window_secs: u64,
    /// Seconds elapsed in the dive window when the game was saved.
    pub elapsed_secs: u64,
    pub current: usize,
    /// Discovered server indices, sorted.
    pub discovered: Vec<usize>,
    pub trace: u8,
    pub server_count: usize,
    pub vaults: Vec<VaultSave>,
}

/// The whole game, as saved.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub keys: Vec<String>,
    pub credits: u64,
    pub dives: u64,
    pub subnet: Option<SubnetSave>,
    pub parked: Option<SubnetSave>,
    /// Tutorial progress (added in version 1; defaulted so an older
    /// version-1 save without these fields still loads).
    #[serde(default)]
    pub tutorial_step: usize,
    #[serde(default)]
    pub tutorial_done: bool,
    /// The hardware rack (slice 02.1). Missing in older saves, which
    /// load with the starter rack.
    #[serde(default)]
    pub rack: Option<RackSave>,
}

/// The rack, as saved: one entry per slot (an item id, or None for an
/// empty slot), plus the ids of the items in storage.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RackSave {
    pub slots: Vec<Option<String>>,
    pub storage: Vec<String>,
}

fn rack_to_save(r: &Rack) -> RackSave {
    RackSave {
        slots: r.slots.iter().map(|s| s.map(|i| i.id.to_string())).collect(),
        storage: r.storage.iter().map(|i| i.id.to_string()).collect(),
    }
}

/// Rebuild the rack. An unknown item id, the wrong number of slots, or
/// a rack that draws more power than it supplies rejects the save.
fn rack_from_save(saved: &RackSave) -> io::Result<Rack> {
    let lookup = |id: &String| rack::find(id).ok_or_else(|| invalid("saved rack holds unknown hardware"));
    if saved.slots.len() != rack::SLOTS {
        return Err(invalid("saved rack has the wrong number of slots"));
    }
    let mut r = Rack::starter();
    for (slot, id) in r.slots.iter_mut().zip(&saved.slots) {
        *slot = id.as_ref().map(lookup).transpose()?;
    }
    r.storage = saved.storage.iter().map(lookup).collect::<io::Result<_>>()?;
    if !r.powered() {
        return Err(invalid("saved rack draws more power than it supplies"));
    }
    Ok(r)
}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    version: u32,
    save: SaveData,
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

fn subnet_to_save(subnet: &Subnet, now: Instant) -> SubnetSave {
    let mut discovered: Vec<usize> = subnet.discovered.iter().copied().collect();
    discovered.sort_unstable();
    let vaults = subnet
        .servers
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.vault.as_ref().map(|v| VaultSave {
                server: i,
                stages_cracked: v.stages_cracked,
                drained: v.drained,
            })
        })
        .collect();
    SubnetSave {
        seed: subnet.seed,
        window_secs: subnet.window.as_secs(),
        elapsed_secs: subnet.elapsed(now).as_secs(),
        current: subnet.current,
        discovered,
        trace: subnet.trace,
        server_count: subnet.servers.len(),
        vaults,
    }
}

/// Capture the game and tutorial as save data.
pub fn to_save(game: &Game, tutorial: &TutorialState) -> SaveData {
    let now = Instant::now();
    SaveData {
        keys: game.keys.clone(),
        credits: game.credits,
        dives: game.dives,
        subnet: game.subnet.as_ref().map(|s| subnet_to_save(s, now)),
        parked: game.parked.as_ref().map(|s| subnet_to_save(s, now)),
        tutorial_step: tutorial.step,
        tutorial_done: tutorial.done,
        rack: Some(rack_to_save(&game.rack)),
    }
}

/// Rebuild a subnet from its save record: regenerate from the seed,
/// then re-apply the deltas. Any inconsistency — wrong server count,
/// an index out of range, a vault record for a server that holds no
/// vault, more stages cracked than the lock has — rejects the whole
/// save.
fn subnet_from_save(saved: &SubnetSave) -> io::Result<Subnet> {
    if saved.window_secs == 0 {
        return Err(invalid("saved dive window is zero"));
    }
    if saved.trace > TRACE_MAX {
        return Err(invalid("saved Trace is out of range"));
    }
    if saved.current >= saved.server_count {
        return Err(invalid("saved position is outside the subnet"));
    }
    let opened_at = Instant::now() - Duration::from_secs(saved.elapsed_secs);
    let mut subnet = crate::gen::generate_at(
        saved.seed,
        Duration::from_secs(saved.window_secs),
        opened_at,
    );
    if subnet.servers.len() != saved.server_count {
        return Err(invalid(
            "saved server count does not match the subnet its seed generates",
        ));
    }
    for &idx in &saved.discovered {
        if idx >= saved.server_count {
            return Err(invalid("saved discovery lists a server outside the subnet"));
        }
    }
    subnet.discovered = saved.discovered.iter().copied().collect();
    subnet.current = saved.current;
    subnet.trace = saved.trace;
    for v in &saved.vaults {
        let Some(server) = subnet.servers.get_mut(v.server) else {
            return Err(invalid("saved vault is outside the subnet"));
        };
        let Some(vault) = server.vault.as_mut() else {
            return Err(invalid("saved vault is on a server that holds no vault"));
        };
        if v.stages_cracked > vault.stages_total {
            return Err(invalid("saved vault has more stages cracked than its lock has"));
        }
        vault.stages_cracked = v.stages_cracked;
        vault.drained = v.drained;
    }
    Ok(subnet)
}

/// Rebuild the game and tutorial from save data. The whole save is
/// rejected on the first inconsistency — a half-loaded game is worse
/// than a fresh one.
pub fn game_from_save(data: &SaveData) -> io::Result<(Game, TutorialState)> {
    if data.tutorial_step > crate::tutorial::STEP_COUNT {
        return Err(invalid("saved tutorial step is out of range"));
    }
    let mut game = Game::new();
    game.keys = data.keys.clone();
    game.credits = data.credits;
    game.dives = data.dives;
    game.subnet = match &data.subnet {
        Some(saved) => Some(subnet_from_save(saved)?),
        None => None,
    };
    game.parked = match &data.parked {
        Some(saved) => Some(subnet_from_save(saved)?),
        None => None,
    };
    if let Some(saved) = &data.rack {
        game.rack = rack_from_save(saved)?;
    }
    let tutorial = TutorialState::from_save(data.tutorial_step, data.tutorial_done);
    Ok((game, tutorial))
}

/// Save the game and tutorial to an explicit path (used by tests).
pub fn save_game_to(game: &Game, tutorial: &TutorialState, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = SaveFile {
        version: CURRENT_VERSION,
        save: to_save(game, tutorial),
    };
    let json = serde_json::to_string_pretty(&file)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, json)
}

/// Save the game and tutorial to the default location.
pub fn save_game(game: &Game, tutorial: &TutorialState) -> io::Result<()> {
    save_game_to(game, tutorial, &save_path())
}

/// Load the save from an explicit path (used by tests).
/// `Ok(None)` when no save exists yet.
pub fn load_game_from(path: &Path) -> io::Result<Option<SaveData>> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let file: SaveFile = serde_json::from_str(&text)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            if file.version != CURRENT_VERSION {
                return Err(invalid(&format!(
                    "unsupported save version {}",
                    file.version
                )));
            }
            Ok(Some(file.save))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Load the save from the default location. `Ok(None)` when no save
/// exists yet.
pub fn load_game() -> io::Result<Option<SaveData>> {
    load_game_from(&save_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir()
            .join(format!("hackergame-save-test-{}-{}.json", std::process::id(), n))
    }

    /// A game with real progress: dived (seed 42), scanned, moved,
    /// one vault breached and drained, credits in the wallet.
    fn progressed_game() -> Game {
        let mut game = Game::new();
        game.dive(None, Some(42));
        game.scan();
        // Walk to the first vault, scanning as we go.
        let target = game
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .position(|s| s.vault.is_some())
            .expect("a vault");
        let mut prev = std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        prev.insert(0usize, 0usize);
        queue.push_back(0usize);
        while let Some(n) = queue.pop_front() {
            if n == target {
                break;
            }
            for &nb in &game.subnet.as_ref().unwrap().servers[n].neighbours {
                if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(nb) {
                    e.insert(n);
                    queue.push_back(nb);
                }
            }
        }
        let mut chain = vec![target];
        let mut n = target;
        while n != 0 {
            n = prev[&n];
            chain.push(n);
        }
        chain.reverse();
        for &next in chain.iter().skip(1) {
            if !game.subnet.as_ref().unwrap().discovered.contains(&next) {
                game.scan();
            }
            let name = game.subnet.as_ref().unwrap().servers[next].name.clone();
            game.move_to(&name);
        }
        let stages = game
            .subnet
            .as_ref()
            .unwrap()
            .servers[target]
            .vault
            .as_ref()
            .unwrap()
            .stages_total;
        for _ in 0..stages {
            game.breach();
        }
        game.drain();
        game
    }

    #[test]
    fn round_trip_preserves_the_whole_game() {
        let path = temp_path();
        let game = progressed_game();
        let credits = game.credits;
        assert!(credits > 0, "the test game should have drained a vault");
        let seed = game.subnet.as_ref().unwrap().seed;
        let current = game.subnet.as_ref().unwrap().current;
        let discovered: Vec<usize> = game.subnet.as_ref().unwrap().discovered.iter().copied().collect();
        let trace = game.subnet.as_ref().unwrap().trace;
        let mut tut = TutorialState::new();
        tut.step = 4;

        save_game_to(&game, &tut, &path).expect("save");
        let data = load_game_from(&path).expect("load").expect("save present");
        let (loaded, loaded_tut) = game_from_save(&data).expect("rebuild");
        assert_eq!(loaded.credits, credits);
        assert_eq!(loaded.keys, game.keys);
        assert_eq!(loaded.dives, game.dives);
        assert_eq!(loaded_tut.step, 4);
        assert!(!loaded_tut.done);
        let subnet = loaded.subnet.as_ref().expect("open subnet");
        assert_eq!(subnet.seed, seed);
        assert_eq!(subnet.current, current);
        assert_eq!(subnet.trace, trace);
        let mut loaded_discovered: Vec<usize> = subnet.discovered.iter().copied().collect();
        loaded_discovered.sort_unstable();
        let mut expected = discovered.clone();
        expected.sort_unstable();
        assert_eq!(loaded_discovered, expected);
        // The drained vault is still drained, the lock still open.
        let vault = subnet.servers[current].vault.as_ref().expect("vault here");
        assert!(vault.is_open());
        assert!(vault.drained);
        // The loaded game behaves like the dive it left: `where`
        // reports the same spot, and the wallet still holds the credits.
        assert!(loaded
            .where_am_i()
            .iter()
            .any(|l| l.contains(&format!("wallet: {credits} credits"))));
        assert_eq!(loaded.location_name(), game.location_name());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn round_trip_with_no_dive_and_a_parked_subnet() {
        let path = temp_path();
        let mut game = Game::new();
        game.dive(None, Some(42));
        game.scan();
        game.home();
        assert!(game.parked.is_some());
        let parked_seed = game.parked.as_ref().unwrap().seed;
        let parked_discovered = game.parked.as_ref().unwrap().discovered.len();

        save_game_to(&game, &TutorialState::new(), &path).expect("save");
        let data = load_game_from(&path).expect("load").expect("save present");
        let (loaded, _) = game_from_save(&data).expect("rebuild");
        assert!(loaded.at_homelab());
        assert_eq!(loaded.credits, 0);
        let parked = loaded.parked.as_ref().expect("parked subnet");
        assert_eq!(parked.seed, parked_seed);
        assert_eq!(parked.discovered.len(), parked_discovered);
        // `dive` returns to the parked subnet, discovery intact.
        let mut loaded = loaded;
        loaded.dive(None, None);
        assert_eq!(loaded.subnet.as_ref().unwrap().seed, parked_seed);
        assert_eq!(
            loaded.subnet.as_ref().unwrap().discovered.len(),
            parked_discovered
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn load_missing_file_returns_none() {
        let path = temp_path();
        assert!(load_game_from(&path).expect("load").is_none());
    }

    #[test]
    fn load_corrupt_file_is_an_error() {
        let path = temp_path();
        fs::write(&path, "{not json").expect("write");
        assert!(load_game_from(&path).is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn load_unknown_version_is_an_error() {
        let path = temp_path();
        let game = Game::new();
        save_game_to(&game, &TutorialState::new(), &path).expect("save");
        let text = fs::read_to_string(&path).expect("read");
        let bumped = text.replacen("\"version\": 1", "\"version\": 99", 1);
        assert_ne!(text, bumped, "the version field should be present");
        fs::write(&path, bumped).expect("write");
        assert!(load_game_from(&path).is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn tampered_server_count_is_rejected() {
        let path = temp_path();
        let mut game = Game::new();
        game.dive(None, Some(42));
        save_game_to(&game, &TutorialState::new(), &path).expect("save");
        let mut data = load_game_from(&path).expect("load").expect("save present");
        data.subnet.as_mut().unwrap().server_count += 1;
        assert!(game_from_save(&data).is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn tampered_vault_record_is_rejected() {
        let path = temp_path();
        let game = progressed_game();
        save_game_to(&game, &TutorialState::new(), &path).expect("save");
        let mut data = load_game_from(&path).expect("load").expect("save present");
        // Point a vault record at a server that holds no vault.
        let first = data.subnet.as_mut().unwrap().vaults[0].server;
        let no_vault = (0..data.subnet.as_ref().unwrap().server_count)
            .find(|&i| {
                i != first
                    && !data
                        .subnet
                        .as_ref()
                        .unwrap()
                        .vaults
                        .iter()
                        .any(|v| v.server == i)
            })
            .expect("a vaultless server");
        data.subnet.as_mut().unwrap().vaults[0].server = no_vault;
        assert!(game_from_save(&data).is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn elapsed_time_survives_and_an_expired_window_collapses() {
        let mut game = Game::new();
        game.dive(None, Some(42));
        // Save with the window nearly spent: rebuild the save record
        // by hand with 59 minutes elapsed.
        let mut data = to_save(&game, &TutorialState::new());
        data.subnet.as_mut().unwrap().elapsed_secs = 59 * 60;
        let (loaded, _) = game_from_save(&data).expect("rebuild");
        let left = loaded
            .subnet
            .as_ref()
            .unwrap()
            .time_left(Instant::now());
        assert!(
            left.as_secs() <= 60 && left.as_secs() > 0,
            "about a minute left, got {}s",
            left.as_secs()
        );
        // And a save past the window loads, then collapses on tick —
        // the collapse is waiting for the player, not a load error.
        data.subnet.as_mut().unwrap().elapsed_secs = 3601;
        let (mut loaded, _) = game_from_save(&data).expect("rebuild");
        assert!(loaded.subnet.is_some());
        let lines = loaded.tick(Instant::now());
        assert!(loaded.subnet.is_none());
        assert!(lines.iter().any(|l| l.contains("COLLAPSE")));
    }

    // --- Slice 02.1: the rack ---

    #[test]
    fn round_trip_preserves_the_rack_and_storage() {
        let path = temp_path();
        let mut game = Game::new();
        game.credits = 2_000;
        game.buy("psu-500");
        game.buy("blade-r2");
        game.buy("fan-wall");
        game.install("psu-500", Some(6));
        game.install("blade-r2", None);
        save_game_to(&game, &TutorialState::new(), &path).expect("save");
        let data = load_game_from(&path).expect("load").expect("save present");
        let (loaded, _) = game_from_save(&data).expect("rebuild");
        assert_eq!(loaded.rack, game.rack);
        assert_eq!(loaded.credits, game.credits);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_save_without_a_rack_loads_the_starter_rack() {
        let path = temp_path();
        save_game_to(&Game::new(), &TutorialState::new(), &path).expect("save");
        let text = fs::read_to_string(&path).expect("read");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("json");
        json["save"].as_object_mut().unwrap().remove("rack");
        fs::write(&path, json.to_string()).expect("write");
        let data = load_game_from(&path).expect("load").expect("save present");
        assert!(data.rack.is_none());
        let (loaded, _) = game_from_save(&data).expect("rebuild");
        assert_eq!(loaded.rack, Rack::starter());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn tampered_racks_are_rejected() {
        let mut data = to_save(&Game::new(), &TutorialState::new());
        data.rack.as_mut().unwrap().storage.push("toaster".to_string());
        assert!(game_from_save(&data).is_err());

        let mut data = to_save(&Game::new(), &TutorialState::new());
        data.rack.as_mut().unwrap().slots.push(None);
        assert!(game_from_save(&data).is_err());

        // Two lab tensor cards on a 300 W PSU: overdrawn.
        let mut data = to_save(&Game::new(), &TutorialState::new());
        let slots = &mut data.rack.as_mut().unwrap().slots;
        slots[2] = Some("tensor-l3".to_string());
        slots[3] = Some("tensor-l3".to_string());
        assert!(game_from_save(&data).is_err());
    }

}
