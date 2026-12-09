//! Checks a member's `[package.metadata.elidex.feature-profiles]` declaration.
//!
//! Schema (PR-M1 plan §4.1):
//!
//! ```toml
//! [package.metadata.elidex.feature-profiles]
//! test-only = ["fixtures"]
//!
//! [package.metadata.elidex.feature-profiles.profiles.app]
//! features = ["engine"]
//! ```
//!
//! The table holds `profiles` (a table of profile name -> table) and `test-only`
//! (an array of strings); a profile table holds `features` (an array of strings).
//! Any other key, a wrong type, a profile named `default` or `doc` (every member
//! already has the implicit `default` row and doc row), a name that is `default` or not a key of the
//! member's `packages[].features`, or a name repeated within one array is an
//! error. Errors never drop a row: the caller reports the member's rows red.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::rows;

/// A member's checked declaration. `profiles` is ordered by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declaration {
    pub profiles: BTreeMap<String, Vec<String>>,
    pub test_only: Vec<String>,
}

/// The result of checking one declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checked {
    /// What could be read. When `errors` is non-empty this is a best effort,
    /// used only to name the rows reported red.
    pub declaration: Declaration,
    pub errors: Vec<String>,
}

/// Checks `raw` (the `feature-profiles` value, if any) against the member's
/// feature names.
pub fn check(raw: Option<&Value>, features: &BTreeSet<String>) -> Checked {
    let mut checked = Checked::default();
    let Some(raw) = raw else {
        return checked;
    };
    let Some(table) = raw.as_object() else {
        checked
            .errors
            .push("`feature-profiles` is not a table".to_owned());
        return checked;
    };
    for (key, value) in table {
        match key.as_str() {
            "profiles" => profiles(value, features, &mut checked),
            "test-only" => {
                checked.declaration.test_only =
                    names(value, "`test-only`", features, &mut checked.errors);
            }
            other => checked
                .errors
                .push(format!("`feature-profiles` has an unknown key `{other}`")),
        }
    }
    checked
}

fn profiles(value: &Value, features: &BTreeSet<String>, checked: &mut Checked) {
    let Some(profiles) = value.as_object() else {
        checked
            .errors
            .push("`feature-profiles.profiles` is not a table".to_owned());
        return;
    };
    for (name, profile) in profiles {
        if name == rows::DEFAULT || name == rows::DOC {
            checked.errors.push(format!(
                "profile `{name}` is not declarable (every member has the implicit `{name}` row)"
            ));
            continue;
        }
        let what = format!("profile `{name}`");
        let list = if let Some(table) = profile.as_object() {
            profile_features(table, &what, features, &mut checked.errors)
        } else {
            checked.errors.push(format!("{what} is not a table"));
            Vec::new()
        };
        checked.declaration.profiles.insert(name.clone(), list);
    }
}

fn profile_features(
    table: &Map<String, Value>,
    what: &str,
    features: &BTreeSet<String>,
    errors: &mut Vec<String>,
) -> Vec<String> {
    let mut list = None;
    for (key, value) in table {
        if key == "features" {
            list = Some(names(
                value,
                &format!("{what} `features`"),
                features,
                errors,
            ));
        } else {
            errors.push(format!("{what} has an unknown key `{key}`"));
        }
    }
    list.unwrap_or_else(|| {
        errors.push(format!("{what} has no `features` array"));
        Vec::new()
    })
}

fn names(
    value: &Value,
    what: &str,
    features: &BTreeSet<String>,
    errors: &mut Vec<String>,
) -> Vec<String> {
    let Some(items) = value.as_array() else {
        errors.push(format!("{what} is not an array of strings"));
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(name) = item.as_str() else {
            errors.push(format!("{what} has a non-string entry {item}"));
            continue;
        };
        if name == "default" {
            errors.push(format!("{what} names `default`"));
        } else if !features.contains(name) {
            errors.push(format!(
                "{what} names `{name}`, not a feature of the member"
            ));
        }
        if !seen.insert(name) {
            errors.push(format!("{what} names `{name}` twice"));
            continue;
        }
        out.push(name.to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feats(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|&s| s.to_owned()).collect()
    }

    fn run(json: &str, features: &[&str]) -> Checked {
        let value: Value = serde_json::from_str(json).unwrap();
        check(Some(&value), &feats(features))
    }

    #[test]
    fn absent_declaration_is_default_only() {
        let c = check(None, &feats(&["x"]));
        assert_eq!(c, Checked::default());
    }

    #[test]
    fn valid_declaration() {
        let c = run(
            r#"{"test-only":["fixtures"],"profiles":{"browser":{"features":["engine","compat-webapi"]},"app":{"features":["engine"]},"bare":{"features":[]}}}"#,
            &["engine", "compat-webapi", "fixtures", "default"],
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(
            c.declaration.profiles.keys().collect::<Vec<_>>(),
            ["app", "bare", "browser"]
        );
        assert_eq!(
            c.declaration.profiles["browser"],
            ["engine", "compat-webapi"]
        );
        assert_eq!(c.declaration.test_only, ["fixtures"]);
    }

    #[test]
    fn implicit_feature_name_is_accepted() {
        // `packages[].features` lists `base64` for an optional dependency named
        // without `dep:`; the deriver checks against that set as is.
        let c = run(r#"{"profiles":{"p":{"features":["base64"]}}}"#, &["base64"]);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
    }

    #[test]
    fn unknown_keys_are_errors() {
        let c = run(r#"{"absent":{}}"#, &[]);
        assert_eq!(c.errors, ["`feature-profiles` has an unknown key `absent`"]);
        let c = run(r#"{"profiles":{"p":{"features":[],"absent":[]}}}"#, &[]);
        assert_eq!(c.errors, ["profile `p` has an unknown key `absent`"]);
        // The name survives, so the row is reported (red), not dropped.
        assert!(c.declaration.profiles.contains_key("p"));
    }

    #[test]
    fn profile_named_default_is_an_error() {
        let c = run(r#"{"profiles":{"default":{"features":[]}}}"#, &[]);
        assert_eq!(c.errors.len(), 1);
        assert!(c.errors[0].contains("`default`"));
    }

    #[test]
    fn profile_named_doc_is_an_error() {
        // The doc row's label; a profile of that name would make report lines ambiguous.
        let c = run(r#"{"profiles":{"doc":{"features":[]}}}"#, &[]);
        assert_eq!(c.errors.len(), 1);
        assert!(c.errors[0].contains("`doc`"));
    }

    #[test]
    fn unknown_feature_name_is_an_error() {
        let c = run(
            r#"{"profiles":{"app":{"features":["engin"]}}}"#,
            &["engine"],
        );
        assert_eq!(
            c.errors,
            ["profile `app` `features` names `engin`, not a feature of the member"]
        );
        let c = run(r#"{"test-only":["fixture"]}"#, &["fixtures"]);
        assert_eq!(c.errors.len(), 1);
    }

    #[test]
    fn default_as_a_feature_name_is_an_error() {
        let c = run(
            r#"{"profiles":{"app":{"features":["default"]}}}"#,
            &["default"],
        );
        assert_eq!(c.errors, ["profile `app` `features` names `default`"]);
        let c = run(r#"{"test-only":["default"]}"#, &["default"]);
        assert_eq!(c.errors, ["`test-only` names `default`"]);
    }

    #[test]
    fn repeated_name_is_an_error() {
        let c = run(r#"{"profiles":{"app":{"features":["a","a"]}}}"#, &["a"]);
        assert_eq!(c.errors, ["profile `app` `features` names `a` twice"]);
        let c = run(r#"{"test-only":["a","a"]}"#, &["a"]);
        assert_eq!(c.errors, ["`test-only` names `a` twice"]);
    }

    #[test]
    fn wrong_types_are_errors() {
        // A string where an array belongs.
        assert_eq!(
            run(r#"{"test-only":"fixtures"}"#, &["fixtures"]).errors,
            ["`test-only` is not an array of strings"]
        );
        // An array where a table belongs.
        assert_eq!(
            run(r#"{"profiles":[{"features":[]}]}"#, &[]).errors,
            ["`feature-profiles.profiles` is not a table"]
        );
        assert_eq!(
            run(r#"{"profiles":{"app":["engine"]}}"#, &["engine"]).errors,
            ["profile `app` is not a table"]
        );
        assert_eq!(
            run(r#"{"profiles":{"app":{"features":"engine"}}}"#, &["engine"]).errors,
            ["profile `app` `features` is not an array of strings"]
        );
        assert_eq!(
            run(r#"{"profiles":{"app":{"features":[1]}}}"#, &[]).errors,
            ["profile `app` `features` has a non-string entry 1"]
        );
        assert_eq!(
            run(r#"{"profiles":{"app":{}}}"#, &[]).errors,
            ["profile `app` has no `features` array"]
        );
        assert_eq!(
            run(r#"["profiles"]"#, &[]).errors,
            ["`feature-profiles` is not a table"]
        );
    }
}
