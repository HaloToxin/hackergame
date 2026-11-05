//! Pipe v1 (slice 01.5, issues #110, #111, #112, #193).
//!
//! Pipe is the onboarding language (GDD §4): high-level, imperative,
//! pipeline-centric, forgiving. In this slice it is a one-line pipeline
//! language over the game world, run from the shell with
//! `pipe <program>`:
//!
//! ```text
//! pipe servers | grep db | count
//! pipe vaults | where credits > 200 | sort credits desc
//! pipe wallet
//! ```
//!
//! A program is stages joined by `|`. Each stage is a command with
//! arguments; the output of one stage feeds the next. Sources
//! (`servers`, `vaults`, `wallet`, `trace`) come first; transforms
//! (`grep`, `where`, `count`, `take`, `sort`) work on lists.
//!
//! The compiler deliberately emits naive bytecode (issue #193, GDD §7A):
//! every literal gets its own constant (no pooling), every stage
//! boundary round-trips the pipeline value through the value stack, and
//! every call is preceded by a runtime type check. Pipe programs are
//! therefore easy to write and expensive to run — the tradeoff the
//! design wants, and the one Hex (a later slice) will undercut.
//!
//! Errors are forgiving and readable (issue #112): every failure names
//! the problem, points at the column, and offers a hint — including
//! "did you mean …?" suggestions for mistyped commands.

use std::collections::VecDeque;

use crate::game::Game;
use crate::vm::{Builtin, Kind, Op, Program, Value, Vm, VmError};

/// Sources: commands that produce data and must be the first stage.
const SOURCES: &[(&str, Builtin)] = &[
    ("servers", Builtin::Servers),
    ("vaults", Builtin::Vaults),
    ("wallet", Builtin::Wallet),
    ("trace", Builtin::Trace),
];

/// Transforms: commands that work on a list and must not be first.
const TRANSFORMS: &[(&str, Builtin)] = &[
    ("grep", Builtin::Grep),
    ("where", Builtin::Where),
    ("count", Builtin::Count),
    ("take", Builtin::Take),
    ("sort", Builtin::Sort),
];

/// Everything the compiler knows about one stage.
struct StageSpec {
    builtin: Builtin,
    /// True for sources (first stage only), false for transforms.
    source: bool,
    /// (min args, max args).
    arity: (usize, usize),
    /// One-line usage, for error hints.
    usage: &'static str,
}

fn spec(name: &str) -> Option<StageSpec> {
    Some(match name {
        "servers" => StageSpec { builtin: Builtin::Servers, source: true, arity: (0, 0), usage: "servers" },
        "vaults" => StageSpec { builtin: Builtin::Vaults, source: true, arity: (0, 0), usage: "vaults" },
        "wallet" => StageSpec { builtin: Builtin::Wallet, source: true, arity: (0, 0), usage: "wallet" },
        "trace" => StageSpec { builtin: Builtin::Trace, source: true, arity: (0, 0), usage: "trace" },
        "grep" => StageSpec { builtin: Builtin::Grep, source: false, arity: (1, 1), usage: "grep <pattern>" },
        "where" => StageSpec { builtin: Builtin::Where, source: false, arity: (3, 3), usage: "where <field> <op> <value> — e.g. where credits > 200" },
        "count" => StageSpec { builtin: Builtin::Count, source: false, arity: (0, 0), usage: "count" },
        "take" => StageSpec { builtin: Builtin::Take, source: false, arity: (1, 1), usage: "take <n>" },
        "sort" => StageSpec { builtin: Builtin::Sort, source: false, arity: (1, 2), usage: "sort <field> [asc|desc]" },
        _ => return None,
    })
}

fn all_command_names() -> Vec<&'static str> {
    SOURCES.iter().map(|(n, _)| *n).chain(TRANSFORMS.iter().map(|(n, _)| *n)).collect()
}

/// A Pipe failure: a plain-language message, an optional hint, and an
/// optional column in the program text.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeError {
    pub message: String,
    pub hint: Option<String>,
    pub col: Option<usize>,
}

impl PipeError {
    fn new(message: impl Into<String>) -> Self {
        PipeError { message: message.into(), hint: None, col: None }
    }

    fn hinted(message: impl Into<String>, hint: impl Into<String>) -> Self {
        PipeError { message: message.into(), hint: Some(hint.into()), col: None }
    }

    fn at(message: impl Into<String>, col: usize) -> Self {
        PipeError { message: message.into(), hint: None, col: Some(col) }
    }

    fn at_hinted(message: impl Into<String>, hint: impl Into<String>, col: usize) -> Self {
        PipeError { message: message.into(), hint: Some(hint.into()), col: Some(col) }
    }
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "pipe: {}", self.message)?;
        if let Some(col) = self.col {
            write!(f, " (column {col})")?;
        }
        if let Some(hint) = &self.hint {
            write!(f, "\n  hint: {hint}")?;
        }
        Ok(())
    }
}

/// One token of a Pipe program, with its column (1-based) for errors.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Pipe { col: usize },
    Word { text: String, quoted: bool, col: usize },
    Num { value: i64, col: usize },
}

fn lex(source: &str) -> Result<Vec<Tok>, PipeError> {
    let chars: Vec<char> = source.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let col = i + 1;
        match c {
            ' ' | '\t' => i += 1,
            '|' => {
                toks.push(Tok::Pipe { col });
                i += 1;
            }
            '"' | '\'' => {
                let quote = c;
                let mut text = String::new();
                let mut j = i + 1;
                let mut closed = false;
                while j < chars.len() {
                    let d = chars[j];
                    if d == '\\' && j + 1 < chars.len() && (chars[j + 1] == quote || chars[j + 1] == '\\') {
                        text.push(chars[j + 1]);
                        j += 2;
                    } else if d == quote {
                        closed = true;
                        j += 1;
                        break;
                    } else {
                        text.push(d);
                        j += 1;
                    }
                }
                if !closed {
                    return Err(PipeError::at_hinted(
                        "unterminated quote",
                        format!("add a closing {quote}"),
                        col,
                    ));
                }
                toks.push(Tok::Word { text, quoted: true, col });
                i = j;
            }
            _ => {
                let mut j = i;
                while j < chars.len() && !matches!(chars[j], ' ' | '\t' | '|') {
                    j += 1;
                }
                let text: String = chars[i..j].iter().collect();
                // A number is digits, optionally with a leading `-`.
                let is_num = {
                    let body = text.strip_prefix('-').unwrap_or(&text);
                    !body.is_empty() && body.chars().all(|d| d.is_ascii_digit())
                };
                if is_num {
                    match text.parse::<i64>() {
                        Ok(n) => toks.push(Tok::Num { value: n, col }),
                        Err(_) => {
                            return Err(PipeError::at_hinted(
                                format!("'{text}' is too big to be a number"),
                                "numbers are whole, like 42",
                                col,
                            ))
                        }
                    }
                } else {
                    toks.push(Tok::Word { text, quoted: false, col });
                }
                i = j;
            }
        }
    }
    Ok(toks)
}

/// One parsed stage: a command name and its argument values.
#[derive(Debug, Clone)]
struct Stage {
    name: String,
    args: Vec<Value>,
    col: usize,
}

fn parse(toks: &[Tok]) -> Result<Vec<Stage>, PipeError> {
    if toks.is_empty() {
        return Err(PipeError::hinted(
            "nothing to run",
            "try 'pipe servers | count'",
        ));
    }
    // Split on `|`; every segment is one stage. Keep the column of the
    // `|` that ended each segment, so a missing stage can point at it.
    let mut stages = Vec::new();
    let mut current: Vec<&Tok> = Vec::new();
    let mut segments: Vec<(Vec<&Tok>, usize)> = Vec::new();
    for tok in toks {
        if let Tok::Pipe { col } = tok {
            segments.push((std::mem::take(&mut current), *col));
        } else {
            current.push(tok);
        }
    }
    segments.push((current, toks.len()));
    for (si, (seg, pipe_col)) in segments.iter().enumerate() {
        if seg.is_empty() {
            return Err(PipeError::at_hinted(
                "a pipeline stage is missing here",
                if si == 0 {
                    "a program starts with a source — try 'pipe servers | count'"
                } else {
                    "a '|' needs a stage after it — or drop the trailing '|'"
                },
                *pipe_col,
            ));
        }
        let (name, name_col) = match seg[0] {
            Tok::Word { text, col, .. } => (text.to_lowercase(), *col),
            Tok::Num { value, col } => {
                return Err(PipeError::at_hinted(
                    format!("a stage can't start with a number ({value})"),
                    "stages start with a command — try 'servers', 'vaults', 'wallet', or 'trace'",
                    *col,
                ))
            }
            Tok::Pipe { col } => {
                return Err(PipeError::at("unexpected '|'", *col));
            }
        };
        let mut args = Vec::new();
        for tok in &seg[1..] {
            match tok {
                Tok::Word { text, quoted, .. } => {
                    if !*quoted && text == "true" {
                        args.push(Value::Bool(true));
                    } else if !*quoted && text == "false" {
                        args.push(Value::Bool(false));
                    } else {
                        args.push(Value::Str(text.clone()));
                    }
                }
                Tok::Num { value, .. } => args.push(Value::Int(*value)),
                Tok::Pipe { col } => {
                    return Err(PipeError::at("unexpected '|'", *col));
                }
            }
        }
        stages.push(Stage { name, args, col: name_col });
    }
    Ok(stages)
}

/// Edit distance between two words, for "did you mean" suggestions.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            let cost = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (row[j] + 1).min(row[j - 1] + 1).min(prev + cost);
            prev = cur;
        }
    }
    row[b.len()]
}

fn suggest(name: &str) -> Option<&'static str> {
    all_command_names()
        .into_iter()
        .map(|n| (edit_distance(name, n), n))
        .filter(|(d, _)| *d <= 2)
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

/// Validate the stages and compile them to bytecode. Deliberately
/// naive (issue #193): every literal gets its own constant, every
/// stage boundary round-trips the pipeline value through the value
/// stack, and every call is preceded by a runtime type check.
fn compile(stages: &[Stage]) -> Result<Program, PipeError> {
    let mut instrs: Vec<Op> = Vec::new();
    let mut consts: Vec<Value> = Vec::new();
    // r0 is the pipeline value. Argument literals load into r1, r2, …
    // (see emit_call).
    for (si, stage) in stages.iter().enumerate() {
        let Some(spec) = spec(&stage.name) else {
            let hint = match suggest(&stage.name) {
                Some(close) => format!("did you mean '{close}'?"),
                None => format!("available commands: {}", all_command_names().join(", ")),
            };
            return Err(PipeError::at_hinted(
                format!("unknown command '{}'", stage.name),
                hint,
                stage.col,
            ));
        };
        // Arity, checked before anything else runs.
        if stage.args.len() < spec.arity.0 || stage.args.len() > spec.arity.1 {
            return Err(PipeError::at_hinted(
                format!(
                    "'{}' needs {} — got {}",
                    stage.name,
                    if spec.arity.0 == spec.arity.1 {
                        format!("exactly {} argument{}", spec.arity.0, if spec.arity.0 == 1 { "" } else { "s" })
                    } else {
                        format!("{}–{} arguments", spec.arity.0, spec.arity.1)
                    },
                    stage.args.len()
                ),
                format!("try '{}'", spec.usage),
                stage.col,
            ));
        }
        // Position: sources first, transforms after.
        if si == 0 && !spec.source {
            return Err(PipeError::at_hinted(
                format!("'{}' needs a list to work on", stage.name),
                "start with a source — try 'servers', 'vaults', 'wallet', or 'trace'",
                stage.col,
            ));
        }
        if si > 0 && spec.source {
            return Err(PipeError::at_hinted(
                format!("'{}' produces data — it must be the first stage", stage.name),
                format!("put '{}' first, then the transforms", stage.name),
                stage.col,
            ));
        }
        // Argument-specific validation, with readable complaints.
        validate_args(stage, &spec)?;
        // Emit the stage.
        if spec.source {
            emit_call(&mut instrs, &mut consts, spec.builtin, &stage.args, 0)?;
        } else {
            // The naive stage boundary: check the input, then shove it
            // through the value stack and back for no reason at all.
            instrs.push(Op::Check { reg: 0, kind: Kind::List });
            instrs.push(Op::Push { src: 0 });
            instrs.push(Op::Pop { dst: 1 });
            instrs.push(Op::Move { dst: 0, src: 1 });
            emit_call(&mut instrs, &mut consts, spec.builtin, &stage.args, 0)?;
        }
    }
    instrs.push(Op::Return { src: 0 });
    Ok(Program { instrs, consts })
}

/// Emit one builtin call. Arguments load into r1, r2, … (one fresh
/// constant and one fresh register per argument — deliberately naive),
/// each preceded by a type check; the input list (for transforms) is
/// r0, so the call's argument list starts there.
fn emit_call(
    instrs: &mut Vec<Op>,
    consts: &mut Vec<Value>,
    builtin: Builtin,
    args: &[Value],
    input_reg: usize,
) -> Result<(), PipeError> {
    let mut arg_regs = vec![input_reg];
    for (i, arg) in args.iter().enumerate() {
        let reg = 1 + i;
        if reg >= 16 {
            return Err(PipeError::new("too many arguments for one stage"));
        }
        consts.push(arg.clone());
        let idx = consts.len() - 1;
        instrs.push(Op::LoadConst { dst: reg, const_idx: idx });
        let kind = match arg {
            Value::Int(_) => Kind::Int,
            Value::Str(_) => Kind::Str,
            Value::Bool(_) => Kind::Bool,
            Value::List(_) => Kind::List,
            Value::Row(_) => Kind::Row,
            Value::Null => Kind::Int, // unreachable for literals; keep the checker happy
        };
        instrs.push(Op::Check { reg, kind });
        arg_regs.push(reg);
    }
    // Sources take no input list: drop the r0 placeholder.
    if args.is_empty() && matches!(builtin, Builtin::Servers | Builtin::Vaults | Builtin::Wallet | Builtin::Trace) {
        arg_regs.clear();
    }
    instrs.push(Op::Call { dst: 0, builtin, args: arg_regs });
    Ok(())
}

fn validate_args(stage: &Stage, spec: &StageSpec) -> Result<(), PipeError> {
    let bad = |message: String| PipeError::at_hinted(message, format!("try '{}'", spec.usage), stage.col);
    match stage.name.as_str() {
        "take" => match &stage.args[0] {
            Value::Int(n) if *n >= 0 => Ok(()),
            Value::Int(_) => Err(bad("'take' needs a number 0 or higher".to_string())),
            other => Err(bad(format!("'take' needs a number, got {}", other.kind()))),
        },
        "where" => {
            let op = match &stage.args[1] {
                Value::Str(s) => s.as_str(),
                other => return Err(bad(format!("'where' needs an operator (==, !=, <, >, <=, >=), got {}", other.kind()))),
            };
            if !matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                return Err(bad(format!("'{op}' is not a comparison operator — use ==, !=, <, >, <=, or >=")));
            }
            Ok(())
        }
        "sort" => {
            if stage.args.len() == 2 {
                match &stage.args[1] {
                    Value::Str(s) if s == "asc" || s == "desc" => Ok(()),
                    Value::Str(s) => Err(bad(format!("'sort' direction is 'asc' or 'desc', not '{s}'"))),
                    other => Err(bad(format!("'sort' direction is 'asc' or 'desc', got {}", other.kind()))),
                }
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// The game data a Pipe program can see: a read-only snapshot taken
/// when the program runs. Only discovered servers are visible — the
/// map's rule, applied to code as well.
struct PipeHost {
    servers: Vec<Value>,
    vaults: Vec<Value>,
    credits: u64,
    trace: Option<(u8, &'static str)>,
    parked: bool,
}

impl PipeHost {
    fn from_game(game: &Game) -> Self {
        let mut servers = Vec::new();
        let mut vaults = Vec::new();
        let mut trace = None;
        if let Some(subnet) = &game.subnet {
            // Depths by BFS from the entry gateway.
            let mut depths = vec![usize::MAX; subnet.servers.len()];
            depths[0] = 0;
            let mut queue = VecDeque::from([0usize]);
            while let Some(n) = queue.pop_front() {
                for &nb in &subnet.servers[n].neighbours {
                    if depths[nb] == usize::MAX {
                        depths[nb] = depths[n] + 1;
                        queue.push_back(nb);
                    }
                }
            }
            for (i, s) in subnet.servers.iter().enumerate() {
                if !subnet.discovered.contains(&i) {
                    continue;
                }
                servers.push(Value::Row(vec![
                    ("name".to_string(), Value::Str(s.name.clone())),
                    ("address".to_string(), Value::Str(s.address.clone())),
                    ("neighbours".to_string(), Value::Int(s.neighbours.len() as i64)),
                    ("vault".to_string(), Value::Bool(s.vault.is_some())),
                    ("depth".to_string(), Value::Int(depths[i] as i64)),
                ]));
                if let Some(v) = &s.vault {
                    vaults.push(Value::Row(vec![
                        ("server".to_string(), Value::Str(s.name.clone())),
                        ("cracked".to_string(), Value::Int(v.stages_cracked as i64)),
                        ("total".to_string(), Value::Int(v.stages_total as i64)),
                        ("stages_left".to_string(), Value::Int(v.stages_left() as i64)),
                        ("credits".to_string(), Value::Int(v.credits as i64)),
                        ("drained".to_string(), Value::Bool(v.drained)),
                        ("open".to_string(), Value::Bool(v.is_open())),
                    ]));
                }
            }
            trace = Some((subnet.trace, subnet.trace_band()));
        }
        PipeHost {
            servers,
            vaults,
            credits: game.credits,
            trace,
            parked: game.parked.is_some(),
        }
    }

    fn no_dive(&self) -> String {
        if self.parked {
            "no dive active — 'dive' returns to your open subnet".to_string()
        } else {
            "no dive active — 'dive' first".to_string()
        }
    }
}

impl crate::vm::Host for PipeHost {
    fn call(&mut self, builtin: Builtin, args: &[Value]) -> Result<Value, String> {
        match builtin {
            Builtin::Servers => {
                if self.trace.is_none() {
                    return Err(self.no_dive());
                }
                Ok(Value::List(self.servers.clone()))
            }
            Builtin::Vaults => {
                if self.trace.is_none() {
                    return Err(self.no_dive());
                }
                Ok(Value::List(self.vaults.clone()))
            }
            Builtin::Wallet => Ok(Value::Int(self.credits as i64)),
            Builtin::Trace => match self.trace {
                Some((percent, band)) => Ok(Value::Row(vec![
                    ("percent".to_string(), Value::Int(percent as i64)),
                    ("band".to_string(), Value::Str(band.to_string())),
                ])),
                None => Err(self.no_dive()),
            },
            Builtin::Grep => {
                let list = expect_list(args.first())?;
                let pattern = expect_str(args.get(1), "grep", "a pattern")?;
                let needle = pattern.to_lowercase();
                let kept: Vec<Value> = list
                    .iter()
                    .filter(|v| v.to_string().to_lowercase().contains(&needle))
                    .cloned()
                    .collect();
                Ok(Value::List(kept))
            }
            Builtin::Where => {
                let list = expect_list(args.first())?;
                let field = expect_str(args.get(1), "where", "a field name")?;
                let op = expect_str(args.get(2), "where", "an operator")?;
                let want = args.get(3).cloned().unwrap_or(Value::Null);
                // An empty list has no fields to check: filtering it
                // just returns it, rather than complaining that a field
                // doesn't exist. (No vaults discovered yet is the common
                // case — the field exists, the rows don't.)
                if !list.is_empty()
                    && !list.iter().any(|row| row.field(field).is_some())
                {
                    let available = list
                        .iter()
                        .find_map(|row| {
                            let names = row.field_names();
                            (!names.is_empty()).then_some(names.join(", "))
                        })
                        .unwrap_or_default();
                    return Err(format!(
                        "no rows have a field called '{field}' — available fields: {available}"
                    ));
                }
                let kept: Vec<Value> = list
                    .iter()
                    .filter(|row| match row.field(field) {
                        Some(got) => compare(got, op, &want),
                        None => false,
                    })
                    .cloned()
                    .collect();
                Ok(Value::List(kept))
            }
            Builtin::Count => {
                let list = expect_list(args.first())?;
                Ok(Value::Int(list.len() as i64))
            }
            Builtin::Take => {
                let list = expect_list(args.first())?;
                let n = match args.get(1) {
                    Some(Value::Int(n)) if *n >= 0 => *n as usize,
                    Some(other) => {
                        return Err(format!("'take' needs a number, got {}", other.kind()));
                    }
                    None => return Err("'take' needs a number".to_string()),
                };
                Ok(Value::List(list.iter().take(n).cloned().collect()))
            }
            Builtin::Sort => {
                let list = expect_list(args.first())?;
                let field = expect_str(args.get(1), "sort", "a field name")?;
                let desc = matches!(args.get(2), Some(Value::Str(s)) if s == "desc");
                if !list.is_empty()
                    && !list.iter().any(|row| row.field(field).is_some())
                {
                    let available = list
                        .iter()
                        .find_map(|row| {
                            let names = row.field_names();
                            (!names.is_empty()).then_some(names.join(", "))
                        })
                        .unwrap_or_default();
                    return Err(format!(
                        "no rows have a field called '{field}' — available fields: {available}"
                    ));
                }
                let mut sorted = list.clone();
                sorted.sort_by(|a, b| {
                    let ord = match (a.field(field), b.field(field)) {
                        (Some(Value::Int(x)), Some(Value::Int(y))) => x.cmp(y),
                        (Some(Value::Str(x)), Some(Value::Str(y))) => x.cmp(y),
                        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x.cmp(y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        _ => std::cmp::Ordering::Equal,
                    };
                    if desc { ord.reverse() } else { ord }
                });
                Ok(Value::List(sorted))
            }
        }
    }
}

fn expect_list(arg: Option<&Value>) -> Result<Vec<Value>, String> {
    match arg {
        Some(Value::List(items)) => Ok(items.clone()),
        Some(other) => Err(format!("expected a list, got {}", other.kind())),
        None => Err("missing the list to work on".to_string()),
    }
}

fn expect_str<'a>(arg: Option<&'a Value>, cmd: &str, what: &str) -> Result<&'a str, String> {
    match arg {
        Some(Value::Str(s)) => Ok(s),
        Some(other) => Err(format!("'{cmd}' needs {what}, got {}", other.kind())),
        None => Err(format!("'{cmd}' needs {what}")),
    }
}

/// Compare a field value against a wanted value with `op`. Different
/// kinds never match (forgiving: the row is skipped, not an error).
fn compare(got: &Value, op: &str, want: &Value) -> bool {
    let ord = match (got, want) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
        _ => None,
    };
    let Some(ord) = ord else {
        return false;
    };
    match op {
        "==" => ord == std::cmp::Ordering::Equal,
        "!=" => ord != std::cmp::Ordering::Equal,
        "<" => ord == std::cmp::Ordering::Less,
        ">" => ord == std::cmp::Ordering::Greater,
        "<=" => ord != std::cmp::Ordering::Greater,
        ">=" => ord != std::cmp::Ordering::Less,
        _ => false,
    }
}

/// What a finished `pipe` run produces.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeRun {
    /// Output lines for the shell.
    pub lines: Vec<String>,
    /// Fuel the VM spent (sum of per-instruction costs).
    pub fuel: u32,
    /// Noise the VM generated (sum of per-instruction weights).
    pub noise: u32,
}

/// Compile and run one Pipe program against the current game state.
/// Read-only: a program can look at the dive, never change it — acting
/// on the world (breach scripts) is slice 01.6.
pub fn run_pipe(game: &Game, source: &str) -> Result<PipeRun, PipeError> {
    let toks = lex(source)?;
    let stages = parse(&toks)?;
    let program = compile(&stages)?;
    let mut host = PipeHost::from_game(game);
    let mut vm = Vm::new();
    match vm.run(&program, &mut host) {
        Ok(outcome) => {
            let mut lines = match &outcome.value {
                Value::List(items) if items.is_empty() => vec!["(no matches)".to_string()],
                Value::List(items) => items.iter().map(|v| v.to_string()).collect(),
                other => vec![other.to_string()],
            };
            lines.push(format!(
                "-- ran in {} fuel, {} noise (Trace is not charged for code in this slice)",
                outcome.fuel_used, outcome.noise
            ));
            Ok(PipeRun {
                lines,
                fuel: outcome.fuel_used,
                noise: outcome.noise,
            })
        }
        Err(VmError::BuiltinFailed { builtin, why }) => Err(PipeError::new(format!("{builtin}: {why}"))),
        Err(e) => Err(PipeError::new(e.to_string())),
    }
}

/// The compiled program for a source, for tests and later slices.
#[cfg(test)]
pub fn compile_source(source: &str) -> Result<Program, PipeError> {
    let toks = lex(source)?;
    let stages = parse(&toks)?;
    compile(&stages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen::generate;
    use std::time::Duration;

    fn game_with_dive(seed: u64) -> Game {
        let mut game = Game::new();
        game.subnet = Some(generate(seed, Duration::from_secs(3600)));
        game
    }

    fn run_ok(game: &Game, source: &str) -> PipeRun {
        run_pipe(game, source).unwrap_or_else(|e| panic!("'{source}' should run: {e}"))
    }

    #[test]
    fn lex_handles_quotes_pipes_and_numbers() {
        let toks = lex("servers | grep \"db 01\" | take 3").unwrap();
        assert_eq!(toks.len(), 7);
        assert!(matches!(toks[1], Tok::Pipe { .. }));
        assert!(matches!(toks[3], Tok::Word { ref text, quoted: true, .. } if text == "db 01"));
        assert!(matches!(toks[6], Tok::Num { value: 3, .. }));
    }

    #[test]
    fn lex_unterminated_quote_is_readable() {
        let err = lex("grep \"db").unwrap_err();
        assert!(err.message.contains("unterminated quote"));
        assert!(err.hint.unwrap().contains("closing"));
    }

    #[test]
    fn unknown_command_suggests_the_close_one() {
        let err = compile_source("servrs | count").unwrap_err();
        assert!(err.message.contains("unknown command 'servrs'"));
        assert_eq!(err.hint.as_deref(), Some("did you mean 'servers'?"));
    }

    #[test]
    fn unknown_command_with_no_close_match_lists_commands() {
        let err = compile_source("explode | count").unwrap_err();
        assert!(err.message.contains("unknown command 'explode'"));
        assert!(err.hint.unwrap().contains("available commands:"));
    }

    #[test]
    fn trailing_pipe_is_a_readable_error() {
        let err = compile_source("servers |").unwrap_err();
        assert!(err.message.contains("stage is missing"));
        assert!(err.hint.unwrap().contains("trailing '|'"));
    }

    #[test]
    fn transform_first_is_a_readable_error() {
        let err = compile_source("grep db").unwrap_err();
        assert!(err.message.contains("needs a list to work on"));
    }

    #[test]
    fn source_second_is_a_readable_error() {
        let err = compile_source("servers | servers").unwrap_err();
        assert!(err.message.contains("must be the first stage"));
    }

    #[test]
    fn arity_errors_name_the_command_and_show_usage() {
        let err = compile_source("servers | take").unwrap_err();
        assert!(err.message.contains("'take' needs exactly 1 argument"));
        assert_eq!(err.hint.as_deref(), Some("try 'take <n>'"));
        let err = compile_source("servers | count 1").unwrap_err();
        assert!(err.message.contains("'count' needs exactly 0 arguments"));
    }

    #[test]
    fn bad_where_operator_is_a_readable_error() {
        let err = compile_source("servers | where depth =~ 2").unwrap_err();
        assert!(err.message.contains("not a comparison operator"));
    }

    #[test]
    fn negative_take_is_refused() {
        let err = compile_source("servers | take -1").unwrap_err();
        assert!(err.message.contains("0 or higher"));
    }

    #[test]
    fn compiled_pipeline_is_naive() {
        let program = compile_source("servers | count").unwrap();
        // Minimal would be CALL, CALL, RETURN (3). Naive adds a type
        // check, a stack round-trip, and per-arg loads.
        assert!(program.instrs.len() > 4, "expected naive bloat, got {} instrs", program.instrs.len());
        assert!(program.instrs.iter().any(|op| matches!(op, Op::Check { .. })));
        assert!(program.instrs.iter().any(|op| matches!(op, Op::Push { .. })));
        assert!(program.instrs.iter().any(|op| matches!(op, Op::Pop { .. })));
    }

    #[test]
    fn repeated_literals_get_separate_constants() {
        let program = compile_source("servers | take 3 | take 3").unwrap();
        let threes = program
            .consts
            .iter()
            .filter(|c| matches!(c, Value::Int(3)))
            .count();
        assert_eq!(threes, 2, "naive compilation pools nothing: {threes} copies of 3");
    }

    #[test]
    fn compilation_is_deterministic() {
        let a = compile_source("vaults | where credits > 200 | sort credits desc").unwrap();
        let b = compile_source("vaults | where credits > 200 | sort credits desc").unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn servers_count_matches_the_generated_subnet() {
        let game = game_with_dive(42);
        let out = run_ok(&game, "servers | count");
        // Seed 42: 92 servers, all discovered? No — only the entry is
        // discovered before any scan. So the count is 1.
        assert!(out.lines.iter().any(|l| l.trim() == "1"), "lines: {:?}", out.lines);
    }

    #[test]
    fn scan_then_servers_count_grows() {
        let mut game = game_with_dive(42);
        game.scan();
        let out = run_ok(&game, "servers | count");
        // Entry + its 4 neighbours (seed 42).
        assert!(out.lines.iter().any(|l| l.trim() == "5"), "lines: {:?}", out.lines);
    }

    #[test]
    fn vaults_where_filters_by_credits() {
        let mut game = game_with_dive(42);
        // Reveal everything: scan from every discovered server until
        // nothing new appears.
        loop {
            let before = game.subnet.as_ref().unwrap().discovered.len();
            game.scan();
            // Move through the tree: scan from each discovered server.
            let discovered: Vec<usize> = game.subnet.as_ref().unwrap().discovered.iter().copied().collect();
            for idx in discovered {
                game.subnet.as_mut().unwrap().current = idx;
                game.scan();
            }
            let after = game.subnet.as_ref().unwrap().discovered.len();
            if after == before {
                break;
            }
        }
        let out = run_ok(&game, "vaults | where credits > 200 | count");
        // Vaults: 500, 300, 250, 150 — three above 200.
        assert!(out.lines.iter().any(|l| l.trim() == "3"), "lines: {:?}", out.lines);
        let out = run_ok(&game, "vaults | count");
        assert!(out.lines.iter().any(|l| l.trim() == "4"), "lines: {:?}", out.lines);
    }

    #[test]
    fn grep_filters_rows_by_text() {
        let mut game = game_with_dive(42);
        game.scan();
        // Seed 42's entry neighbours: archive-01, mail-01, dns-01,
        // monitor-02. None of them is a db server.
        let out = run_ok(&game, "servers | grep mail");
        assert!(
            out.lines.iter().any(|l| l.contains("mail-01")),
            "lines: {:?}",
            out.lines
        );
        let out = run_ok(&game, "servers | grep db");
        assert!(
            out.lines.iter().any(|l| l.contains("(no matches)")),
            "lines: {:?}",
            out.lines
        );
    }

    #[test]
    fn wallet_and_trace_report_state() {
        let game = game_with_dive(42);
        let out = run_ok(&game, "wallet");
        assert!(out.lines.iter().any(|l| l.trim() == "0"));
        let out = run_ok(&game, "trace");
        assert!(out.lines.iter().any(|l| l.contains("percent: 0")));
        assert!(out.lines.iter().any(|l| l.contains("band: quiet")));
    }

    #[test]
    fn sources_need_a_dive() {
        let game = Game::new();
        let err = run_pipe(&game, "servers | count").unwrap_err();
        assert!(err.message.contains("no dive active"));
        // Wallet works at the homelab.
        let out = run_ok(&game, "wallet");
        assert!(out.lines.iter().any(|l| l.trim() == "0"));
    }

    #[test]
    fn count_after_a_scalar_fails_readably() {
        let game = game_with_dive(42);
        let err = run_pipe(&game, "wallet | count").unwrap_err();
        assert!(err.message.contains("expected a list, got a number"));
    }

    #[test]
    fn where_with_an_unknown_field_names_the_available_fields() {
        let game = game_with_dive(42);
        let err = run_pipe(&game, "servers | where nosuch == 1").unwrap_err();
        assert!(err.message.contains("no rows have a field called 'nosuch'"));
        assert!(err.message.contains("available fields:"));
    }

    #[test]
    fn where_on_an_empty_list_returns_empty() {
        // Seed 42 after one scan: no vault discovered yet, so the
        // vaults list is empty — filtering it is fine, not an error.
        let mut game = game_with_dive(42);
        game.scan();
        let out = run_ok(&game, "vaults | where credits > 200 | count");
        assert!(out.lines.iter().any(|l| l.trim() == "0"), "lines: {:?}", out.lines);
    }

    #[test]
    fn same_program_twice_is_identical() {
        let mut game = game_with_dive(42);
        game.scan();
        let first = run_ok(&game, "servers | grep db | count");
        let second = run_ok(&game, "servers | grep db | count");
        assert_eq!(first, second);
    }

    #[test]
    fn sort_orders_rows_by_field() {
        let mut game = game_with_dive(42);
        // Reveal the whole subnet (see vaults_where_filters_by_credits).
        loop {
            let before = game.subnet.as_ref().unwrap().discovered.len();
            let discovered: Vec<usize> = game.subnet.as_ref().unwrap().discovered.iter().copied().collect();
            for idx in discovered {
                game.subnet.as_mut().unwrap().current = idx;
                game.scan();
            }
            let after = game.subnet.as_ref().unwrap().discovered.len();
            if after == before {
                break;
            }
        }
        let out = run_ok(&game, "vaults | sort credits desc");
        let credits: Vec<i64> = out
            .lines
            .iter()
            .filter_map(|l| {
                l.split("credits: ").nth(1)?.split(',').next()?.trim().parse().ok()
            })
            .collect();
        assert_eq!(credits, vec![500, 300, 250, 150], "lines: {:?}", out.lines);
    }
}
