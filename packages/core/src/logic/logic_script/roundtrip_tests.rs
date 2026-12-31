//! Checks that a compiled script still does the same thing after being decompiled and compiled
//! again.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::{
    agi_version::AGIVersion,
    logic::{
        LogicConditionClause, LogicInstruction, LogicProgram, LogicTest,
        logic_script::{
            codegen::{
                context::LogicScriptCodeGenerationContext,
                program_generator::LogicScriptProgramGenerator,
            },
            compile::compile::compile_logic_script,
        },
    },
    object_list::ObjectList,
    word_list::WordList,
};

fn compile(source: &str) -> LogicProgram {
    let object_list = ObjectList {
        objects: vec![],
        max_animated_objects: 0,
    };
    compile_logic_script(
        source,
        "0.agilogic",
        &WordList::default(),
        &object_list,
        &AGIVersion::default_v2(),
        &PathBuf::new(),
    )
    .unwrap_or_else(|error| panic!("Failed to compile: {error}\n{source}"))
    .0
}

fn decompile(program: &LogicProgram) -> String {
    let word_list = WordList::default();
    let context = LogicScriptCodeGenerationContext::try_from_program(program, &word_list)
        .expect("Failed to create code generation context");

    LogicScriptProgramGenerator::new(&context)
        .generate_logic_script(&program.messages)
        .expect("Failed to decompile")
}

fn describe_test(test: &LogicTest) -> String {
    let negation = if test.negate { "!" } else { "" };
    format!("{negation}{}{:?}", test.test_command.name, test.args)
}

fn describe_clause(clause: &LogicConditionClause) -> String {
    match clause {
        LogicConditionClause::Test(test) => describe_test(test),
        LogicConditionClause::Or(or) => or
            .or_tests
            .iter()
            .map(describe_test)
            .collect::<Vec<_>>()
            .join(" || "),
    }
}

/// Walks both programs together, following jumps, and checks that they run the same commands and
/// make the same tests whichever way each condition goes.
fn assert_equivalent(expected: &LogicProgram, actual: &LogicProgram, script: &str) {
    let indexes = |program: &LogicProgram| {
        program
            .instructions
            .iter()
            .enumerate()
            .map(|(index, instruction)| (instruction.address(), index))
            .collect::<HashMap<_, _>>()
    };
    let (expected_indexes, actual_indexes) = (indexes(expected), indexes(actual));
    let follow_jumps = |program: &LogicProgram, indexes: &HashMap<u16, usize>, mut index| {
        let mut visited = HashSet::new();
        while let Some(LogicInstruction::Goto(goto)) = program.instructions.get(index)
            && visited.insert(index)
        {
            index = indexes[&goto.jump_address];
        }
        index
    };

    let mut pending = vec![(0, 0)];
    let mut seen = HashSet::new();
    while let Some((left, right)) = pending.pop() {
        let left = follow_jumps(expected, &expected_indexes, left);
        let right = follow_jumps(actual, &actual_indexes, right);
        if !seen.insert((left, right)) {
            continue;
        }

        match (&expected.instructions[left], &actual.instructions[right]) {
            (LogicInstruction::Command(a), LogicInstruction::Command(b)) => {
                assert_eq!(
                    (&a.agi_command.name, &a.args),
                    (&b.agi_command.name, &b.args),
                    "\n{script}"
                );
                if a.agi_command.name != "return" {
                    pending.push((left + 1, right + 1));
                }
            }
            (LogicInstruction::Condition(a), LogicInstruction::Condition(b)) => {
                assert_eq!(
                    a.clauses.iter().map(describe_clause).collect::<Vec<_>>(),
                    b.clauses.iter().map(describe_clause).collect::<Vec<_>>(),
                    "\n{script}"
                );
                pending.push((left + 1, right + 1));
                pending.push((
                    expected_indexes[&a.skip_address],
                    actual_indexes[&b.skip_address],
                ));
            }
            (a, b) => panic!("Programs diverge: {a:?} became {b:?}\n{script}"),
        }
    }
}

fn assert_round_trip(source: &str) {
    let original = compile(source);
    let script = decompile(&original);
    assert_equivalent(&original, &compile(&script), &script);
}

/// One branch leaves early while the other carries on to what follows the outer if
#[test]
fn keeps_a_jump_out_of_one_branch_of_a_nested_if() {
    assert_round_trip(
        "if (f1) {
           if (f2) {
             if (v1 < 8) { v2++; goto(End); } else { v3++; }
           } else {
             reset(f4);
           }
         }
         if (f5) { v4++; }
         End:
         return();",
    );
}

/// The jump past a long else clause must not move what it jumps to into that clause
#[test]
fn keeps_the_end_of_a_script_outside_a_preceding_else_clause() {
    assert_round_trip(
        "if (f1) {
           if (f2) { v1++; goto(End); } else { v2++; }
         }
         if (f3) { new.room(1); }
         if (!f4) {
           goto(End);
         } else {
           if (f5) { v3++; }
           if (f6) {
             if (f7) { v4++; } else { v5++; }
           }
         }
         End:
         call(1);
         return();",
    );
}

/// An else clause that only skips to what follows anyway leaves nothing behind it to skip
#[test]
fn keeps_code_after_nested_ifs_that_both_skip_to_it() {
    assert_round_trip(
        "if (f1) {
           if (f2) { v1++; } else { goto(Next); }
         } else {
           goto(Next);
         }
         Next:
         if (f3) { v2++; }
         if (f4) { v3++; }
         return();",
    );
}

#[test]
fn keeps_both_tests_of_an_or_that_is_not_a_comparison_pair() {
    assert_round_trip("if (v1 < 5 || v2 == 3) { v3++; }\nreturn();");
}

#[test]
fn keeps_the_order_of_tests_in_an_or() {
    assert_round_trip("if (v1 == 5 || v1 > 5) { v3++; }\nreturn();");
}

#[test]
fn reads_back_comparisons_that_include_equality() {
    let script = decompile(&compile(
        "if (v1 >= 5) { v3++; }\nif (v1 <= v2) { v3++; }\nreturn();",
    ));

    assert!(script.contains("v1 >= 5"), "{script}");
    assert!(script.contains("v1 <= v2"), "{script}");
}
