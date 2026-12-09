//! Deriving the rows from the declarations (U0 I1 / I2, PR-M1 plan §4.3, §4.6, §4.7).
//!
//! - A member's rows are `default` (no flag) followed by its declared profiles in
//!   name order (`--no-default-features --features <list>`).
//! - Its one doc row enables (a) every feature of the member (a key of
//!   `packages[].features` other than `default`) that some row's resolve enables
//!   for it, plus (b) its declared `test-only` features. The doc row runs the
//!   rustdoc column only.
//! - Two rows of the same member whose whole resolves are equal are one
//!   configuration: the later is not run and is reported `shared-with` the earlier.

use std::collections::BTreeSet;

use crate::decl::Declaration;
use crate::metadata::Member;
use crate::reader::{self, Resolve};

/// The row label of a member's implicit `default` row.
pub const DEFAULT: &str = "default";
/// The row label of a member's doc row.
pub const DOC: &str = "doc";

/// One row: a configuration of one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// `default`, a profile name, or `doc`.
    pub label: String,
    /// The cargo flags after `-p <member>`.
    pub flags: Vec<String>,
}

/// The flags selecting exactly `features` (and not `default`).
pub fn exact_flags<S: AsRef<str>>(features: &[S]) -> Vec<String> {
    let mut flags = vec!["--no-default-features".to_owned()];
    if !features.is_empty() {
        let list: Vec<&str> = features.iter().map(AsRef::as_ref).collect();
        flags.push("--features".to_owned());
        flags.push(list.join(","));
    }
    flags
}

/// A member's rows: `default`, then each declared profile in name order.
pub fn member_rows(declaration: &Declaration) -> Vec<Row> {
    let mut rows = vec![Row {
        label: DEFAULT.to_owned(),
        flags: Vec::new(),
    }];
    for (name, features) in &declaration.profiles {
        rows.push(Row {
            label: name.clone(),
            flags: exact_flags(features),
        });
    }
    rows
}

/// A member's doc row, from the resolves of every row read (all members').
pub fn doc_row<'a>(
    member: &Member,
    declaration: &Declaration,
    resolves: impl IntoIterator<Item = &'a Resolve>,
) -> Row {
    let mut enabled = BTreeSet::new();
    for resolve in resolves {
        if let Some(features) = reader::features_of(resolve, &member.manifest_dir) {
            enabled.extend(
                features
                    .iter()
                    .filter(|f| f.as_str() != DEFAULT && member.features.contains(*f))
                    .cloned(),
            );
        }
    }
    enabled.extend(declaration.test_only.iter().cloned());
    let features: Vec<String> = enabled.into_iter().collect();
    Row {
        label: DOC.to_owned(),
        flags: exact_flags(&features),
    }
}

/// The label of the first earlier row whose resolve equals `resolve`, if any.
pub fn shared_with<'a>(
    resolve: &Resolve,
    earlier: impl IntoIterator<Item = (&'a str, Option<&'a Resolve>)>,
) -> Option<&'a str> {
    earlier
        .into_iter()
        .find(|(_, other)| *other == Some(resolve))
        .map(|(label, _)| label)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;

    fn member(dir: &str, features: &[&str]) -> Member {
        Member {
            name: "m".into(),
            manifest_dir: PathBuf::from(dir),
            features: features.iter().map(|&s| s.to_owned()).collect(),
            declaration: Ok(None),
        }
    }

    fn resolve(lines: &str) -> Resolve {
        let mut r = Resolve::new();
        for line in lines.lines() {
            let (k, f) = reader::parse_line(line).unwrap();
            r.entry(k).or_default().extend(f);
        }
        r
    }

    #[test]
    fn rows_are_default_then_profiles_by_name() {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "browser".to_owned(),
            vec!["engine".to_owned(), "compat-webapi".to_owned()],
        );
        profiles.insert("app".to_owned(), vec!["engine".to_owned()]);
        profiles.insert("bare".to_owned(), vec![]);
        let rows = member_rows(&Declaration {
            profiles,
            test_only: vec![],
        });
        let got: Vec<(&str, Vec<&str>)> = rows
            .iter()
            .map(|r| {
                (
                    r.label.as_str(),
                    r.flags.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("default", vec![]),
                ("app", vec!["--no-default-features", "--features", "engine"]),
                ("bare", vec!["--no-default-features"]),
                (
                    "browser",
                    vec![
                        "--no-default-features",
                        "--features",
                        "engine,compat-webapi"
                    ]
                ),
            ]
        );
    }

    #[test]
    fn undeclared_member_has_the_default_row_only() {
        assert_eq!(member_rows(&Declaration::default()).len(), 1);
    }

    #[test]
    fn doc_row_is_enabled_union_plus_test_only() {
        let m = member("/w/m", &["a", "b", "c", "fixtures", "default", "base64"]);
        let decl = Declaration {
            profiles: BTreeMap::new(),
            test_only: vec!["fixtures".into()],
        };
        // `a` enabled by one row, `base64` (implicit) by another member's row;
        // `default` and a name that is not a feature key are not taken; `c` is
        // never enabled.
        let r1 = resolve("m v0.1.0 (/w/m)|a,default|\n");
        let r2 = resolve("o v0.1.0 (/w/o)|x|\nm v0.1.0 (/w/m)|base64,dep-only|\n");
        let r3 = resolve("o v0.1.0 (/w/o)|y|\n");
        let row = doc_row(&m, &decl, [&r1, &r2, &r3]);
        assert_eq!(row.label, "doc");
        assert_eq!(
            row.flags,
            ["--no-default-features", "--features", "a,base64,fixtures"]
        );
    }

    #[test]
    fn doc_row_of_a_featureless_member() {
        let m = member("/w/m", &[]);
        let r = resolve("m v0.1.0 (/w/m)||\n");
        assert_eq!(
            doc_row(&m, &Declaration::default(), [&r]).flags,
            ["--no-default-features"]
        );
    }

    #[test]
    fn dedup_only_on_equal_whole_resolve() {
        let a = resolve("m v0.1.0 (/w/m)|x|\ndep v1.0.0|f|\n");
        let same = resolve("m v0.1.0 (/w/m)|x|\ndep v1.0.0|f|\n");
        // Same member features, a dependency differs: not shared.
        let dep_differs = resolve("m v0.1.0 (/w/m)|x|\ndep v1.0.0|g|\n");
        let earlier = [("default", Some(&a)), ("app", None)];
        assert_eq!(shared_with(&same, earlier), Some("default"));
        assert_eq!(shared_with(&dep_differs, earlier), None);
        // A row whose resolve failed is never a de-dup target.
        assert_eq!(shared_with(&same, [("default", None)]), None);
    }
}
