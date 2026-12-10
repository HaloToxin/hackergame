//! Shard lab: a developer preview of the shard engine (slice 02.2).
//!
//! `shard-lab [seed]` runs a generated shard live in the sandbox pane, at
//! the simulation tick rate, so the engine can be seen working before the
//! real Faraday Sandbox exists. Loading shards you found, giving them
//! tasks and getting results is slice 02.4; the probe and clamps are
//! milestone 05. Nothing here touches the game state or the save.

use crate::shard::Shard;
use crate::ticker::TICK_HZ;

/// Steady task input fed to the entry nodes.
const INPUT: f32 = 0.8;
/// One line of text every this many ticks (two seconds).
const UTTER_EVERY: u64 = 2 * TICK_HZ as u64;
/// Text lines kept for the pane.
const KEEP: usize = 50;

pub struct Lab {
    pub shard: Shard,
    pub lines: Vec<String>,
}

impl Lab {
    pub fn new(shard: Shard) -> Self {
        Lab {
            shard,
            lines: Vec::new(),
        }
    }

    /// Run `n` ticks, adding a text line on every `UTTER_EVERY`th.
    pub fn run(&mut self, n: u32) {
        for _ in 0..n {
            self.shard.step(INPUT);
            if self.shard.tick.is_multiple_of(UTTER_EVERY) {
                self.lines.push(self.shard.utter());
                if self.lines.len() > KEEP {
                    self.lines.remove(0);
                }
            }
        }
    }

    /// The pane's view, already wrapped to `width` and at most `rows`
    /// rows: a header, the loudest named features as bars, one line for
    /// the dark (unmapped) ones, then as many of the newest text lines
    /// as fit.
    pub fn view(&self, rows: usize, width: usize) -> Vec<String> {
        let s = &self.shard;
        let mut head = vec![
            format!(
                "SHARD LAB · {} · {} nodes · tick {}",
                s.name,
                s.nodes.len(),
                s.tick
            ),
            "dev preview · real sandbox in 02.4 · `shard-lab stop`".to_string(),
            String::new(),
        ];
        let ranked = s.ranked();
        let bar = |a: f32| {
            let filled = (a * 16.0).round() as usize;
            format!("{}{} {a:.2}", "█".repeat(filled), "░".repeat(16 - filled))
        };
        for &i in ranked
            .iter()
            .filter(|&&i| s.nodes[i].label().is_some())
            .take(6)
        {
            let warn = if s.nodes[i].danger() { " !!" } else { "" };
            head.push(format!(
                "{:<31} {}{warn}",
                s.nodes[i].display(),
                bar(s.activation[i])
            ));
        }
        let dark: Vec<usize> = ranked
            .iter()
            .copied()
            .filter(|&i| s.nodes[i].label().is_none())
            .collect();
        let active = dark.iter().filter(|&&i| s.activation[i] > 0.05).count();
        if let Some(&loudest) = dark.first() {
            head.push(format!(
                "{:<31} {} BLIND SPOT {active}/{}",
                "feat_???? [UNMAPPED]",
                bar(s.activation[loudest]),
                dark.len()
            ));
        }
        head.push(String::new());
        let mut out = crate::ui::wrap_lines(&head, width);
        out.truncate(rows);
        // Newest text last; take lines from the end while they fit.
        let mut tail: Vec<String> = Vec::new();
        for line in self.lines.iter().rev() {
            let wrapped = crate::ui::wrap_lines(&[format!("> {line}")], width);
            if out.len() + tail.len() + wrapped.len() > rows {
                break;
            }
            tail.splice(0..0, wrapped);
        }
        out.extend(tail);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shardgen::generate;

    #[test]
    fn running_ticks_the_shard_and_speaks_on_schedule() {
        let mut lab = Lab::new(generate(1));
        lab.run(UTTER_EVERY as u32 * 3);
        assert_eq!(lab.shard.tick, UTTER_EVERY * 3);
        assert_eq!(lab.lines.len(), 3);
    }

    #[test]
    fn keeps_only_recent_lines() {
        let mut lab = Lab::new(generate(1));
        lab.run((UTTER_EVERY as usize * (KEEP + 5)) as u32);
        assert_eq!(lab.lines.len(), KEEP);
    }

    #[test]
    fn view_shows_named_bars_a_blind_spot_and_fits_the_pane() {
        let mut lab = Lab::new(generate(2));
        lab.run(400);
        let view = lab.view(24, 70);
        assert!(view[0].contains("SHARD LAB") && view[0].contains("tick 400"));
        let named = view
            .iter()
            .filter(|l| l.starts_with("feat_") && !l.contains("UNMAPPED"))
            .count();
        assert_eq!(named, 6);
        assert_eq!(view.iter().filter(|l| l.contains("BLIND SPOT")).count(), 1);
        assert!(view.len() <= 24);
        assert!(
            view.iter().all(|l| l.chars().count() <= 70),
            "every row fits"
        );
        assert!(view.iter().any(|l| l.starts_with("> ")));
    }

    #[test]
    fn the_newest_text_line_is_always_shown() {
        let mut lab = Lab::new(generate(3));
        lab.run(UTTER_EVERY as u32 * 30);
        let newest = lab.lines.last().unwrap().clone();
        let view = lab.view(20, 62);
        let shown = view.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
        let words: Vec<&str> = newest.split_whitespace().collect();
        assert!(
            shown.ends_with(words.last().unwrap()),
            "newest line is at the bottom"
        );
    }
}
