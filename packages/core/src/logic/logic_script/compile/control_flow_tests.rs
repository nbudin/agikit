//! Compiles small programs and checks that the resulting bytecode behaves like the source.

use crate::{
    logic::{
        LogicConditionClause, LogicInstruction, LogicTest,
        logic_script::compile::compile::compile_logic_script,
    },
    test_data::uriquest,
};

/// How many set() calls of a (possibly endless) run get compared
const TRACE_LENGTH: usize = 12;
const STEP_LIMIT: usize = 500;

#[derive(Debug)]
enum Statement {
    Set(u8),
    Return,
    Goto(usize),
    Label(usize),
    If(u8, Vec<Statement>, Vec<Statement>),
}

fn source(statements: &[Statement]) -> String {
    statements
        .iter()
        .map(|statement| match statement {
            Statement::Set(n) => format!("set(f{n});\n"),
            Statement::Return => "return();\n".to_string(),
            Statement::Goto(label) => format!("goto(L{label});\n"),
            Statement::Label(label) => format!("L{label}:\n"),
            Statement::If(flag, then, otherwise) if otherwise.is_empty() => {
                format!("if (f{flag}) {{\n{}}}\n", source(then))
            }
            Statement::If(flag, then, otherwise) => format!(
                "if (f{flag}) {{\n{}}} else {{\n{}}}\n",
                source(then),
                source(otherwise)
            ),
        })
        .collect()
}

/// The reference implementation: a flat list of operations with jumps between them
enum Op {
    Set(u8),
    Return,
    JumpToLabel(usize),
    Jump(usize),
    JumpUnless(u8, usize),
}

fn flatten(statements: &[Statement], ops: &mut Vec<Op>, labels: &mut [usize]) {
    for statement in statements {
        match statement {
            Statement::Set(n) => ops.push(Op::Set(*n)),
            Statement::Return => ops.push(Op::Return),
            Statement::Goto(label) => ops.push(Op::JumpToLabel(*label)),
            Statement::Label(label) => labels[*label] = ops.len(),
            Statement::If(flag, then, otherwise) => {
                let condition = ops.len();
                ops.push(Op::Return);
                flatten(then, ops, labels);
                let end_of_then = ops.len();
                ops.push(Op::Return);
                ops[condition] = Op::JumpUnless(*flag, ops.len());
                flatten(otherwise, ops, labels);
                ops[end_of_then] = Op::Jump(ops.len());
            }
        }
    }
}

fn flag_is_set(flags: u8, number: u8) -> bool {
    flags & (1 << (number - 1)) != 0
}

fn run_reference(ops: &[Op], labels: &[usize], flags: u8) -> Vec<u8> {
    let (mut position, mut trace) = (0, vec![]);
    for _ in 0..STEP_LIMIT {
        match ops.get(position) {
            None | Some(Op::Return) => break,
            Some(Op::Set(n)) => {
                trace.push(*n);
                position += 1;
            }
            Some(Op::JumpToLabel(label)) => position = labels[*label],
            Some(Op::Jump(target)) => position = *target,
            Some(Op::JumpUnless(flag, target)) => {
                position = if flag_is_set(flags, *flag) {
                    position + 1
                } else {
                    *target
                }
            }
        }
    }
    trace.truncate(TRACE_LENGTH);
    trace
}

fn run_compiled(instructions: &[LogicInstruction], flags: u8) -> Vec<u8> {
    let position_of = |address| {
        instructions
            .iter()
            .position(|instruction| instruction.address() == address)
            .expect("jump to a missing address")
    };
    let passes = |test: &LogicTest| flag_is_set(flags, test.args[0] as u8) != test.negate;

    let (mut position, mut trace) = (0, vec![]);
    for _ in 0..STEP_LIMIT {
        match instructions.get(position) {
            None => break,
            Some(LogicInstruction::Command(command)) => {
                if command.agi_command.name == "return" {
                    break;
                }
                trace.push(command.args[0]);
                position += 1;
            }
            Some(LogicInstruction::Goto(goto)) => position = position_of(goto.jump_address),
            Some(LogicInstruction::Condition(condition)) => {
                let is_true = condition.clauses.iter().all(|clause| match clause {
                    LogicConditionClause::Test(test) => passes(test),
                    LogicConditionClause::Or(or) => or.or_tests.iter().any(passes),
                });
                position = if is_true {
                    position + 1
                } else {
                    position_of(condition.skip_address)
                };
            }
        }
    }
    trace.truncate(TRACE_LENGTH);
    trace
}

fn check(statements: &[Statement], label_count: usize) -> Result<(), String> {
    let code = source(statements);
    let (mut ops, mut labels) = (vec![], vec![0; label_count]);
    flatten(statements, &mut ops, &mut labels);

    let game = uriquest();
    let (program, _diagnostics) = compile_logic_script(
        &code,
        "test.agilogic",
        &game.decode_word_list().unwrap(),
        &game.decode_object_list().unwrap(),
        &game.config.agi_version,
        &game,
    )
    .map_err(|error| format!("{error}\n{code}"))?;

    for flags in 0..8 {
        let expected = run_reference(&ops, &labels, flags);
        let actual = run_compiled(&program.instructions, flags);
        if expected != actual {
            return Err(format!(
                "flags {flags:03b}: expected {expected:?}, got {actual:?}\n{code}"
            ));
        }
    }

    Ok(())
}

use Statement::{Goto, If, Label, Return, Set};

#[test]
fn continues_after_an_if() {
    let program = [If(1, vec![Set(10)], vec![]), Set(20), Return];
    check(&program, 0).unwrap();
}

#[test]
fn continues_after_nested_ifs() {
    let inner = If(2, vec![Set(10)], vec![]);
    let program = [If(1, vec![inner], vec![]), Set(20), Return];
    check(&program, 0).unwrap();
}

#[test]
fn continues_after_if_else() {
    let program = [If(1, vec![Set(10)], vec![Set(11)]), Set(20), Return];
    check(&program, 0).unwrap();
}

#[test]
fn jumps_forward_out_of_an_if() {
    let program = [
        If(1, vec![Goto(0)], vec![]),
        Set(10),
        Label(0),
        Set(20),
        Return,
    ];
    check(&program, 1).unwrap();
}

#[test]
fn waits_in_a_loop() {
    let program = [Label(0), If(2, vec![Goto(0)], vec![]), Set(20), Return];
    check(&program, 1).unwrap();
}

/// A small deterministic generator, so that failures can be reproduced
struct Generator {
    state: u64,
    label_count: usize,
    next_set: u8,
}

impl Generator {
    fn below(&mut self, limit: u64) -> u64 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state >> 33) % limit
    }

    fn block(&mut self, depth: usize) -> Vec<Statement> {
        let length = 1 + self.below(3);
        let mut statements = vec![];
        for _ in 0..length {
            if self.below(5) == 0 {
                statements.push(Label(self.label_count));
                self.label_count += 1;
            }
            statements.push(match self.below(10) {
                0 => Return,
                // the label number is chosen once all labels exist
                1 => Goto(usize::MAX),
                2..=4 if depth < 2 => {
                    let flag = 1 + self.below(3) as u8;
                    let then = self.block(depth + 1);
                    let otherwise = if self.below(2) == 0 {
                        self.block(depth + 1)
                    } else {
                        vec![]
                    };
                    If(flag, then, otherwise)
                }
                _ => {
                    self.next_set += 1;
                    Set(self.next_set)
                }
            });
        }
        statements
    }

    fn resolve_gotos(&mut self, statements: &mut [Statement]) {
        for statement in statements {
            match statement {
                Goto(_) if self.label_count == 0 => *statement = Return,
                Goto(label) => *label = self.below(self.label_count as u64) as usize,
                If(_, then, otherwise) => {
                    self.resolve_gotos(then);
                    self.resolve_gotos(otherwise);
                }
                _ => {}
            }
        }
    }
}

#[test]
fn random_programs_behave_like_their_source() {
    let mut failures = vec![];
    for seed in 0..2000 {
        let mut generator = Generator {
            state: seed,
            label_count: 0,
            next_set: 9,
        };
        let mut program = generator.block(0);
        program.push(Return);
        generator.resolve_gotos(&mut program);

        let result = std::panic::catch_unwind(|| check(&program, generator.label_count))
            .unwrap_or_else(|_| Err(format!("panicked\n{}", source(&program))));
        if let Err(failure) = result {
            failures.push(failure);
        }
    }

    failures.sort_by_key(String::len);
    assert!(
        failures.is_empty(),
        "{} programs failed, kinds:\n{:#?}",
        failures.len(),
        failures
            .iter()
            .map(|f| f
                .lines()
                .next()
                .unwrap()
                .split(": expected")
                .next()
                .unwrap()
                .split(" for ")
                .next()
                .unwrap()
                .to_string())
            .fold(std::collections::BTreeMap::new(), |mut m, k| {
                *m.entry(k).or_insert(0) += 1;
                m
            })
    );
}
