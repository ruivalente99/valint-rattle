// Copyright 2026 Rui Valente
// SPDX-License-Identifier: MIT

//! Filesystem discovery helpers using Rattle `std::fs` (zero external crates).

use std::fs;
use std::path::{Path, PathBuf};
use valint_core::config::CONFIG_FILE_NAME;
use valint_core::glob::{file_matches_dir_or_glob, is_glob_pattern, matches_any_glob};

const SKIP_DIRS: &[&str] = &[
    ".build",
    ".git",
    "DerivedData",
    "Pods",
    "Carthage",
    "SourcePackages",
    "target",
    "node_modules",
];

pub fn normalize_slashes(s: &str) -> String {
    s.replace('\\', "/")
}

pub fn rel_string(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    normalize_slashes(&rel.to_string_lossy())
}

fn walk_dir_recursive(
    dir: &Path,
    root: &Path,
    exclude: &[String],
    extension: &str,
    out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = Vec::new();
    for entry in entries {
        if let Ok(ent) = entry {
            children.push(ent.path());
        }
    }
    children.sort();

    for path in children {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if path.is_dir() {
            if SKIP_DIRS.iter().any(|s| *s == name.as_str()) {
                continue;
            }
            let rel = rel_string(&path, root);
            if !exclude.is_empty() && matches_any_glob(&format!("{}/", rel), exclude) {
                continue;
            }
            walk_dir_recursive(&path, root, exclude, extension, out);
        } else if path.is_file() && name.ends_with(extension) {
            let rel = rel_string(&path, root);
            if !exclude.is_empty() && matches_any_glob(&rel, exclude) {
                continue;
            }
            out.push(path);
        }
    }
}

/// Discovers `.swift` files matching `dirs` (directory prefixes or glob patterns),
/// filtering out `exclude` globs and returning deterministically sorted unique paths.
pub fn discover_swift_files(root: &Path, dirs: &[String], exclude: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let has_glob = dirs.iter().any(|d| is_glob_pattern(d));

    if has_glob {
        let mut all = Vec::new();
        walk_dir_recursive(root, root, exclude, ".swift", &mut all);
        for p in all {
            let rel = rel_string(&p, root);
            if file_matches_dir_or_glob(&rel, dirs) {
                out.push(p);
            }
        }
    } else {
        for d in dirs {
            let trimmed = d.trim();
            if trimmed.is_empty() {
                continue;
            }
            let target = if trimmed == "." {
                root.to_path_buf()
            } else {
                root.join(trimmed)
            };
            if target.is_file() && target.to_string_lossy().ends_with(".swift") {
                let rel = rel_string(&target, root);
                if exclude.is_empty() || !matches_any_glob(&rel, exclude) {
                    out.push(target);
                }
            } else if target.is_dir() {
                walk_dir_recursive(&target, root, exclude, ".swift", &mut out);
            }
        }
    }

    out.sort();
    out.dedup();
    out
}

/// Discovers `.xcstrings` catalogs for `valint init`.
pub fn discover_catalogs(root: &Path, exclude: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    walk_dir_recursive(root, root, exclude, ".xcstrings", &mut found);
    found
        .into_iter()
        .map(|p| rel_string(&p, root))
        .collect()
}

/// Searches upward from `root` for `.valintconfig` unless `explicit` is supplied.
pub fn find_config_file(root: &Path, explicit: Option<&str>) -> Result<(Option<PathBuf>, PathBuf), String> {
    if let Some(cfg) = explicit {
        let path = PathBuf::from(cfg);
        if !path.is_file() {
            return Err(format!("config file not found: {}", cfg));
        }
        let resolved_root = if root == Path::new(".") {
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            root.to_path_buf()
        };
        return Ok((Some(path), resolved_root));
    }

    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut dir = canonical.as_path();
    loop {
        let candidate = dir.join(CONFIG_FILE_NAME);
        if candidate.is_file() {
            return Ok((Some(candidate), dir.to_path_buf()));
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }

    Ok((None, canonical))
}
