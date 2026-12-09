//! The deriver's only input: `cargo metadata --no-deps --format-version 1`.
//!
//! The declaration lives in each member's `[package.metadata.elidex.feature-profiles]`
//! table. This module finds the workspace members (in `workspace_members` order),
//! their feature names (the keys of `packages[].features`, which already include
//! the implicit feature of every optional dependency not named with `dep:`), their
//! manifest directory, and the raw declaration. Checking the declaration is
//! `decl`'s job.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;

/// The one key this tool reads under `package.metadata.elidex`.
const DECLARATION_KEY: &str = "feature-profiles";

/// One workspace member, as `cargo metadata` describes it.
#[derive(Debug, Clone)]
pub struct Member {
    pub name: String,
    /// The directory of the member's `Cargo.toml`: what `cargo tree` prints as
    /// the source of a path package, so the reader finds the member by it.
    pub manifest_dir: PathBuf,
    /// Every key of `packages[].features` (implicit features included).
    pub features: BTreeSet<String>,
    /// `metadata.elidex.feature-profiles`: `Ok(None)` when absent, `Err` when
    /// `metadata.elidex` exists but is not a table, or holds any key other than
    /// `feature-profiles` (this tool is the namespace's only reader, so a key it
    /// does not know is a misspelt declaration: the member is red rather than
    /// silently undeclared, PM 1677).
    pub declaration: Result<Option<Value>, String>,
}

/// Parses the `cargo metadata` JSON into the members, in `workspace_members` order.
pub fn parse(json: &str) -> Result<Vec<Member>, String> {
    let root: Value =
        serde_json::from_str(json).map_err(|e| format!("cargo metadata: not JSON: {e}"))?;
    let ids = root
        .get("workspace_members")
        .and_then(Value::as_array)
        .ok_or("cargo metadata: no `workspace_members` array")?;
    let packages = root
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("cargo metadata: no `packages` array")?;
    let mut members = Vec::with_capacity(ids.len());
    for id in ids {
        let id = id
            .as_str()
            .ok_or("cargo metadata: a `workspace_members` entry is not a string")?;
        let package = packages
            .iter()
            .find(|p| p.get("id").and_then(Value::as_str) == Some(id))
            .ok_or_else(|| format!("cargo metadata: no package for member id {id}"))?;
        members.push(member(package, id)?);
    }
    Ok(members)
}

fn member(package: &Value, id: &str) -> Result<Member, String> {
    let name = package
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("cargo metadata: package {id} has no name"))?
        .to_owned();
    let manifest_path = package
        .get("manifest_path")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("cargo metadata: package {name} has no manifest_path"))?;
    let manifest_dir = PathBuf::from(manifest_path)
        .parent()
        .ok_or_else(|| format!("cargo metadata: manifest_path of {name} has no parent"))?
        .to_path_buf();
    let features = package
        .get("features")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("cargo metadata: package {name} has no features object"))?
        .keys()
        .cloned()
        .collect();
    let declaration = match package.get("metadata") {
        None | Some(Value::Null) => Ok(None),
        Some(metadata) => match metadata.get("elidex") {
            None => Ok(None),
            Some(Value::Object(elidex)) => match elidex.keys().find(|k| *k != DECLARATION_KEY) {
                Some(other) => Err(format!(
                    "`package.metadata.elidex` has an unknown key `{other}` (only `{DECLARATION_KEY}`)"
                )),
                None => Ok(elidex.get(DECLARATION_KEY).cloned()),
            },
            Some(_) => Err("`package.metadata.elidex` is not a table".to_owned()),
        },
    };
    Ok(Member {
        name,
        manifest_dir,
        features,
        declaration,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(id: &str, name: &str, dir: &str, features: &str, metadata: &str) -> String {
        format!(
            r#"{{"id":"{id}","name":"{name}","manifest_path":"{dir}/Cargo.toml","features":{features},"metadata":{metadata}}}"#
        )
    }

    #[test]
    fn members_follow_workspace_members_order() {
        let json = format!(
            r#"{{"packages":[{},{}],"workspace_members":["path+file:///w/b#b@0.1.0","path+file:///w/a#a@0.1.0"]}}"#,
            package("path+file:///w/a#a@0.1.0", "a", "/w/a", "{}", "null"),
            package(
                "path+file:///w/b#b@0.1.0",
                "b",
                "/w/b",
                r#"{"base64":["dep:base64"],"engine":["base64"],"default":[]}"#,
                r#"{"elidex":{"feature-profiles":{"test-only":[]}},"other-tool":1}"#
            ),
        );
        let members = parse(&json).unwrap();
        assert_eq!(members[0].name, "b");
        assert_eq!(members[1].name, "a");
        assert_eq!(members[0].manifest_dir, PathBuf::from("/w/b"));
        assert_eq!(
            members[0].features.iter().collect::<Vec<_>>(),
            ["base64", "default", "engine"]
        );
        assert!(matches!(members[0].declaration, Ok(Some(_))));
        assert!(matches!(members[1].declaration, Ok(None)));
    }

    // A Windows path is split at a backslash only on Windows; `check` runs nextest on all three OS.
    #[cfg(windows)]
    #[test]
    fn windows_manifest_path() {
        let json = format!(
            r#"{{"packages":[{}],"workspace_members":["x"]}}"#,
            package(
                "x",
                "x",
                r"C:\\a b\\crates\\x",
                "{}",
                r#"{"elidex":{"unrelated":true}}"#
            ),
        );
        let members = parse(&json).unwrap();
        assert!(members[0]
            .manifest_dir
            .to_string_lossy()
            .ends_with("crates\\x"));
        assert!(matches!(members[0].declaration, Ok(None)));
    }

    #[test]
    fn elidex_metadata_not_a_table_is_an_error() {
        let json = format!(
            r#"{{"packages":[{}],"workspace_members":["x"]}}"#,
            package("x", "x", "/w/x", "{}", r#"{"elidex":"profiles"}"#),
        );
        assert!(parse(&json).unwrap()[0].declaration.is_err());
    }

    #[test]
    fn unknown_key_under_elidex_is_an_error() {
        // A misspelt table name (`feature-profile`) must not read as "undeclared".
        let json = format!(
            r#"{{"packages":[{}],"workspace_members":["x"]}}"#,
            package(
                "x",
                "x",
                "/w/x",
                "{}",
                r#"{"elidex":{"feature-profile":{"test-only":[]}}}"#
            ),
        );
        let err = parse(&json).unwrap()[0].declaration.clone().unwrap_err();
        assert!(err.contains("`feature-profile`"), "{err}");
        // Control: the right key still parses, and other tools' namespaces are untouched.
        let json = format!(
            r#"{{"packages":[{}],"workspace_members":["x"]}}"#,
            package(
                "x",
                "x",
                "/w/x",
                "{}",
                r#"{"elidex":{"feature-profiles":{"test-only":[]}},"other-tool":{"k":1}}"#
            ),
        );
        assert!(parse(&json).unwrap()[0]
            .declaration
            .as_ref()
            .unwrap()
            .is_some());
    }

    #[test]
    fn malformed_metadata_is_an_error() {
        assert!(parse("not json").is_err());
        assert!(parse(r#"{"packages":[]}"#).is_err());
        assert!(parse(r#"{"packages":[],"workspace_members":["missing"]}"#).is_err());
    }
}
