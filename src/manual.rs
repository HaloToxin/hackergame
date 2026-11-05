//! Starter manual for the languages the player has unlocked
//! (slice 01.6, issue #109).
//!
//! One language so far: Pipe. The manual is shown by the shell's
//! `manual` command and teaches the whole language on one screen:
//! sources, transforms, actions, scripts, and the rules that keep a
//! script honest (discovered servers only, Trace charged like typing
//! by hand).

/// The full starter manual, as lines for the shell to print.
pub fn manual_lines() -> Vec<String> {
    vec![
        "PIPE — the starter manual".to_string(),
        String::new(),
        "Pipe is the onboarding language: one line, stages joined by '|'.".to_string(),
        "The output of one stage feeds the next. Run one-liners with".to_string(),
        "'pipe <program>', or save a script with 'edit <name>' and run".to_string(),
        "it with 'run <name>'.".to_string(),
        String::new(),
        "SOURCES (first stage — they produce data):".to_string(),
        "  servers   discovered servers: name, address, neighbours, vault, depth".to_string(),
        "  vaults    discovered vaults: server, cracked/total, stages_left, credits, drained, open".to_string(),
        "  wallet    your credits".to_string(),
        "  trace     the subnet's Trace: percent, band (quiet/warm/hot/critical)".to_string(),
        String::new(),
        "TRANSFORMS (they work on a list):".to_string(),
        "  grep <pattern>        keep rows containing the text".to_string(),
        "  where <field> <op> <value>   filter — ops: == != < > <= >=".to_string(),
        "  count                 how many rows".to_string(),
        "  take <n>              first n rows".to_string(),
        "  sort <field> [asc|desc]      order rows by a field".to_string(),
        String::new(),
        "ACTIONS (they change the world — one per program, alone):".to_string(),
        "  breach    crack one stage of this server's lock".to_string(),
        "  drain     empty this server's open vault into your wallet".to_string(),
        "  An action script does exactly what typing the command does:".to_string(),
        "  same Trace (+3 breach, +6 drain), same answers when there".to_string(),
        "  is no lock, no vault, or no dive. Running code itself is".to_string(),
        "  never charged Trace — only the noisy thing it does.".to_string(),
        String::new(),
        "EXAMPLES:".to_string(),
        "  pipe servers | grep db | count".to_string(),
        "  pipe vaults | where credits > 200 | sort credits desc".to_string(),
        "  pipe breach        (a one-line breach script)".to_string(),
        "  pipe trace".to_string(),
        String::new(),
        "SCRIPTS:".to_string(),
        "  edit <name>     open a script in the editor (Ctrl-S saves)".to_string(),
        "  scripts         list saved scripts".to_string(),
        "  run <name>      compile and run a saved script, in the shell".to_string(),
        "  compile <name>  compile only — errors without running anything".to_string(),
        "  Compiling is safe anywhere: it never touches the dive or the".to_string(),
        "  network, so the homelab is the right place to build tools.".to_string(),
        "  A script only ever sees discovered servers — the map's rule".to_string(),
        "  applies to code as well as to you.".to_string(),
        String::new(),
        "Every run reports its fuel and noise. A program that never".to_string(),
        "finishes hits the fuel cap (100,000) and stops instead of hanging.".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_covers_the_language() {
        let text = manual_lines().join("\n");
        for needle in [
            "servers", "vaults", "wallet", "trace", "grep", "where", "count", "take", "sort",
            "breach", "drain", "edit", "run", "compile", "fuel",
        ] {
            assert!(text.contains(needle), "manual never mentions {needle}");
        }
    }
}
