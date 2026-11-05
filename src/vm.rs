//! One deterministic register-based bytecode VM (slice 01.5, issues
//! #189, #190).
//!
//! Every language in the game — Pipe now, Hex/Flux/Lith later — compiles
//! to this exact same bytecode. The VM is deliberately small and fully
//! deterministic: same program + same input always produces the same
//! output, the same fuel, and the same noise. There is no clock, no
//! randomness, and no I/O inside the VM; the only way a program touches
//! the game world is through a [`Host`] builtin call, and the host data
//! is always handed in in a fixed order.
//!
//! Fuel and noise (GDD §7A): every instruction has a fixed `u32` fuel
//! cost and a fixed `u8` noise weight. A run is capped at [`FUEL_LIMIT`]
//! fuel — a program that never terminates hits the cap and fails with
//! [`VmError::FuelExhausted`] instead of hanging. The run reports the
//! fuel used and the noise generated; the shell prints both. No Trace is
//! charged for running code in this slice: the stories don't specify a
//! Trace cost, so none is invented (see the PR body).

use std::fmt;

/// How many general-purpose registers the VM has (r0–r15).
pub const REGISTERS: usize = 16;

/// Fuel cap per run: a program that spends this much never finishes.
pub const FUEL_LIMIT: u32 = 100_000;

/// A value a register, a constant, or a stack slot can hold.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Str(String),
    Bool(bool),
    List(Vec<Value>),
    /// A row of named fields, e.g. one discovered server.
    Row(Vec<(String, Value)>),
    Null,
}

impl Value {
    /// Plain-language name of the value's kind, for error messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Int(_) => "a number",
            Value::Str(_) => "a string",
            Value::Bool(_) => "a boolean",
            Value::List(_) => "a list",
            Value::Row(_) => "a row",
            Value::Null => "nothing",
        }
    }

    /// Look up a field of a row, by name.
    pub fn field(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Row(fields) => fields.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The field names of a row, in order.
    pub fn field_names(&self) -> Vec<String> {
        match self {
            Value::Row(fields) => fields.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::List(items) => {
                // Lists render one element per line; the shell prints
                // each line separately.
                let mut first = true;
                for item in items {
                    if !first {
                        writeln!(f)?;
                    }
                    first = false;
                    write!(f, "{item}")?;
                }
                Ok(())
            }
            Value::Row(fields) => {
                let mut first = true;
                for (k, v) in fields {
                    if !first {
                        write!(f, ", ")?;
                    }
                    first = false;
                    write!(f, "{k}: {v}")?;
                }
                Ok(())
            }
            Value::Null => write!(f, "(nothing)"),
        }
    }
}

/// One bytecode instruction. Every variant has a fixed fuel cost and a
/// fixed noise weight (see [`Op::fuel`] and [`Op::noise`]).
///
/// The full set is the VM's instruction-set architecture: arithmetic and
/// jumps are exercised by the VM's tests in this slice, and Hex (a later
/// slice) maps 1:1 onto them. The Pipe compiler in this slice only
/// emits a subset (loads, checks, stack ops, calls, return), so the
/// lint below would otherwise flag the rest as dead.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `dst = consts[idx]`.
    LoadConst { dst: usize, const_idx: usize },
    /// `dst = src`.
    Move { dst: usize, src: usize },
    /// `dst = a + b` (integers only).
    Add { dst: usize, a: usize, b: usize },
    /// `dst = a - b` (integers only).
    Sub { dst: usize, a: usize, b: usize },
    /// `dst = a * b` (integers only).
    Mul { dst: usize, a: usize, b: usize },
    /// `dst = a / b` (integers only; division by zero is an error).
    Div { dst: usize, a: usize, b: usize },
    /// `dst = a % b` (integers only; division by zero is an error).
    Mod { dst: usize, a: usize, b: usize },
    /// `dst = (a == b)`.
    Eq { dst: usize, a: usize, b: usize },
    /// `dst = (a < b)` (integers or strings).
    Lt { dst: usize, a: usize, b: usize },
    /// `dst = (a > b)` (integers or strings).
    Gt { dst: usize, a: usize, b: usize },
    /// Unconditional jump to instruction `target`.
    Jump { target: usize },
    /// Jump to `target` when register `cond` holds true.
    JumpIf { cond: usize, target: usize },
    /// Jump to `target` when register `cond` holds false.
    JumpIfNot { cond: usize, target: usize },
    /// `dst = builtin(args...)`. The builtin is a host call; the VM
    /// itself never touches the game world.
    Call { dst: usize, builtin: Builtin, args: Vec<usize> },
    /// Fail unless register `reg` holds a value of the expected kind.
    /// The naive Pipe compiler emits these liberally (GDD §7A: "extra
    /// type checks"); they are real checks, not decoration.
    Check { reg: usize, kind: Kind },
    /// Push the register's value onto the value stack.
    Push { src: usize },
    /// Pop the top of the value stack into a register.
    Pop { dst: usize },
    /// Halt and return the register's value as the program's result.
    Return { src: usize },
}

/// The kind a [`Op::Check`] expects a register to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int,
    Str,
    Bool,
    List,
    Row,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Int => "a number",
            Kind::Str => "a string",
            Kind::Bool => "a boolean",
            Kind::List => "a list",
            Kind::Row => "a row",
        }
    }

    pub fn matches(self, value: &Value) -> bool {
        matches!(
            (self, value),
            (Kind::Int, Value::Int(_))
                | (Kind::Str, Value::Str(_))
                | (Kind::Bool, Value::Bool(_))
                | (Kind::List, Value::List(_))
                | (Kind::Row, Value::Row(_))
        )
    }
}

/// Builtins a program can call. The VM dispatches them to the [`Host`];
/// the names are the Pipe stage names, so a Pipe program reads like the
/// bytecode it compiles to. `Breach` and `Drain` are actions (slice
/// 01.6): they act on the current server's vault, so unlike the other
/// builtins they change the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Servers,
    Vaults,
    Wallet,
    Trace,
    Grep,
    Where,
    Count,
    Take,
    Sort,
    Breach,
    Drain,
}

impl Builtin {
    pub fn name(self) -> &'static str {
        match self {
            Builtin::Servers => "servers",
            Builtin::Vaults => "vaults",
            Builtin::Wallet => "wallet",
            Builtin::Trace => "trace",
            Builtin::Grep => "grep",
            Builtin::Where => "where",
            Builtin::Count => "count",
            Builtin::Take => "take",
            Builtin::Sort => "sort",
            Builtin::Breach => "breach",
            Builtin::Drain => "drain",
        }
    }
}

impl Op {
    /// Fixed fuel cost of one execution of this instruction (GDD §7A).
    /// Calls cost the most: they do real work in the host.
    pub fn fuel(&self) -> u32 {
        match self {
            Op::LoadConst { .. } => 1,
            Op::Move { .. } => 1,
            Op::Add { .. } | Op::Sub { .. } | Op::Mul { .. } => 2,
            Op::Div { .. } | Op::Mod { .. } => 3,
            Op::Eq { .. } | Op::Lt { .. } | Op::Gt { .. } => 1,
            Op::Jump { .. } => 1,
            Op::JumpIf { .. } | Op::JumpIfNot { .. } => 1,
            Op::Call { .. } => 10,
            Op::Check { .. } => 1,
            Op::Push { .. } | Op::Pop { .. } => 1,
            Op::Return { .. } => 1,
        }
    }

    /// Fixed noise weight of one execution of this instruction (GDD §7A).
    /// Calls are the noisiest: they reach out of the VM into the world.
    pub fn noise(&self) -> u8 {
        match self {
            Op::Call { .. } => 3,
            Op::Div { .. } | Op::Mod { .. } => 2,
            _ => 1,
        }
    }
}

/// A compiled program: instructions plus the constant pool they draw
/// from. `LoadConst` indexes into `consts`.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub instrs: Vec<Op>,
    pub consts: Vec<Value>,
}

/// What a finished run produces.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// The value the program returned.
    pub value: Value,
    /// Total fuel spent (sum of per-instruction costs).
    pub fuel_used: u32,
    /// Total noise generated (sum of per-instruction weights).
    pub noise: u32,
}

/// Something that went wrong while running a program. Messages are
/// plain language: the player reads them in the shell.
#[derive(Debug, Clone, PartialEq)]
pub enum VmError {
    /// The program spent its whole fuel budget and never finished.
    FuelExhausted { fuel_used: u32 },
    /// Division or modulo by zero.
    DivByZero,
    /// An operation got a value of the wrong kind.
    TypeError { expected: &'static str, got: &'static str },
    /// A jump target past the end of the program.
    BadJump { target: usize },
    /// A register index outside r0–r15.
    BadRegister { reg: usize },
    /// A constant index past the end of the pool.
    BadConst { idx: usize },
    /// `Pop` with an empty value stack.
    StackUnderflow,
    /// A builtin call failed; the message comes from the host.
    BuiltinFailed { builtin: &'static str, why: String },
    /// A conditional jump read a non-boolean register.
    NotACondition { got: &'static str },
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::FuelExhausted { fuel_used } => write!(
                f,
                "ran out of fuel after {fuel_used} — the program never finished (check for an endless loop)"
            ),
            VmError::DivByZero => write!(f, "division by zero"),
            VmError::TypeError { expected, got } => {
                write!(f, "expected {expected}, got {got}")
            }
            VmError::BadJump { target } => {
                write!(f, "jump to instruction {target}, past the end of the program")
            }
            VmError::BadRegister { reg } => write!(f, "no such register r{reg} (r0–r15 only)"),
            VmError::BadConst { idx } => write!(f, "no constant #{idx} in this program"),
            VmError::StackUnderflow => write!(f, "popped from an empty stack"),
            VmError::BuiltinFailed { builtin, why } => write!(f, "{builtin}: {why}"),
            VmError::NotACondition { got } => {
                write!(f, "a jump tested {got} instead of true/false")
            }
        }
    }
}

/// The world a program can call into. Builtins are host functions: the
/// VM passes the argument values, the host answers with a value. The
/// host must answer deterministically — same arguments, same answer —
/// or the VM's determinism guarantee means nothing.
pub trait Host {
    fn call(&mut self, builtin: Builtin, args: &[Value]) -> Result<Value, String>;
}

/// The virtual machine: 16 registers, a value stack, a program counter,
/// and running fuel/noise tallies.
#[derive(Debug)]
pub struct Vm {
    regs: [Value; REGISTERS],
    stack: Vec<Value>,
    fuel_used: u32,
    noise: u32,
}

impl Vm {
    pub fn new() -> Self {
        Vm {
            regs: std::array::from_fn(|_| Value::Null),
            stack: Vec::new(),
            fuel_used: 0,
            noise: 0,
        }
    }

    /// Run a program to completion (or to the first error). The same
    /// program on the same host always returns the same outcome.
    pub fn run(&mut self, program: &Program, host: &mut dyn Host) -> Result<RunOutcome, VmError> {
        let mut pc = 0usize;
        while pc < program.instrs.len() {
            let op = &program.instrs[pc];
            // Charge fuel before executing: a run that hits the cap dies
            // on the instruction that spends the last of it.
            self.fuel_used = self.fuel_used.saturating_add(op.fuel());
            self.noise = self.noise.saturating_add(op.noise() as u32);
            if self.fuel_used > FUEL_LIMIT {
                return Err(VmError::FuelExhausted {
                    fuel_used: self.fuel_used,
                });
            }
            match op {
                Op::LoadConst { dst, const_idx } => {
                    let value = program
                        .consts
                        .get(*const_idx)
                        .ok_or(VmError::BadConst { idx: *const_idx })?
                        .clone();
                    *self.reg_mut(*dst)? = value;
                    pc += 1;
                }
                Op::Move { dst, src } => {
                    let value = self.reg(*src)?.clone();
                    *self.reg_mut(*dst)? = value;
                    pc += 1;
                }
                Op::Add { dst, a, b } => {
                    let (x, y) = self.int_pair(*a, *b)?;
                    *self.reg_mut(*dst)? = Value::Int(x.wrapping_add(y));
                    pc += 1;
                }
                Op::Sub { dst, a, b } => {
                    let (x, y) = self.int_pair(*a, *b)?;
                    *self.reg_mut(*dst)? = Value::Int(x.wrapping_sub(y));
                    pc += 1;
                }
                Op::Mul { dst, a, b } => {
                    let (x, y) = self.int_pair(*a, *b)?;
                    *self.reg_mut(*dst)? = Value::Int(x.wrapping_mul(y));
                    pc += 1;
                }
                Op::Div { dst, a, b } => {
                    let (x, y) = self.int_pair(*a, *b)?;
                    if y == 0 {
                        return Err(VmError::DivByZero);
                    }
                    // Wrapping, like Add/Sub/Mul: i64::MIN / -1 would
                    // otherwise panic in a debug build.
                    *self.reg_mut(*dst)? = Value::Int(x.wrapping_div(y));
                    pc += 1;
                }
                Op::Mod { dst, a, b } => {
                    let (x, y) = self.int_pair(*a, *b)?;
                    if y == 0 {
                        return Err(VmError::DivByZero);
                    }
                    *self.reg_mut(*dst)? = Value::Int(x.wrapping_rem(y));
                    pc += 1;
                }
                Op::Eq { dst, a, b } => {
                    let eq = self.reg(*a)? == self.reg(*b)?;
                    *self.reg_mut(*dst)? = Value::Bool(eq);
                    pc += 1;
                }
                Op::Lt { dst, a, b } => {
                    let lt = self.compare(*a, *b, std::cmp::Ordering::Less)?;
                    *self.reg_mut(*dst)? = Value::Bool(lt);
                    pc += 1;
                }
                Op::Gt { dst, a, b } => {
                    let gt = self.compare(*a, *b, std::cmp::Ordering::Greater)?;
                    *self.reg_mut(*dst)? = Value::Bool(gt);
                    pc += 1;
                }
                Op::Jump { target } => {
                    self.check_jump(program, *target)?;
                    pc = *target;
                }
                Op::JumpIf { cond, target } => {
                    let take = self.condition(*cond)?;
                    if take {
                        self.check_jump(program, *target)?;
                        pc = *target;
                    } else {
                        pc += 1;
                    }
                }
                Op::JumpIfNot { cond, target } => {
                    let take = self.condition(*cond)?;
                    if !take {
                        self.check_jump(program, *target)?;
                        pc = *target;
                    } else {
                        pc += 1;
                    }
                }
                Op::Call { dst, builtin, args } => {
                    let mut values = Vec::with_capacity(args.len());
                    for &r in args {
                        values.push(self.reg(r)?.clone());
                    }
                    let out = host.call(*builtin, &values).map_err(|why| {
                        VmError::BuiltinFailed {
                            builtin: builtin.name(),
                            why,
                        }
                    })?;
                    *self.reg_mut(*dst)? = out;
                    pc += 1;
                }
                Op::Check { reg, kind } => {
                    let value = self.reg(*reg)?;
                    if !kind.matches(value) {
                        return Err(VmError::TypeError {
                            expected: kind.name(),
                            got: value.kind(),
                        });
                    }
                    pc += 1;
                }
                Op::Push { src } => {
                    let value = self.reg(*src)?.clone();
                    self.stack.push(value);
                    pc += 1;
                }
                Op::Pop { dst } => {
                    let value = self.stack.pop().ok_or(VmError::StackUnderflow)?;
                    *self.reg_mut(*dst)? = value;
                    pc += 1;
                }
                Op::Return { src } => {
                    let value = self.reg(*src)?.clone();
                    return Ok(RunOutcome {
                        value,
                        fuel_used: self.fuel_used,
                        noise: self.noise,
                    });
                }
            }
        }
        // Ran off the end without a Return: the program's result is
        // whatever is in r0.
        let value = self.reg(0)?.clone();
        Ok(RunOutcome {
            value,
            fuel_used: self.fuel_used,
            noise: self.noise,
        })
    }

    fn reg(&self, idx: usize) -> Result<&Value, VmError> {
        self.regs.get(idx).ok_or(VmError::BadRegister { reg: idx })
    }

    fn reg_mut(&mut self, idx: usize) -> Result<&mut Value, VmError> {
        self.regs.get_mut(idx).ok_or(VmError::BadRegister { reg: idx })
    }

    fn check_jump(&self, program: &Program, target: usize) -> Result<(), VmError> {
        if target > program.instrs.len() {
            return Err(VmError::BadJump { target });
        }
        Ok(())
    }

    fn condition(&self, reg: usize) -> Result<bool, VmError> {
        match self.reg(reg)? {
            Value::Bool(b) => Ok(*b),
            other => Err(VmError::NotACondition { got: other.kind() }),
        }
    }

    fn int_pair(&self, a: usize, b: usize) -> Result<(i64, i64), VmError> {
        let x = match self.reg(a)? {
            Value::Int(n) => *n,
            other => {
                return Err(VmError::TypeError {
                    expected: "a number",
                    got: other.kind(),
                })
            }
        };
        let y = match self.reg(b)? {
            Value::Int(n) => *n,
            other => {
                return Err(VmError::TypeError {
                    expected: "a number",
                    got: other.kind(),
                })
            }
        };
        Ok((x, y))
    }

    fn compare(&self, a: usize, b: usize, want: std::cmp::Ordering) -> Result<bool, VmError> {
        let ord = match (self.reg(a)?, self.reg(b)?) {
            (Value::Int(x), Value::Int(y)) => x.cmp(y),
            (Value::Str(x), Value::Str(y)) => x.cmp(y),
            (x, y) => {
                return Err(VmError::TypeError {
                    expected: "two numbers or two strings to compare",
                    got: if x.kind() == y.kind() {
                        x.kind()
                    } else {
                        "two different kinds of value"
                    },
                })
            }
        };
        Ok(ord == want)
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoHost;
    impl Host for NoHost {
        fn call(&mut self, _builtin: Builtin, _args: &[Value]) -> Result<Value, String> {
            Err("no host in this test".to_string())
        }
    }

    fn prog(instrs: Vec<Op>, consts: Vec<Value>) -> Program {
        Program { instrs, consts }
    }

    fn run_ok(program: &Program) -> RunOutcome {
        let mut vm = Vm::new();
        let mut host = NoHost;
        vm.run(program, &mut host).expect("program should run")
    }

    #[test]
    fn load_and_return_a_constant() {
        let p = prog(
            vec![
                Op::LoadConst {
                    dst: 0,
                    const_idx: 0,
                },
                Op::Return { src: 0 },
            ],
            vec![Value::Int(42)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(42));
        // LoadConst (1) + Return (1).
        assert_eq!(out.fuel_used, 2);
        assert_eq!(out.noise, 2);
    }

    #[test]
    fn arithmetic_adds_and_multiplies() {
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::Add { dst: 2, a: 0, b: 1 },
                Op::LoadConst { dst: 3, const_idx: 2 },
                Op::Mul { dst: 4, a: 2, b: 3 },
                Op::Return { src: 4 },
            ],
            vec![Value::Int(6), Value::Int(7), Value::Int(2)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(26)); // (6 + 7) * 2
    }

    #[test]
    fn division_by_zero_is_an_error() {
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::Div { dst: 2, a: 0, b: 1 },
                Op::Return { src: 2 },
            ],
            vec![Value::Int(10), Value::Int(0)],
        );
        let mut vm = Vm::new();
        let mut host = NoHost;
        assert_eq!(vm.run(&p, &mut host), Err(VmError::DivByZero));
    }

    #[test]
    fn div_and_mod_wrap_at_the_extreme_instead_of_panicking() {
        // i64::MIN / -1 overflows a plain division and panics in a
        // debug build; the VM wraps like its other arithmetic.
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::Div { dst: 2, a: 0, b: 1 },
                Op::Mod { dst: 3, a: 0, b: 1 },
                Op::Return { src: 2 },
            ],
            vec![Value::Int(i64::MIN), Value::Int(-1)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(i64::MIN));
        // The remainder lands in r3.
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::Mod { dst: 2, a: 0, b: 1 },
                Op::Return { src: 2 },
            ],
            vec![Value::Int(i64::MIN), Value::Int(-1)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(0));
    }

    #[test]
    fn a_loop_sums_one_to_five() {
        // r0 = total, r1 = i, r2 = limit, r3 = 1, r4 = cond.
        // 0: total = 0; 1: i = 1; 2: limit = 6; 3: one = 1
        // 4: cond = i < limit; 5: jump-if-not cond -> 9
        // 6: total = total + i; 7: i = i + one; 8: jump 4
        // 9: return total
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::LoadConst { dst: 2, const_idx: 2 },
                Op::LoadConst { dst: 3, const_idx: 1 },
                Op::Lt { dst: 4, a: 1, b: 2 },
                Op::JumpIfNot { cond: 4, target: 9 },
                Op::Add { dst: 0, a: 0, b: 1 },
                Op::Add { dst: 1, a: 1, b: 3 },
                Op::Jump { target: 4 },
                Op::Return { src: 0 },
            ],
            vec![Value::Int(0), Value::Int(1), Value::Int(6)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(15));
    }

    #[test]
    fn an_endless_loop_hits_the_fuel_cap() {
        let p = prog(vec![Op::Jump { target: 0 }], vec![]);
        let mut vm = Vm::new();
        let mut host = NoHost;
        let err = vm.run(&p, &mut host).expect_err("should run out of fuel");
        assert!(matches!(err, VmError::FuelExhausted { .. }));
    }

    #[test]
    fn fuel_is_the_sum_of_per_instruction_costs() {
        // LoadConst(1) + Call(10) + Return(1) = 12, with a host that
        // answers the call.
        struct EchoHost;
        impl Host for EchoHost {
            fn call(&mut self, _b: Builtin, args: &[Value]) -> Result<Value, String> {
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
        }
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::Call {
                    dst: 1,
                    builtin: Builtin::Count,
                    args: vec![0],
                },
                Op::Return { src: 1 },
            ],
            vec![Value::Int(7)],
        );
        let mut vm = Vm::new();
        let mut host = EchoHost;
        let out = vm.run(&p, &mut host).expect("runs");
        assert_eq!(out.value, Value::Int(7));
        assert_eq!(out.fuel_used, 12);
        // Noise: LoadConst 1 + Call 3 + Return 1 = 5.
        assert_eq!(out.noise, 5);
    }

    #[test]
    fn same_program_twice_is_identical() {
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::LoadConst { dst: 1, const_idx: 1 },
                Op::Mul { dst: 2, a: 0, b: 1 },
                Op::Return { src: 2 },
            ],
            vec![Value::Int(9), Value::Int(9)],
        );
        let first = run_ok(&p);
        let second = run_ok(&p);
        assert_eq!(first, second);
    }

    #[test]
    fn check_rejects_the_wrong_kind() {
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::Check { reg: 0, kind: Kind::List },
                Op::Return { src: 0 },
            ],
            vec![Value::Int(1)],
        );
        let mut vm = Vm::new();
        let mut host = NoHost;
        let err = vm.run(&p, &mut host).expect_err("check should fail");
        assert_eq!(
            err,
            VmError::TypeError {
                expected: "a list",
                got: "a number"
            }
        );
    }

    #[test]
    fn push_and_pop_round_trip_a_value() {
        let p = prog(
            vec![
                Op::LoadConst { dst: 0, const_idx: 0 },
                Op::Push { src: 0 },
                Op::Pop { dst: 1 },
                Op::Return { src: 1 },
            ],
            vec![Value::Str("hello".to_string())],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Str("hello".to_string()));
    }

    #[test]
    fn jumping_past_the_end_is_an_error() {
        let p = prog(vec![Op::Jump { target: 99 }], vec![]);
        let mut vm = Vm::new();
        let mut host = NoHost;
        assert_eq!(
            vm.run(&p, &mut host),
            Err(VmError::BadJump { target: 99 })
        );
    }

    #[test]
    fn a_program_without_return_yields_r0() {
        let p = prog(
            vec![Op::LoadConst { dst: 0, const_idx: 0 }],
            vec![Value::Int(5)],
        );
        let out = run_ok(&p);
        assert_eq!(out.value, Value::Int(5));
    }
}
