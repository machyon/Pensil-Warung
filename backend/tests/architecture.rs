//! Dependency rule: inner rings never name outer ones or the libraries they hide.
//! A plain text scan of `src/`; `//` comment lines are skipped.

use std::fs;
use std::path::Path;

const INNER_FORBIDDEN: &[&str] = &[
    "axum",
    "tower",
    "tokio_postgres",
    "deadpool",
    "refinery",
    "serde",
    "serde_json",
    "reqwest",
    "aws_",
    "image::",
    "argon2",
    "jsonwebtoken",
    "base64",
    "crate::adapters",
    "crate::infrastructure",
    "now_utc", // the clock is a port; use cases never read the time directly
];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Word-boundary match, so `serde` does not hit `serde_json` twice and
/// `tower` does not hit `lower`. A pattern ending in `_` or `:` is a prefix.
fn contains(line: &str, pat: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let open_end = pat.ends_with('_') || pat.ends_with(':');
    line.match_indices(pat).any(|(i, _)| {
        let before = line[..i].chars().next_back().is_none_or(|c| !is_ident(c));
        let after = line[i + pat.len()..]
            .chars()
            .next()
            .is_none_or(|c| open_end || !is_ident(c));
        before && after
    })
}

fn scan(dir: &str, forbidden: &[&str], except: &[&str]) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join(dir), &mut files);
    let mut bad = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if except.contains(&rel.as_str()) {
            continue;
        }
        for (n, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for pat in forbidden {
                if contains(line, pat) {
                    bad.push(format!("{rel}:{}: `{pat}`", n + 1));
                }
            }
        }
    }
    bad
}

#[test]
fn domain_and_application_stay_pure() {
    let mut bad = scan("src/domain", INNER_FORBIDDEN, &[]);
    bad.extend(scan("src/domain", &["crate::application"], &[]));
    bad.extend(scan("src/application", INNER_FORBIDDEN, &[]));
    assert!(bad.is_empty(), "forbidden references:\n{}", bad.join("\n"));
}

#[test]
fn adapters_do_not_use_infrastructure() {
    let bad = scan(
        "src/adapters",
        &["crate::infrastructure"],
        &["src/adapters/http/state.rs"],
    );
    assert!(bad.is_empty(), "forbidden references:\n{}", bad.join("\n"));
}
