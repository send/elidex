//! Runs every feature-profile row of the workspace: clippy and rustdoc (private
//! items) per (member × feature profile), plus one rustdoc doc row per member.
//!
//! The rows are derived from the declarations in each member's
//! `[package.metadata.elidex.feature-profiles]` (U0
//! `docs/plans/2026-11-per-profile-build-matrix-umbrella.md`; schema and design:
//! `docs/plans/2026-12-per-profile-build-matrix-pr-m1.md`). This binary is their
//! only reader: no workflow or task lists a row. It takes no argument (no subset,
//! no report-only mode); any red line exits 1.
//!
//! Callers: the `feature-profiles` job of `.github/workflows/ci.yml` (the gate,
//! three OS) and `mise run check-profiles` (by hand, the host OS only).

mod decl;
mod metadata;
mod reader;
mod rows;
mod run;

use std::io;
use std::process::{Command, ExitCode, Stdio};

/// The real cargo. Every child gets `--locked` (a row never rewrites
/// `Cargo.lock`); its stderr (and, for the compile columns, stdout) goes to the log.
struct Real;

/// The cargo that started this run (`cargo run` sets `CARGO`), so every row
/// uses the same toolchain; plain `cargo` when started some other way.
fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn captured(mut command: Command, what: &str) -> Result<String, String> {
    let output = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("{what}: could not start cargo: {e}"))?;
    if !output.status.success() {
        return Err(format!("{what}: cargo exited with {}", output.status));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("{what}: stdout is not UTF-8: {e}"))
}

fn passed(command: &mut Command) -> bool {
    match command.status() {
        Ok(status) => status.success(),
        Err(e) => {
            eprintln!("could not start cargo: {e}");
            false
        }
    }
}

impl run::Cargo for Real {
    fn metadata(&mut self) -> Result<String, String> {
        let mut command = cargo();
        command.args([
            "metadata",
            "--color",
            "never",
            "--no-deps",
            "--format-version",
            "1",
            "--locked",
        ]);
        captured(command, "cargo metadata")
    }

    fn tree(&mut self, member: &str, flags: &[String]) -> Result<String, String> {
        let mut command = cargo();
        command
            .args(["tree", "--locked", "-p", member])
            .args(flags)
            .args(reader::TREE_ARGS);
        captured(command, "cargo tree")
    }

    fn clippy(&mut self, member: &str, flags: &[String]) -> bool {
        passed(
            cargo()
                .args(["clippy", "--locked", "-p", member])
                .args(flags)
                .args(["--", "-D", "warnings"]),
        )
    }

    fn rustdoc(&mut self, member: &str, flags: &[String]) -> bool {
        // The one place rustdoc's flags are set: cargo reads
        // CARGO_ENCODED_RUSTDOCFLAGS before RUSTDOCFLAGS and uses only the first
        // source it finds, so the inherited one is removed (Cargo Book §3.6
        // Configuration, build.rustdocflags).
        passed(
            cargo()
                .env("RUSTDOCFLAGS", "-D warnings")
                .env_remove("CARGO_ENCODED_RUSTDOCFLAGS")
                .args([
                    "doc",
                    "--locked",
                    "-p",
                    member,
                    "--no-deps",
                    "--document-private-items",
                ])
                .args(flags),
        )
    }
}

fn main() -> ExitCode {
    if std::env::args_os().len() > 1 {
        eprintln!("elidex-feature-profiles takes no argument: every row runs");
        return ExitCode::FAILURE;
    }
    match run::run(&mut Real, &mut io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("could not write the report: {e}");
            ExitCode::FAILURE
        }
    }
}
