//! Every public function says which standard it follows and which test holds it, and
//! `docs/STANDARDS.md` lists it. Read from the source, so a new function without the two lines fails.
//!
//! The two lines are at the end of the documentation of the function:
//!
//! ```text
//! /// Standard: FIPS 197 §4.1, Eq. 4.2.
//! /// Test: `standards.rs::name_of_the_test`.
//! ```
//!
//! `Standard: none` says what defines the function instead.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// The name in `pub fn name(` and `pub const fn name<`, and in `fn name(` inside a public trait.
fn function(line: &str, in_trait: bool) -> Option<&str> {
    let rest = line.trim_start();
    let rest = match rest.strip_prefix("pub ") {
        Some(rest) => rest,
        None if in_trait => rest,
        None => return None,
    };
    let rest = rest.strip_prefix("const ").unwrap_or(rest).strip_prefix("fn ")?;
    rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next()
}

/// The public functions of one source file, each with its documentation. Test modules are left out,
/// and so are the bodies of `macro_rules!`, whose functions belong to the caller's crate.
fn functions(source: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut docs = String::new();
    let mut in_trait = false;
    let mut in_macro = false;
    for line in source.lines() {
        let text = line.trim_start();
        if text.starts_with("#[cfg(test)]") {
            break;
        }
        if line.starts_with("pub trait ") {
            in_trait = true;
        } else if line.starts_with("macro_rules! ") {
            in_macro = true;
        } else if line == "}" {
            in_trait = false;
            in_macro = false;
        }
        if in_macro {
            continue;
        }
        if let Some(doc) = text.strip_prefix("///") {
            docs += doc.trim();
            docs.push('\n');
        } else if let Some(name) = function(line, in_trait) {
            found.push((name.to_string(), std::mem::take(&mut docs)));
        } else if !text.starts_with("#[") {
            docs.clear();
        }
    }
    found
}

/// The tests that a text names as `` `file.rs::test` ``, and what is wrong with them.
fn named_tests(text: &str, wrong: &mut Vec<String>) -> usize {
    let mut count = 0;
    for quoted in text.split('`').skip(1).step_by(2) {
        let Some((file, test)) = quoted.split_once(".rs::") else { continue };
        count += 1;
        let source = ["tests", "src"].iter().find_map(|dir| fs::read_to_string(root().join(dir).join(format!("{file}.rs"))).ok());
        let marked = |source: String| {
            let lines: Vec<&str> = source.lines().map(str::trim).collect();
            let head = format!("fn {test}(");
            lines.windows(2).any(|pair| pair[1].starts_with(&head) && pair[0].starts_with("#["))
        };
        if !source.is_some_and(marked) {
            wrong.push(format!("there is no test `{quoted}`"));
        }
    }
    count
}

#[test]
fn every_public_function_names_its_standard_and_its_test() {
    let list = fs::read_to_string(root().join("docs/STANDARDS.md")).unwrap();
    let mut wrong = Vec::new();
    named_tests(&list, &mut wrong);
    let mut seen = 0;
    for file in rust_files(&root().join("src")) {
        let shown = file.strip_prefix(root()).unwrap().display().to_string();
        for (name, docs) in functions(&fs::read_to_string(&file).unwrap()) {
            seen += 1;
            let place = format!("{shown}: {name}");
            if !docs.lines().any(|l| l.starts_with("Standard: ")) {
                wrong.push(format!("{place} has no line `Standard: ..`"));
            }
            let tests = docs.split("\nTest: ").nth(1).unwrap_or("");
            if named_tests(tests, &mut wrong) == 0 {
                wrong.push(format!("{place} has no line `Test: ..` with a test"));
            }
            if !list.contains(&format!("{name}`")) {
                wrong.push(format!("{place} is not in docs/STANDARDS.md"));
            }
        }
    }
    assert!(seen > 0);
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_function_without_the_lines_is_noticed() {
    let source = "/// Adds.\n/// Standard: none.\n#[inline]\npub const fn add(a: u8) {}\n\npub fn bare() {}\nfn private() {}\npub(crate) fn inner() {}\npub trait T {\n    /// Doc.\n    fn method(&self);\n}\nmacro_rules! make {\n    pub fn made() {}\n}\n#[cfg(test)]\npub fn in_a_test() {}\n";
    let found = functions(source);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["add", "bare", "method"]);
    assert_eq!(found[0].1, "Adds.\nStandard: none.\n");
    assert_eq!(found[1].1, "");
    let mut wrong = Vec::new();
    assert_eq!(named_tests("`documented.rs::no_such_test` and `Gf256`", &mut wrong), 1);
    assert_eq!(wrong, ["there is no test `documented.rs::no_such_test`"]);
}
