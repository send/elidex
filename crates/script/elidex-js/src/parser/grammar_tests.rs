//! A table over the grammar of ECMA-262 §12 to §16: forms that must be accepted and,
//! near them, forms its grammar or early errors reject. The script rows have no Use
//! Strict Directive: "invalid" is what the VM refuses in all code.
//!
//! The test pins today's behaviour in full. A row that behaves wrongly is listed again in
//! [`defects::KNOWN_DEFECTS`] with what happens today; fixing it makes the test fail until the
//! entry is removed.
//!
//! Limits of the table:
//!
//! - It covers §12 (lexical grammar), §13 (expressions), §14 (statements and declarations),
//!   §15 (functions and classes) and §16 (scripts and modules).
//! - The rows were written by hand from a walk over those sections. No tool matches rows to
//!   productions or early errors, so a missing row is possible. The lexical productions are
//!   covered through whole tokens, not one by one.
//! - Left out: the regular expression pattern grammar of §22.2 (only a few early errors of a
//!   literal have rows), Annex B and sloppy mode.
//! - A script row goes through `compile_script`. There is no module compiler entry point, so a
//!   module row goes through the parser and scope analysis only.
//! - Nothing is run: a form that is accepted here can still fail or misbehave at run time.

mod defects;
mod expressions;
mod extra;
mod functions;
mod lexical;
mod modules;
mod statements;

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::compiler::compile_script;
use crate::vm::CompileOptions;
use crate::{analyze_scopes, parse_module, parse_script};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Goal {
    Script,
    Module,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Accepted,
    ParseError,
    CompileError,
}

struct Group {
    section: &'static str,
    goal: Goal,
    valid: bool,
    sources: &'static [&'static str],
}

type Defect = (Goal, &'static str, Outcome);

const fn valid(section: &'static str, goal: Goal, sources: &'static [&'static str]) -> Group {
    Group {
        section,
        goal,
        valid: true,
        sources,
    }
}

const fn invalid(section: &'static str, goal: Goal, sources: &'static [&'static str]) -> Group {
    Group {
        section,
        goal,
        valid: false,
        sources,
    }
}

fn outcome(goal: Goal, source: &str) -> Outcome {
    match goal {
        Goal::Script => {
            if !parse_script(source).errors.is_empty() {
                Outcome::ParseError
            } else if compile_script(source, CompileOptions::not_installed()).is_err() {
                Outcome::CompileError
            } else {
                Outcome::Accepted
            }
        }
        Goal::Module => {
            let output = parse_module(source);
            if !output.errors.is_empty() {
                Outcome::ParseError
            } else if !analyze_scopes(&output.program).errors.is_empty() {
                Outcome::CompileError
            } else {
                Outcome::Accepted
            }
        }
    }
}

#[test]
fn grammar_table() {
    let mut defects: HashMap<(Goal, &str), Outcome> = HashMap::new();
    for &(goal, source, today) in defects::KNOWN_DEFECTS {
        assert!(
            defects.insert((goal, source), today).is_none(),
            "listed twice: {source:?}"
        );
    }

    let groups = [
        lexical::ROWS,
        expressions::ROWS,
        statements::ROWS,
        functions::ROWS,
        modules::ROWS,
        extra::ROWS,
    ];
    let mut failures = String::new();
    let mut index = 0;
    for group in groups.into_iter().flatten() {
        for &source in group.sources {
            let actual = outcome(group.goal, source);
            let right = (actual == Outcome::Accepted) == group.valid;
            let problem = match defects.remove(&(group.goal, source)) {
                None if right => None,
                None => Some("behaves wrongly and is not listed"),
                Some(_) if right => Some("now behaves: remove it from KNOWN_DEFECTS"),
                Some(today) if today == actual => None,
                Some(_) => Some("is still wrong, but differently"),
            };
            if let Some(problem) = problem {
                let kind = if group.valid { "valid" } else { "invalid" };
                // `@@<row> <outcome>` identifies the row to a script reading the log.
                let _ = writeln!(
                    failures,
                    "@@{index} {actual:?} §{} {kind} {:?} {source:?} {problem}",
                    group.section, group.goal
                );
            }
            index += 1;
        }
    }
    for (goal, source) in defects.keys() {
        let _ = writeln!(failures, "listed defect without a row: {goal:?} {source:?}");
    }
    assert!(failures.is_empty(), "{index} rows:\n{failures}");
}
