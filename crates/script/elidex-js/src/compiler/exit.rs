//! Compile abrupt exits in lexical nesting order (ECMA-262 §14.7, §14.13, §14.15).
use crate::arena::NodeId;
use crate::ast::{Program, Stmt};
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::stmt::compile_finalizer;
use super::{CompileError, CompileErrorKind};

pub(super) enum Iteration {
    Plain,
    Enumerate,
    Iterate(u16),
    AsyncIterate(u16),
}

pub(super) enum Region {
    Label(Atom, Vec<u32>),
    Loop {
        kind: Iteration,
        breaks: Vec<u32>,
        continues: Vec<u32>,
    },
    Switch(Vec<u32>),
    Handler,
    Finalizer(NodeId<Stmt>),
    /// Operands beneath a finalizer that a jump overriding its completion must discard.
    Residue(usize),
}

impl FunctionCompiler {
    pub(super) fn enter_loop(&mut self, kind: Iteration) {
        self.regions.push(Region::Loop {
            kind,
            breaks: Vec::new(),
            continues: Vec::new(),
        });
    }

    pub(super) fn patch_continues(&mut self, target: u32) {
        let Some(Region::Loop { continues, .. }) = self.regions.last_mut() else {
            unreachable!("continue target outside loop");
        };
        for pos in std::mem::take(continues) {
            self.patch_jump_to(pos, target);
        }
    }

    pub(super) fn finish_target(&mut self) {
        let breaks = match self.regions.pop() {
            Some(Region::Loop {
                breaks, continues, ..
            }) => {
                debug_assert!(continues.is_empty());
                breaks
            }
            Some(Region::Label(_, breaks) | Region::Switch(breaks)) => breaks,
            _ => unreachable!("expected jump target"),
        };
        for pos in breaks {
            self.patch_jump(pos);
        }
    }

    fn target(
        &self,
        prog: &Program,
        label: Option<Atom>,
        continuing: bool,
    ) -> Result<usize, CompileError> {
        let syntax = |message| CompileError {
            kind: CompileErrorKind::Syntax,
            message,
        };
        if let Some(name) = label {
            let index = self
                .regions
                .iter()
                .rposition(|r| matches!(r, Region::Label(l, _) if *l == name))
                .ok_or_else(|| {
                    syntax(format!(
                        "undefined label '{}'",
                        prog.interner.get_utf8(name)
                    ))
                })?;
            if !continuing {
                return Ok(index);
            }
            // Only a chain of labels may separate the named label from its loop.
            let mut i = index + 1;
            while matches!(self.regions.get(i), Some(Region::Label(..))) {
                i += 1;
            }
            if matches!(self.regions.get(i), Some(Region::Loop { .. })) {
                return Ok(i);
            }
            return Err(syntax(format!(
                "label '{}' is not associated with a loop",
                prog.interner.get_utf8(name)
            )));
        }
        self.regions
            .iter()
            .rposition(|r| {
                matches!(r, Region::Loop { .. }) || (!continuing && matches!(r, Region::Switch(_)))
            })
            .ok_or_else(|| syntax("jump outside loop or switch".to_owned()))
    }

    pub(super) fn emit_exit_jump(
        &mut self,
        prog: &Program,
        analysis: &ScopeAnalysis,
        scopes: &mut [FunctionScope],
        label: Option<Atom>,
        continuing: bool,
    ) -> Result<(), CompileError> {
        let target = self.target(prog, label, continuing)?;
        // A continue retains its loop. Break lands beyond normal loop cleanup.
        self.leave_regions(
            prog,
            analysis,
            scopes,
            target + usize::from(continuing),
            false,
        )?;
        let pos = self.emit_jump(Op::Jump);
        match &mut self.regions[target] {
            Region::Loop { continues, .. } if continuing => continues.push(pos),
            Region::Loop { breaks, .. } | Region::Switch(breaks) | Region::Label(_, breaks) => {
                breaks.push(pos);
            }
            _ => unreachable!("resolved jump target"),
        }
        Ok(())
    }

    /// Removed regions are invisible to jumps in a finalizer. Keep any new patches
    /// those jumps add to the outer regions when restoring the removed suffix.
    pub(super) fn leave_regions(
        &mut self,
        prog: &Program,
        analysis: &ScopeAnalysis,
        scopes: &mut [FunctionScope],
        keep: usize,
        returning: bool,
    ) -> Result<(), CompileError> {
        let mut exited = Vec::new();
        let mut residue = usize::from(returning);
        let mut result = Ok(());
        while self.regions.len() > keep {
            let region = self.regions.pop().unwrap();
            let operands = match &region {
                Region::Handler => {
                    self.emit(Op::PopExceptionHandler);
                    0
                }
                Region::Loop {
                    kind: Iteration::Iterate(slot),
                    ..
                } => {
                    // §14.7.5.7: a throwing close cannot reenter this loop's handler.
                    self.emit(Op::PopExceptionHandler);
                    self.emit_u16(Op::GetLocal, *slot);
                    self.emit(Op::IteratorClose);
                    1
                }
                Region::Loop {
                    kind: Iteration::AsyncIterate(slot),
                    ..
                } => {
                    self.emit(Op::PopExceptionHandler);
                    super::stmt_loop::emit_async_close(self, *slot);
                    0
                }
                Region::Loop {
                    kind: Iteration::Enumerate,
                    ..
                } => 1,
                Region::Residue(n) => *n,
                Region::Finalizer(id) => {
                    let depth = self.regions.len();
                    if returning {
                        self.regions.push(Region::Residue(residue));
                    }
                    result = compile_finalizer(self, prog, analysis, scopes, *id);
                    // A failed compilation can also leave nested regions open.
                    self.regions.truncate(depth);
                    0
                }
                Region::Loop {
                    kind: Iteration::Plain,
                    ..
                }
                | Region::Switch(_)
                | Region::Label(..) => 0,
            };
            exited.push(region);
            if result.is_err() {
                break;
            }
            if returning {
                // Return discards the frame. Preserve the value above these operands.
                residue += operands;
            } else {
                for _ in 0..operands {
                    self.emit(Op::Pop);
                }
            }
        }
        self.regions.extend(exited.into_iter().rev());
        result
    }
}
