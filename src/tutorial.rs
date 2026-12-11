//! The in-terminal tutorial (slice 01.7, issues #229, #277).
//!
//! The tutorial starts entirely in the full-screen terminal: it teaches
//! the core loop — dive, scan, move, breach, drain, home — as the player
//! actually does it. Each step names one action; the player's own command
//! output advances the tutorial to the next step, so there is nothing to
//! click through and nothing to read ahead of doing. The 3D presentation
//! half of the tutorial (#230–#232) lives in milestone 02 and is out of
//! scope here.
//!
//! The starter routing key (issue #277) is handed out in step 1: the
//! player starts holding `DF-LOW-7F3A`, already decrypted, so the first
//! subnet opens before they have any shards. The key itself predates the
//! tutorial (slice 01.2); this slice wires it into the first thing a new
//! player reads.
//!
//! Tutorial progress persists in the save file (see `crate::save`), so
//! quitting mid-tutorial resumes where it left off. `tutorial skip`
//! dismisses it; `tutorial` shows the current step; `tutorial restart`
//! runs it again from the top.

use std::collections::VecDeque;

use crate::game::{Game, STARTER_KEY};

/// How many steps the tutorial has.
pub const STEP_COUNT: usize = 6;

/// State of the tutorial: which step the player is on, and whether it
/// is finished (completed, or skipped).
#[derive(Debug, Clone)]
pub struct TutorialState {
    /// Index of the current step (0..STEP_COUNT); STEP_COUNT when done.
    pub step: usize,
    /// True once the tutorial is finished or skipped.
    pub done: bool,
}

impl Default for TutorialState {
    fn default() -> Self {
        Self::new()
    }
}

impl TutorialState {
    pub fn new() -> Self {
        TutorialState {
            step: 0,
            done: false,
        }
    }

    /// Restore from a save file.
    pub fn from_save(step: usize, done: bool) -> Self {
        TutorialState {
            step: step.min(STEP_COUNT),
            done: done || step >= STEP_COUNT,
        }
    }

    /// True while there is a step left to do.
    pub fn is_active(&self) -> bool {
        !self.done && self.step < STEP_COUNT
    }

    /// Dismiss the tutorial. It stays dismissed until `restart`.
    pub fn skip(&mut self) {
        self.done = true;
        self.step = STEP_COUNT;
    }

    /// Run the tutorial again from the first step.
    pub fn restart(&mut self) {
        self.step = 0;
        self.done = false;
    }

    /// The text of the current step, or None when the tutorial is done.
    /// Step 4 (breach) names the nearest discovered vault, so the
    /// player is pointed at a real lock instead of told to go looking.
    pub fn current_line(&self, game: &Game) -> Option<String> {
        if !self.is_active() {
            return None;
        }
        let line = match self.step {
            0 => format!(
                "TUTORIAL 1/6 — Welcome to the homelab. Your starter routing key {STARTER_KEY} is already decrypted — no shards needed, no cracking to do. It opens your first subnet. Type `dive`."
            ),
            1 => "TUTORIAL 2/6 — You're in. The subnet is dark except for the gateway. Type `scan` to discover the servers next to you.".to_string(),
            2 => "TUTORIAL 3/6 — Move to one: `cd <name>` — pick a server from the scan. (Cycle a pane to 'map' with Ctrl-W t to see the subnet as a tree.)".to_string(),
            3 => format!(
                "TUTORIAL 4/6 — Some servers hold vaults behind multi-stage locks. {} Stand on one and `breach` until the lock opens — each breach cracks one stage.",
                nearest_vault_hint(game)
            ),
            4 => "TUTORIAL 5/6 — Lock open. `drain` empties the vault into your wallet — check it with `balance`.".to_string(),
            5 => "TUTORIAL 6/6 — `home` jacks out to the homelab. The subnet stays open — `dive` returns to it — and `save` keeps your wallet, keys, and progress for next time.".to_string(),
            _ => return None,
        };
        Some(line)
    }

    /// Advance the tutorial from the output lines of the command the
    /// player just ran. Only the current step's own action advances it,
    /// so doing things out of order neither skips steps nor stalls them:
    /// a step is done when its action is actually performed. Returns the
    /// next step's line (or the completion line) when a step advanced.
    pub fn note_lines(&mut self, game: &Game, lines: &[String]) -> Option<String> {
        if !self.is_active() {
            return None;
        }
        let advanced = match self.step {
            0 => lines
                .iter()
                .any(|l| l.contains("accepted") || l.contains("returning to subnet")),
            1 => lines.iter().any(|l| l.contains("scan complete")),
            2 => lines.iter().any(|l| l.contains("now at ")),
            // Only an open lock advances: step 5 says "Lock open".
            3 => lines.iter().any(|l| {
                l.contains("lock open — the vault can be drained now")
                    || l.contains("the lock is already open")
            }),
            4 => lines.iter().any(|l| {
                l.contains("credits into your wallet") || l.contains("already drained")
            }),
            5 => lines.iter().any(|l| l.contains("jacked out")),
            _ => false,
        };
        if !advanced {
            return None;
        }
        self.step += 1;
        if self.step >= STEP_COUNT {
            self.done = true;
            Some(
                "TUTORIAL — done. You know the loop: dive, scan, move, breach, drain, home — and `save` keeps it. (`tutorial restart` runs this again.)"
                    .to_string(),
            )
        } else {
            self.current_line(game)
        }
    }
}

/// Where the nearest vault is, for step 4. Only discovered vaults are
/// named — the tutorial never leaks a server the player hasn't found.
/// Prefers a vault the player is standing on, then the nearest
/// discovered one that still holds credits.
fn nearest_vault_hint(game: &Game) -> String {
    let Some(subnet) = &game.subnet else {
        return "Dive first, then scan until the map shows a ◆.".to_string();
    };
    let current = subnet.current_server();
    if let Some(v) = &current.vault {
        if !v.drained {
            return "There's a vault right here — `breach` to crack a stage.".to_string();
        }
    }
    // Nearest discovered vault with credits left, by breadth-first
    // search from the player's server.
    let mut seen = std::collections::HashSet::new();
    let mut queue = VecDeque::new();
    seen.insert(subnet.current);
    queue.push_back(subnet.current);
    while let Some(idx) = queue.pop_front() {
        let server = &subnet.servers[idx];
        if let Some(v) = &server.vault {
            if !v.drained && subnet.discovered.contains(&idx) {
                return format!("The nearest vault is on {} — stand there and `breach`.", server.name);
            }
        }
        for &nb in &server.neighbours {
            if seen.insert(nb) {
                queue.push_back(nb);
            }
        }
    }
    if subnet
        .servers
        .iter()
        .enumerate()
        .any(|(i, s)| s.vault.as_ref().is_some_and(|v| !v.drained) && subnet.discovered.contains(&i))
    {
        "a vault is already on the map — look for the ◆ and head for it.".to_string()
    } else {
        "No vault discovered yet — scan from adjacent servers until the map shows a ◆.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_game() -> Game {
        let mut game = Game::new();
        game.dive(None, Some(42));
        game
    }

    #[test]
    fn steps_advance_in_order_on_their_own_actions() {
        let mut tut = TutorialState::new();
        let game = Game::new();
        assert_eq!(tut.step, 0);
        assert!(tut.is_active());
        assert!(tut
            .current_line(&game)
            .unwrap()
            .contains(STARTER_KEY));

        // Out-of-order actions do nothing.
        assert!(tut
            .note_lines(&game, &["scan complete — 4 new servers:".to_string()])
            .is_none());
        assert_eq!(tut.step, 0);

        // Dive advances to step 2 (scan).
        let next = tut
            .note_lines(&game, &["key DF-LOW-7F3A accepted — opening subnet darkfiber/edge-52 (seed 42)".to_string()])
            .expect("step advanced");
        assert_eq!(tut.step, 1);
        assert!(next.contains("2/6") && next.contains("scan"));

        // Scan advances to step 3 (move).
        let next = tut
            .note_lines(&game, &["scan complete — 4 new servers:".to_string()])
            .expect("step advanced");
        assert_eq!(tut.step, 2);
        assert!(next.contains("3/6") && next.contains("cd"));

        // Move advances to step 4 (breach).
        let next = tut
            .note_lines(&game, &["now at db-01 (10.13.0.2) — a database frontend, humming along".to_string()])
            .expect("step advanced");
        assert_eq!(tut.step, 3);
        assert!(next.contains("4/6") && next.contains("breach"));

        // Looking at a vault or cracking one stage of several does not
        // advance; opening the lock does.
        let game = fresh_game();
        assert!(tut
            .note_lines(&game, &["vault on db-01 — lock 0/2 stages cracked ('breach' to crack the next)".to_string()])
            .is_none());
        assert!(tut
            .note_lines(&game, &["breach stage cracked — 1 stage left on this lock (trace 3%)".to_string()])
            .is_none());
        let next = tut
            .note_lines(&game, &["lock open — the vault can be drained now (trace 6%)".to_string()])
            .expect("step advanced");
        assert_eq!(tut.step, 4);
        assert!(next.contains("5/6") && next.contains("drain"));

        // Drain advances to step 6 (home).
        let next = tut
            .note_lines(&game, &["drained 300 credits into your wallet (balance: 300 cr, trace 9%)".to_string()])
            .expect("step advanced");
        assert_eq!(tut.step, 5);
        assert!(next.contains("6/6") && next.contains("home"));

        // Home finishes the tutorial.
        let done = tut
            .note_lines(&game, &["jacked out — back at the homelab. Subnet darkfiber/edge-52 is still open; 'dive' returns to it.".to_string()])
            .expect("step advanced");
        assert!(tut.done);
        assert!(!tut.is_active());
        assert!(done.contains("done"));
        assert!(tut.current_line(&game).is_none());
        // Nothing advances a finished tutorial.
        assert!(tut
            .note_lines(&game, &["key DF-LOW-7F3A accepted — opening subnet x (seed 1)".to_string()])
            .is_none());
    }

    #[test]
    fn skip_dismisses_and_restart_runs_it_again() {
        let mut tut = TutorialState::new();
        tut.skip();
        assert!(tut.done);
        assert!(!tut.is_active());
        assert!(tut.current_line(&Game::new()).is_none());
        tut.restart();
        assert!(!tut.done);
        assert_eq!(tut.step, 0);
        assert!(tut.is_active());
    }

    #[test]
    fn from_save_restores_step_and_done() {
        let tut = TutorialState::from_save(3, false);
        assert_eq!(tut.step, 3);
        assert!(tut.is_active());
        let tut = TutorialState::from_save(6, false);
        assert!(tut.done);
        let tut = TutorialState::from_save(0, true);
        assert!(tut.done);
        // Out-of-range steps clamp instead of panicking.
        let tut = TutorialState::from_save(99, false);
        assert!(tut.done);
    }

    #[test]
    fn step_four_names_a_discovered_vault() {
        let mut game = fresh_game();
        let mut tut = TutorialState::new();
        tut.step = 3;
        // No vault discovered yet: the hint says to scan, names nothing.
        let line = tut.current_line(&game).unwrap();
        assert!(line.contains("No vault discovered yet"));
        // Walk to the first vault, scanning as we go, so it is
        // discovered and the player is standing on it.
        let vault_idx = game
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .position(|s| s.vault.is_some())
            .expect("a vault");
        let mut prev = std::collections::HashMap::new();
        let mut queue = VecDeque::new();
        prev.insert(0usize, 0usize);
        queue.push_back(0usize);
        while let Some(n) = queue.pop_front() {
            if n == vault_idx {
                break;
            }
            for &nb in &game.subnet.as_ref().unwrap().servers[n].neighbours {
                if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(nb) {
                    e.insert(n);
                    queue.push_back(nb);
                }
            }
        }
        let mut chain = vec![vault_idx];
        let mut n = vault_idx;
        while n != 0 {
            n = prev[&n];
            chain.push(n);
        }
        chain.reverse();
        for &next in chain.iter().skip(1) {
            game.scan();
            let name = game.subnet.as_ref().unwrap().servers[next].name.clone();
            game.move_to(&name);
        }
        // Standing on the vault server: the hint says so.
        let line = tut.current_line(&game).unwrap();
        assert!(line.contains("right here"));
    }
}
