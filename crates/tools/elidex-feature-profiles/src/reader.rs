//! The resolve reader (U0 I3×I4): what a row's configuration enables, package by
//! package. PR-M1 derives doc rows and de-dup from it; PR-M2a / PR-M2b reuse it.
//!
//! Invocation (one per row, no `--target`, so the host platform of the leg):
//!
//! ```sh
//! cargo tree --locked -p <member> <row flags> -e normal,build --prefix none --format '{p}|{f}|'
//! ```
//!
//! Line grammar (PR-M1 plan §4.4):
//!
//! ```text
//! <name> v<version>[ (proc-macro)][ (<source>)]|<features>|[ (*)]
//! ```
//!
//! `<source>` is printed for path packages (workspace members included) and git
//! packages, not for registry ones. `<features>` is comma-separated and may be
//! empty. ` (*)` marks a package already shown; the line still carries its key
//! and features. `cargo tree` does not promise to match the build exactly (the
//! compile columns are the verdict); the reader is fail-closed: a non-zero exit,
//! a line outside the grammar, no line at all, or the row's member missing from
//! its own output is an error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A package's identity in a resolve: (name, version, source).
pub type PackageKey = (String, String, Option<String>);

/// A row's resolve: each package's enabled features. A key printed more than once
/// with different sets (a package built for both host and target) gets the union:
/// the question PR-M2a / PR-M2b ask is "enabled anywhere in this row".
pub type Resolve = BTreeMap<PackageKey, BTreeSet<String>>;

/// The `cargo tree` arguments for a row, after `-p <member>` and the row flags.
/// `--color never`: CI sets `CARGO_TERM_COLOR=always`, under which cargo wraps
/// the ` (*)` marker in escape codes that the grammar below does not accept.
pub const TREE_ARGS: [&str; 8] = [
    "--color",
    "never",
    "-e",
    "normal,build",
    "--prefix",
    "none",
    "--format",
    "{p}|{f}|",
];

/// Parses one output line into its key and features.
pub fn parse_line(line: &str) -> Result<(PackageKey, BTreeSet<String>), String> {
    let bad = |why: &str| format!("cargo tree line outside the grammar ({why}): {line:?}");
    let body = line.strip_suffix(" (*)").unwrap_or(line);
    let body = body
        .strip_suffix('|')
        .ok_or_else(|| bad("no closing `|`"))?;
    let split = body
        .rfind('|')
        .ok_or_else(|| bad("no `|` before the features"))?;
    let (head, features) = (&body[..split], &body[split + 1..]);
    let mut set = BTreeSet::new();
    if !features.is_empty() {
        for feature in features.split(',') {
            if feature.is_empty() || feature.contains(' ') {
                return Err(bad("malformed feature list"));
            }
            set.insert(feature.to_owned());
        }
    }
    let (name, rest) = head.split_once(' ').ok_or_else(|| bad("no version"))?;
    if name.is_empty() {
        return Err(bad("empty name"));
    }
    let (version, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let version = version
        .strip_prefix('v')
        .filter(|v| !v.is_empty())
        .ok_or_else(|| bad("version does not start with `v`"))?;
    let rest = match rest.strip_prefix("(proc-macro)") {
        Some(after) => after.strip_prefix(' ').unwrap_or(after),
        None => rest,
    };
    let source = if rest.is_empty() {
        None
    } else {
        let inner = rest
            .strip_prefix('(')
            .and_then(|r| r.strip_suffix(')'))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| bad("source is not parenthesised"))?;
        Some(inner.to_owned())
    };
    Ok(((name.to_owned(), version.to_owned(), source), set))
}

/// Reads a row's whole `cargo tree` stdout. `member_dir` is the row's member's
/// manifest directory; the member must appear as a path package.
pub fn read(stdout: &str, member_dir: &Path) -> Result<Resolve, String> {
    let mut resolve = Resolve::new();
    for line in stdout.lines() {
        let (key, features) = parse_line(line)?;
        resolve.entry(key).or_default().extend(features);
    }
    if resolve.is_empty() {
        return Err("cargo tree printed no line".to_owned());
    }
    if features_of(&resolve, member_dir).is_none() {
        return Err(format!(
            "the row's member ({}) is not in its own cargo tree output",
            member_dir.display()
        ));
    }
    Ok(resolve)
}

/// The features a resolve enables for the path package in `dir` (a workspace
/// member), or `None` when it is not in the resolve.
pub fn features_of<'a>(resolve: &'a Resolve, dir: &Path) -> Option<&'a BTreeSet<String>> {
    resolve
        .iter()
        .find(|((_, _, source), _)| source.as_deref().is_some_and(|s| Path::new(s) == dir))
        .map(|(_, features)| features)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str, version: &str, source: Option<&str>) -> PackageKey {
        (name.into(), version.into(), source.map(Into::into))
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|&s| s.to_owned()).collect()
    }

    #[test]
    fn grammar_every_measured_form() {
        // Workspace member (path source), features.
        assert_eq!(
            parse_line("elidex-js v0.1.0 (/w/crates/script/elidex-js)|base64,engine|").unwrap(),
            (
                key("elidex-js", "0.1.0", Some("/w/crates/script/elidex-js")),
                set(&["base64", "engine"])
            )
        );
        // Registry package: no source, empty features, already-shown mark.
        assert_eq!(
            parse_line("cfg-if v1.0.4|| (*)").unwrap(),
            (key("cfg-if", "1.0.4", None), set(&[]))
        );
        // Registry proc-macro.
        assert_eq!(
            parse_line("serde_derive v1.0.228 (proc-macro)|default|").unwrap(),
            (key("serde_derive", "1.0.228", None), set(&["default"]))
        );
        // Workspace proc-macro member: both parentheses.
        assert_eq!(
            parse_line(
                "elidex-plugin-macros v0.1.0 (proc-macro) (/w/crates/core/elidex-plugin-macros)||"
            )
            .unwrap(),
            (
                key(
                    "elidex-plugin-macros",
                    "0.1.0",
                    Some("/w/crates/core/elidex-plugin-macros")
                ),
                set(&[])
            )
        );
        // Path with spaces and a Windows path.
        assert_eq!(
            parse_line("x v0.1.0 (/Users/a b/w/x)|f|").unwrap().0,
            key("x", "0.1.0", Some("/Users/a b/w/x"))
        );
        assert_eq!(
            parse_line(r"x v0.1.0 (C:\a b\w\crates\x)|f| (*)")
                .unwrap()
                .0,
            key("x", "0.1.0", Some(r"C:\a b\w\crates\x"))
        );
        // Git sources, the two measured forms and an https URL.
        assert_eq!(
            parse_line("gdep v0.3.1 (file:///s/f7/gdep#c4338c75)|extra,other|").unwrap(),
            (
                key("gdep", "0.3.1", Some("file:///s/f7/gdep#c4338c75")),
                set(&["extra", "other"])
            )
        );
        assert_eq!(
            parse_line("gdep v0.3.1 (file:///s/f7/gdep?branch=main#c4338c75)|extra,other|")
                .unwrap()
                .0,
            key(
                "gdep",
                "0.3.1",
                Some("file:///s/f7/gdep?branch=main#c4338c75")
            )
        );
        assert_eq!(
            parse_line("gdep v0.3.1 (https://github.com/o/gdep?branch=main#c4338c75)|extra|")
                .unwrap()
                .0,
            key(
                "gdep",
                "0.3.1",
                Some("https://github.com/o/gdep?branch=main#c4338c75")
            )
        );
        // Pre-release / build-metadata version.
        assert_eq!(
            parse_line("p v0.1.0-alpha.1+x|a|").unwrap().0,
            key("p", "0.1.0-alpha.1+x", None)
        );
    }

    #[test]
    fn lines_outside_the_grammar_are_errors() {
        for line in [
            "",
            "cfg-if v1.0.4",         // no `|`
            "cfg-if v1.0.4|a",       // no closing `|`
            "cfg-if v1.0.4|a| *",    // unknown suffix
            "cfg-if|a|",             // no version
            "cfg-if 1.0.4|a|",       // version without `v`
            "cfg-if v|a|",           // empty version
            "cfg-if v1.0.4 /w/x|a|", // source not parenthesised
            "cfg-if v1.0.4 ()|a|",   // empty source
            "cfg-if v1.0.4|a,,b|",   // empty feature
            "cfg-if v1.0.4|a b|",    // space in a feature
            "├── cfg-if v1.0.4|a|",  // a prefix (not `--prefix none`)
            "[build-dependencies]",  // a section header
        ] {
            assert!(parse_line(line).is_err(), "accepted {line:?}");
        }
    }

    #[test]
    fn read_unions_repeated_keys_and_finds_the_member() {
        let out = "\
m v0.1.0 (/w/m)|a|
hashbrown v0.15.5|default,inline-more|
hashbrown v0.15.5|raw| (*)
";
        let r = read(out, Path::new("/w/m")).unwrap();
        assert_eq!(
            r[&key("hashbrown", "0.15.5", None)],
            set(&["default", "inline-more", "raw"])
        );
        assert_eq!(features_of(&r, Path::new("/w/m")), Some(&set(&["a"])));
        assert_eq!(features_of(&r, Path::new("/w/other")), None);
    }

    #[test]
    fn read_is_fail_closed() {
        assert!(read("", Path::new("/w/m")).is_err());
        // The member missing from its own output.
        assert!(read("x v0.1.0 (/w/x)||\n", Path::new("/w/m")).is_err());
        // One bad line spoils the row.
        assert!(read("m v0.1.0 (/w/m)||\nbad line\n", Path::new("/w/m")).is_err());
        // A proc-macro member is found by its path.
        assert!(read("m v0.1.0 (proc-macro) (/w/m)||\n", Path::new("/w/m")).is_ok());
    }
}
