//! The whole run: read the declarations, derive the rows, read each row's resolve,
//! derive the doc rows and de-dup, run the two compile columns, report.
//!
//! Every row runs to the end (no early stop, no skip mode: the binary takes no
//! argument). Nothing red is dropped: a declaration error reports the member's
//! rows red without running them, a failed resolve is a red line of its own, and
//! the closing count checks that every member has at least one row and exactly
//! one doc row.

use std::io::{self, Write};
use std::time::Instant;

use crate::decl::{self, Checked};
use crate::metadata::{self, Member};
use crate::reader::{self, Resolve};
use crate::rows::{self, Row};

/// The cargo invocations the run makes. `Real` in `main.rs`; a fake in the tests.
pub trait Cargo {
    /// `cargo metadata --no-deps --format-version 1 --locked`, its stdout.
    fn metadata(&mut self) -> Result<String, String>;
    /// `cargo tree --locked -p <member> <flags> <reader::TREE_ARGS>`, its stdout.
    fn tree(&mut self, member: &str, flags: &[String]) -> Result<String, String>;
    /// `cargo clippy --locked -p <member> <flags> -- -D warnings`: passed?
    fn clippy(&mut self, member: &str, flags: &[String]) -> bool;
    /// `cargo doc --locked -p <member> --no-deps --document-private-items <flags>`
    /// with `RUSTDOCFLAGS=-D warnings` and no `CARGO_ENCODED_RUSTDOCFLAGS`: passed?
    fn rustdoc(&mut self, member: &str, flags: &[String]) -> bool;
}

/// One derived row with what the run learned about it.
struct Planned {
    row: Row,
    resolve: Result<Resolve, String>,
    /// The earlier row of the same member this one shares its resolve with.
    shared_with: Option<String>,
}

struct Plan<'m> {
    member: &'m Member,
    checked: Checked,
    rows: Vec<Planned>,
    doc: Option<Planned>,
}

impl Plan<'_> {
    fn has_errors(&self) -> bool {
        !self.checked.errors.is_empty()
    }
}

#[derive(Default)]
struct Report {
    lines: Vec<String>,
    red: usize,
}

impl Report {
    fn red(&mut self, column: &str, member: &str, row: &str, note: &str) {
        self.red += 1;
        self.lines
            .push(format!("RED {column} {member} {row} - {note}"));
    }

    fn verdict(&mut self, ok: bool, column: &str, member: &str, row: &str, secs: f64) {
        if !ok {
            self.red += 1;
        }
        let verdict = if ok { "ok" } else { "RED" };
        self.lines
            .push(format!("{verdict} {column} {member} {row} {secs:.1}"));
    }

    fn shared(&mut self, column: &str, member: &str, row: &str, with: &str) {
        self.lines.push(format!(
            "shared {column} {member} {row} - shared-with {member} {with}"
        ));
    }
}

/// Runs everything and writes the report to `out`. Returns whether it is green.
pub fn run(cargo: &mut dyn Cargo, out: &mut dyn Write) -> io::Result<bool> {
    let mut report = Report::default();
    let members = match cargo.metadata().and_then(|json| metadata::parse(&json)) {
        Ok(members) => members,
        Err(e) => {
            report.red("metadata", "-", "-", &e);
            return finish(&report, &[], out);
        }
    };
    let mut plans = plan(cargo, &members);
    execute(cargo, &mut plans, &mut report);
    finish(&report, &plans, out)
}

fn plan<'m>(cargo: &mut dyn Cargo, members: &'m [Member]) -> Vec<Plan<'m>> {
    let mut plans: Vec<Plan> = members
        .iter()
        .map(|member| {
            let checked = match &member.declaration {
                Ok(raw) => decl::check(raw.as_ref(), &member.features),
                Err(e) => Checked {
                    errors: vec![e.clone()],
                    ..Checked::default()
                },
            };
            let rows = rows::member_rows(&checked.declaration)
                .into_iter()
                .map(|row| Planned {
                    row,
                    resolve: Err("not read".to_owned()),
                    shared_with: None,
                })
                .collect();
            Plan {
                member,
                checked,
                rows,
                doc: None,
            }
        })
        .collect();
    // Each row's resolve (a member with a declaration error runs nothing).
    for plan in plans.iter_mut().filter(|p| !p.has_errors()) {
        for planned in &mut plan.rows {
            planned.resolve = read(cargo, plan.member, &planned.row);
        }
    }
    // Doc rows, from every resolve read.
    let docs: Vec<Option<Row>> = plans
        .iter()
        .map(|p| {
            (!p.has_errors()).then(|| {
                let all = plans
                    .iter()
                    .flat_map(|q| q.rows.iter())
                    .filter_map(|r| r.resolve.as_ref().ok());
                rows::doc_row(p.member, &p.checked.declaration, all)
            })
        })
        .collect();
    for (plan, doc) in plans.iter_mut().zip(docs) {
        plan.doc = doc.map(|row| Planned {
            resolve: read(cargo, plan.member, &row),
            row,
            shared_with: None,
        });
    }
    // De-dup within each member: rows in order, then the doc row.
    for plan in &mut plans {
        let mut all: Vec<&mut Planned> = plan.rows.iter_mut().chain(plan.doc.as_mut()).collect();
        for i in 1..all.len() {
            let (earlier, rest) = all.split_at_mut(i);
            let current = &mut *rest[0];
            if let Ok(resolve) = &current.resolve {
                current.shared_with = rows::shared_with(
                    resolve,
                    earlier
                        .iter()
                        .map(|e| (e.row.label.as_str(), e.resolve.as_ref().ok())),
                )
                .map(str::to_owned);
            }
        }
    }
    plans
}

fn read(cargo: &mut dyn Cargo, member: &Member, row: &Row) -> Result<Resolve, String> {
    cargo
        .tree(&member.name, &row.flags)
        .and_then(|stdout| reader::read(&stdout, &member.manifest_dir))
}

fn execute(cargo: &mut dyn Cargo, plans: &mut [Plan], report: &mut Report) {
    for plan in plans.iter() {
        let name = plan.member.name.as_str();
        if plan.has_errors() {
            for error in &plan.checked.errors {
                report.red("declaration", name, "-", error);
            }
            for planned in &plan.rows {
                for column in ["clippy", "rustdoc"] {
                    report.red(
                        column,
                        name,
                        &planned.row.label,
                        "not run: declaration error",
                    );
                }
            }
            report.red("rustdoc", name, rows::DOC, "not run: declaration error");
            continue;
        }
        // Whether a row is the doc row comes from where it sits, not from its
        // label: a declared profile may be named `doc`.
        let rows = plan.rows.iter().map(|p| (p, false));
        for (planned, is_doc) in rows.chain(plan.doc.as_ref().map(|p| (p, true))) {
            let label = planned.row.label.as_str();
            if let Err(e) = &planned.resolve {
                report.red("resolve", name, label, e);
            }
            if let Some(with) = &planned.shared_with {
                if !is_doc {
                    report.shared("clippy", name, label, with);
                }
                report.shared("rustdoc", name, label, with);
                continue;
            }
            if !is_doc {
                progress("clippy", name, &planned.row);
                let start = Instant::now();
                let ok = cargo.clippy(name, &planned.row.flags);
                report.verdict(ok, "clippy", name, label, start.elapsed().as_secs_f64());
            }
            progress("rustdoc", name, &planned.row);
            let start = Instant::now();
            let ok = cargo.rustdoc(name, &planned.row.flags);
            report.verdict(ok, "rustdoc", name, label, start.elapsed().as_secs_f64());
        }
    }
}

fn progress(column: &str, member: &str, row: &Row) {
    eprintln!(
        "==> {column} {member} {} {}",
        row.label,
        row.flags.join(" ")
    );
}

fn finish(report: &Report, plans: &[Plan], out: &mut dyn Write) -> io::Result<bool> {
    let mut red = report.red;
    let mut guarantee = Vec::new();
    if plans.is_empty() && red == 0 {
        guarantee.push("RED members - - - cargo metadata listed no workspace member".to_owned());
    }
    let (mut rows, mut doc_run, mut doc_shared) = (0, 0, 0);
    for plan in plans {
        // The non-empty guarantee (I2): >= 1 row and exactly 1 doc row per member.
        // A member with a declaration error has its doc row reported red above.
        rows += plan.rows.len();
        if plan.rows.is_empty() {
            guarantee.push(format!("RED rows {} - - no row", plan.member.name));
        }
        match &plan.doc {
            Some(doc) if doc.shared_with.is_some() => doc_shared += 1,
            Some(_) => doc_run += 1,
            None if plan.has_errors() => {}
            None => guarantee.push(format!("RED rows {} doc - no doc row", plan.member.name)),
        }
    }
    red += guarantee.len();
    writeln!(out, "== feature-profiles report ==")?;
    for line in report.lines.iter().chain(&guarantee) {
        writeln!(out, "{line}")?;
    }
    writeln!(
        out,
        "rows: {rows} ({} members); doc rows: {doc_run} run, {doc_shared} shared-with a row; red: {red}",
        plans.len()
    )?;
    Ok(red == 0)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// A workspace of fake members: name -> (features JSON, metadata JSON), and
    /// per (member, flags) the `cargo tree` stdout and column verdicts.
    #[derive(Default)]
    struct Fake {
        metadata: String,
        trees: BTreeMap<(String, String), Result<String, String>>,
        red_clippy: Vec<(String, String)>,
        red_rustdoc: Vec<(String, String)>,
        calls: Vec<String>,
    }

    fn flags_key(flags: &[String]) -> String {
        flags.join(" ")
    }

    impl Cargo for Fake {
        fn metadata(&mut self) -> Result<String, String> {
            Ok(self.metadata.clone())
        }
        fn tree(&mut self, member: &str, flags: &[String]) -> Result<String, String> {
            self.calls
                .push(format!("tree {member} {}", flags_key(flags)));
            self.trees
                .get(&(member.to_owned(), flags_key(flags)))
                .cloned()
                .unwrap_or_else(|| Err(format!("no fake tree for {member} {flags:?}")))
        }
        fn clippy(&mut self, member: &str, flags: &[String]) -> bool {
            self.calls
                .push(format!("clippy {member} {}", flags_key(flags)));
            !self
                .red_clippy
                .contains(&(member.to_owned(), flags_key(flags)))
        }
        fn rustdoc(&mut self, member: &str, flags: &[String]) -> bool {
            self.calls
                .push(format!("rustdoc {member} {}", flags_key(flags)));
            !self
                .red_rustdoc
                .contains(&(member.to_owned(), flags_key(flags)))
        }
    }

    fn package(name: &str, features: &str, metadata: &str) -> String {
        format!(
            r#"{{"id":"{name}-id","name":"{name}","manifest_path":"/w/{name}/Cargo.toml","features":{features},"metadata":{metadata}}}"#
        )
    }

    /// Two members: `js` (profiles app / browser, enabling `store/web` in browser)
    /// and `store` (feature `web`, test-only `fixtures`).
    fn workspace(js_metadata: &str) -> Fake {
        let mut fake = Fake {
            metadata: format!(
                r#"{{"packages":[{},{}],"workspace_members":["js-id","store-id"]}}"#,
                package(
                    "js",
                    r#"{"engine":[],"compat":[],"default":[]}"#,
                    js_metadata
                ),
                package(
                    "store",
                    r#"{"web":[],"fixtures":[]}"#,
                    r#"{"elidex":{"feature-profiles":{"test-only":["fixtures"]}}}"#
                ),
            ),
            ..Fake::default()
        };
        let mut tree = |m: &str, f: &str, out: &str| {
            fake.trees
                .insert((m.to_owned(), f.to_owned()), Ok(out.to_owned()));
        };
        tree("js", "", "js v0.1.0 (/w/js)|default|\n");
        tree(
            "js",
            "--no-default-features --features engine",
            "js v0.1.0 (/w/js)|engine|\nstore v0.1.0 (/w/store)||\n",
        );
        tree(
            "js",
            "--no-default-features --features engine,compat",
            "js v0.1.0 (/w/js)|compat,engine|\nstore v0.1.0 (/w/store)|web|\n",
        );
        // js's doc row: same resolve as browser.
        tree(
            "js",
            "--no-default-features --features compat,engine",
            "js v0.1.0 (/w/js)|compat,engine|\nstore v0.1.0 (/w/store)|web|\n",
        );
        tree("store", "", "store v0.1.0 (/w/store)||\n");
        tree(
            "store",
            "--no-default-features --features fixtures,web",
            "store v0.1.0 (/w/store)|fixtures,web|\n",
        );
        fake
    }

    const JS_OK: &str = r#"{"elidex":{"feature-profiles":{"profiles":{"browser":{"features":["engine","compat"]},"app":{"features":["engine"]}}}}}"#;

    fn go(fake: &mut Fake) -> (bool, String) {
        let mut out = Vec::new();
        let green = run(fake, &mut out).unwrap();
        (green, String::from_utf8(out).unwrap())
    }

    fn lines(report: &str) -> Vec<String> {
        // Drop the seconds so the lines compare exactly.
        report
            .lines()
            .map(|l| {
                let mut w: Vec<&str> = l.split(' ').collect();
                if (w[0] == "ok" || w[0] == "RED") && w.len() == 5 {
                    w[4] = "S";
                }
                w.join(" ")
            })
            .collect()
    }

    #[test]
    fn green_run_rows_doc_rows_and_dedup() {
        let mut fake = workspace(JS_OK);
        let (green, report) = go(&mut fake);
        assert!(green, "{report}");
        assert_eq!(
            lines(&report),
            [
                "== feature-profiles report ==",
                "ok clippy js default S",
                "ok rustdoc js default S",
                "ok clippy js app S",
                "ok rustdoc js app S",
                "ok clippy js browser S",
                "ok rustdoc js browser S",
                "shared rustdoc js doc - shared-with js browser",
                "ok clippy store default S",
                "ok rustdoc store default S",
                "ok rustdoc store doc S",
                "rows: 4 (2 members); doc rows: 1 run, 1 shared-with a row; red: 0",
            ]
        );
        // Order: every resolve first, then the columns member by member, clippy
        // before rustdoc; the shared doc row is not run.
        let runs: Vec<&String> = fake
            .calls
            .iter()
            .filter(|c| !c.starts_with("tree"))
            .collect();
        assert_eq!(
            runs,
            [
                "clippy js ",
                "rustdoc js ",
                "clippy js --no-default-features --features engine",
                "rustdoc js --no-default-features --features engine",
                "clippy js --no-default-features --features engine,compat",
                "rustdoc js --no-default-features --features engine,compat",
                "clippy store ",
                "rustdoc store ",
                "rustdoc store --no-default-features --features fixtures,web",
            ]
        );
    }

    #[test]
    fn a_profile_named_doc_still_runs_clippy() {
        let mut fake = workspace(
            r#"{"elidex":{"feature-profiles":{"profiles":{"doc":{"features":["engine"]}}}}}"#,
        );
        // Without `browser`, nothing enables `store/web`: store's doc row is `fixtures` only.
        fake.trees.insert(
            (
                "store".to_owned(),
                "--no-default-features --features fixtures".to_owned(),
            ),
            Ok("store v0.1.0 (/w/store)|fixtures|\n".to_owned()),
        );
        let (green, report) = go(&mut fake);
        assert!(green, "{report}");
        assert!(
            lines(&report).iter().any(|l| l == "ok clippy js doc S"),
            "{report}"
        );
    }

    #[test]
    fn one_red_column_is_exit_red_and_others_still_run() {
        let mut fake = workspace(JS_OK);
        fake.red_clippy.push((
            "js".into(),
            "--no-default-features --features engine".into(),
        ));
        let (green, report) = go(&mut fake);
        assert!(!green);
        let l = lines(&report);
        assert!(l.contains(&"RED clippy js app S".to_owned()), "{report}");
        assert!(l.contains(&"ok rustdoc store doc S".to_owned()), "{report}");
        assert!(report.ends_with("red: 1\n"), "{report}");
    }

    #[test]
    fn declaration_error_reports_the_members_rows_red_and_runs_the_others() {
        let mut fake = workspace(
            r#"{"elidex":{"feature-profiles":{"profiles":{"app":{"features":["engine","nonexistent"]}}}}}"#,
        );
        let (green, report) = go(&mut fake);
        assert!(!green);
        let l = lines(&report);
        for expected in [
            "RED declaration js - - profile `app` `features` names `nonexistent`, not a feature of the member",
            "RED clippy js default - not run: declaration error",
            "RED rustdoc js default - not run: declaration error",
            "RED clippy js app - not run: declaration error",
            "RED rustdoc js app - not run: declaration error",
            "RED rustdoc js doc - not run: declaration error",
            "ok clippy store default S",
            "ok rustdoc store default S",
        ] {
            assert!(l.contains(&expected.to_owned()), "missing {expected:?} in\n{report}");
        }
        assert!(
            !fake.calls.iter().any(|c| c.contains(" js ")),
            "{:?}",
            fake.calls
        );
    }

    #[test]
    fn failed_resolve_is_red_and_the_columns_still_run() {
        let mut fake = workspace(JS_OK);
        fake.trees.insert(
            (
                "js".into(),
                "--no-default-features --features engine".into(),
            ),
            Ok("garbage\n".into()),
        );
        let (green, report) = go(&mut fake);
        assert!(!green);
        let l = lines(&report);
        assert!(
            l.iter()
                .any(|x| x.starts_with("RED resolve js app - cargo tree line outside the grammar")),
            "{report}"
        );
        assert!(l.contains(&"ok clippy js app S".to_owned()), "{report}");
        // A cargo failure of the reader is red too.
        let mut fake = workspace(JS_OK);
        fake.trees.insert(
            ("store".into(), String::new()),
            Err("cargo tree: exit 101".into()),
        );
        let (green, report) = go(&mut fake);
        assert!(!green);
        assert!(
            report.contains("RED resolve store default - cargo tree: exit 101"),
            "{report}"
        );
    }

    #[test]
    fn metadata_failure_and_empty_workspace_are_red() {
        let mut fake = Fake {
            metadata: "{".into(),
            ..Fake::default()
        };
        let (green, report) = go(&mut fake);
        assert!(!green);
        assert!(report.contains("RED metadata"), "{report}");
        let mut fake = Fake {
            metadata: r#"{"packages":[],"workspace_members":[]}"#.into(),
            ..Fake::default()
        };
        let (green, report) = go(&mut fake);
        assert!(!green);
        assert!(report.contains("listed no workspace member"), "{report}");
    }
}
