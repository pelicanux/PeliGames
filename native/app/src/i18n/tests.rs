//! Every text that the code asks for by its key is in the catalogs, or the key itself is what the
//! person reads.
use super::Translations;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

fn sources(folder: &Path, found: &mut BTreeMap<PathBuf, String>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "rs") && !path.ends_with("tests.rs") {
            found.insert(path.clone(), std::fs::read_to_string(&path).unwrap());
        }
    }
}

fn is_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// A text between quotes at the beginning of `code`, and what is after it.
fn quoted(code: &str) -> Option<(&str, &str)> {
    code.trim_start().strip_prefix('"')?.split_once('"')
}

/// The places after each `name(` in `code`.
fn calls<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    code.match_indices(name).filter_map(move |(at, _)| {
        let whole = !code[..at].ends_with(is_name) && code[at + name.len()..].starts_with('(');
        whole.then_some(at + name.len() + 1)
    })
}

/// What asks for the texts of a section by the key that it is given.
struct Helper {
    name: String,
    section: String,
    /// Where it is seen: a part of a file, or the folder.
    inside: Option<(PathBuf, usize, usize)>,
    folder: PathBuf,
}

/// The function or the closure that has the place `at` in it.
fn helper(path: &Path, code: &str, at: usize, section: &str) -> Option<Helper> {
    let (function, closure) = (code[..at].rfind("fn ")?, code[..at].rfind("let "));
    let closure = closure.filter(|start| *start > function && code[*start..at].contains('|'));
    let start = closure.map_or(function + "fn ".len(), |start| start + "let ".len());
    let name: String = code[start..].chars().take_while(|letter| is_name(*letter)).collect();
    let inside = closure.map(|_| {
        let rest = &code[at..];
        let ends = ["\n    fn ", "\n    pub", "\nfn ", "\npub", "\nimpl"];
        let end = ends.iter().filter_map(|end| rest.find(end)).min().unwrap_or(rest.len());
        (path.to_owned(), at, at + end)
    });
    let folder = path.parent()?.to_owned();
    (!name.is_empty()).then(|| Helper { name, section: section.into(), inside, folder })
}

/// The key of a call whose arguments begin at `code`, after names like `s` or `cx`.
fn key(mut code: &str) -> Option<&str> {
    loop {
        if let Some((key, _)) = quoted(code) {
            return Some(key);
        }
        let (argument, rest) = code.split_once(',')?;
        let argument = argument.trim().trim_start_matches('&');
        if argument.is_empty() || !argument.chars().all(|c| is_name(c) || c == '.') {
            return None;
        }
        code = rest;
    }
}

#[test]
fn every_text_that_is_asked_for_exists() {
    let texts = Translations::new("pt-BR");
    let mut files = BTreeMap::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let (mut asked, mut missing) = (0, BTreeSet::new());
    let mut helpers = vec![];
    let mut check = |path: &Path, section: &str, key: &str| {
        asked += 1;
        if !texts.sections.get(section).is_some_and(|texts| texts.contains_key(key)) {
            missing.insert(format!("{}: {section} / {key}", path.display()));
        }
    };
    for (path, code) in &files {
        for at in calls(code, "section") {
            let Some((section, rest)) = quoted(&code[at..]) else { continue };
            let Some(rest) = rest.trim_start().strip_prefix(',') else { continue };
            if let Some((key, _)) = quoted(rest) {
                check(path, section, key);
                continue;
            }
            let rest = rest.trim_start().trim_start_matches('&');
            let after = rest.trim_start_matches(is_name).trim_start().trim_start_matches(',');
            if after.trim_start().starts_with(')') {
                helpers.extend(helper(path, code, at, section));
            }
        }
        for at in calls(code, "modern") {
            if let Some((key, _)) = quoted(&code[at..]) {
                assert!(texts.modern.contains_key(key), "{}: modern / {key}", path.display());
            }
        }
    }
    for Helper { name, section, inside, folder } in &helpers {
        if let Some((path, from, to)) = inside {
            for at in calls(&files[path][*from..*to], name) {
                if let Some(key) = key(&files[path][from + at..]) {
                    check(path, section, key);
                }
            }
            continue;
        }
        let own = |code: &str| {
            [format!("let {name} "), format!("fn {name}(")].iter().any(|own| code.contains(own))
        };
        let here = |path: &Path, code: &str| {
            let defines = code.contains(&format!("fn {name}(")) && path.parent() == Some(folder);
            path.starts_with(folder) && (defines || !own(code))
        };
        for (path, code) in files.iter().filter(|(path, code)| here(path, code)) {
            for at in calls(code, name) {
                if let Some(key) = key(&code[at..]) {
                    check(path, section, key);
                }
            }
        }
    }
    assert!(asked > 900, "the texts were not found in the code: {asked}");
    assert!(missing.is_empty(), "{missing:#?}");
}
