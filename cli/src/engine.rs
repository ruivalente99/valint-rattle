// Copyright 2026 Rui Valente
// SPDX-License-Identifier: MIT

//! Execution engine tying `valint_core` checkers and `.xcstrings` fixer to filesystem I/O.

use crate::files::{discover_swift_files, find_config_file, rel_string};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use valint_core::checkers;
use valint_core::checkers::i18n::{fix_catalog_json, CatalogData, CatalogState, FixStats};
use valint_core::config::{parse_config, validate_config, Config, DoctorIssue};
use valint_core::diagnostic::{sort_diagnostics, Category, Diagnostic, Severity};
use valint_core::glob::file_matches_dir_or_glob;
use valint_core::json::parse_json;
use valint_core::lexer::{lex_swift, SwiftFile, TokenKind};

#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub only: Option<Vec<Category>>,
    pub skip: Vec<Category>,
    pub extra_paths: Vec<String>,
    pub strict: bool,
}

impl CheckOptions {
    pub fn includes(&self, cat: Category) -> bool {
        if self.skip.contains(&cat) {
            return false;
        }
        match &self.only {
            Some(only) => only.contains(&cat),
            None => true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub diagnostics: Vec<Diagnostic>,
    pub files_scanned: usize,
    pub elapsed_ms: u64,
}

impl CheckReport {
    pub fn has_failure(&self, strict: bool) -> bool {
        self.diagnostics.iter().any(|d| d.severity.fails(strict))
    }
}

pub struct ValintEngine {
    pub root: PathBuf,
    pub config_path: Option<PathBuf>,
    pub config: Config,
}

impl ValintEngine {
    pub fn from_root(root: &Path, explicit_config: Option<&str>) -> Result<Self, String> {
        let (cfg_path, resolved_root) = find_config_file(root, explicit_config)?;
        let config = match &cfg_path {
            Some(p) => {
                let text = fs::read_to_string(p)
                    .map_err(|e| format!("failed to read config {}: {}", p.display(), e))?;
                parse_config(&text)
                    .map_err(|e| format!("invalid TOML in {}: {}", p.display(), e))?
            }
            None => Config::default(),
        };
        Ok(Self {
            root: resolved_root,
            config_path: cfg_path,
            config,
        })
    }

    pub fn collect_all_dirs(&self, opts: &CheckOptions) -> Vec<String> {
        if !opts.extra_paths.is_empty() {
            return opts.extra_paths.clone();
        }
        let mut dirs: Vec<String> = Vec::new();
        let mut push = |items: &[String]| {
            for item in items {
                if !dirs.contains(item) {
                    dirs.push(item.clone());
                }
            }
        };
        push(&self.config.project.sources);
        push(&self.config.project.tests);
        push(&self.config.design.paths);
        push(&self.config.design.tint_only_paths);
        push(&self.config.strings.ui_paths);
        push(&self.config.strings.comment_paths);
        push(&self.config.logs.paths);
        push(&self.config.swift.paths);
        push(&self.config.numbers.paths);
        push(&self.config.tests.paths);
        push(&self.config.a11y.paths);
        dirs
    }

    fn load_catalogs(&self) -> Vec<CatalogData> {
        let mut out = Vec::with_capacity(self.config.i18n.catalogs.len());
        for cat in &self.config.i18n.catalogs {
            let full = self.root.join(&cat.path);
            let raw_text = if full.is_file() {
                fs::read_to_string(&full).ok()
            } else {
                None
            };
            out.push(CatalogData {
                rel_path: cat.path.clone(),
                full_path: full.to_string_lossy().to_string(),
                check_stale: cat.check_stale,
                check_orphans: cat.check_orphans,
                raw_text,
            });
        }
        out
    }

    pub fn check(&self, opts: &CheckOptions) -> CheckReport {
        let start = Instant::now();
        let dirs = self.collect_all_dirs(opts);
        let discovered = discover_swift_files(&self.root, &dirs, &self.config.project.exclude);

        let run_i18n = opts.includes(Category::I18n);
        let run_design = opts.includes(Category::Design);
        let run_strings = opts.includes(Category::Strings);
        let run_logs = opts.includes(Category::Logs);
        let run_swift = opts.includes(Category::Swift);
        let run_numbers = opts.includes(Category::Numbers);
        let run_tests = opts.includes(Category::Tests);
        let run_a11y = opts.includes(Category::A11y);

        let mut catalog_state = if run_i18n || run_strings || run_a11y {
            let loaded = self.load_catalogs();
            Some(CatalogState::from_catalogs(&self.config, &loaded, run_i18n))
        } else {
            None
        };

        let mut diagnostics = Vec::new();
        let mut files_scanned = 0usize;

        for path in &discovered {
            let Ok(content) = fs::read_to_string(path) else {
                continue;
            };
            let rel_path = rel_string(path, &self.root);
            let file = SwiftFile::from_source(
                path.to_string_lossy().to_string(),
                rel_path,
                content,
                &self.config.project.ignore_aliases,
                &self.config.project.forbidden_ignores,
            );
            files_scanned += 1;

            if let Some(ref mut state) = catalog_state {
                if state.needs_source_scan()
                    && file_matches_dir_or_glob(&file.rel_path, &self.config.project.sources)
                {
                    state.record_file_references(&file);
                }
            }

            if run_design {
                checkers::design::check_file(&self.config, &file, &mut diagnostics);
            }
            if run_strings {
                let empty = HashSet::new();
                let keys = catalog_state
                    .as_ref()
                    .map(|s| &s.catalog_keys)
                    .unwrap_or(&empty);
                checkers::strings::check_file(&self.config, keys, &file, &mut diagnostics);
            }
            if run_logs {
                checkers::logs::check_file(&self.config, &file, &mut diagnostics);
            }
            if run_swift {
                checkers::swift::check_file(&self.config, &file, &mut diagnostics);
            }
            if run_numbers {
                checkers::numbers::check_file(&self.config, &file, &mut diagnostics);
            }
            if run_tests {
                checkers::tests::check_file(&self.config, &file, &mut diagnostics);
            }
            if run_a11y {
                let empty = HashSet::new();
                let keys = catalog_state
                    .as_ref()
                    .map(|s| &s.catalog_keys)
                    .unwrap_or(&empty);
                checkers::a11y::check_file(&self.config, keys, &file, &mut diagnostics);
            }
        }

        if let Some(state) = catalog_state {
            if run_i18n {
                diagnostics.extend(state.finish());
            }
        }

        sort_diagnostics(&mut diagnostics);
        CheckReport {
            diagnostics,
            files_scanned,
            elapsed_ms: start.elapsed().as_millis() as u64,
        }
    }

    pub fn check_source(&self, filename: &str, content: String, opts: &CheckOptions) -> CheckReport {
        let start = Instant::now();
        let rel = filename.replace('\\', "/");
        let file = SwiftFile::from_source(
            filename.to_string(),
            rel,
            content,
            &self.config.project.ignore_aliases,
            &self.config.project.forbidden_ignores,
        );

        let run_strings = opts.includes(Category::Strings);
        let run_a11y = opts.includes(Category::A11y);
        let catalog_keys = if run_strings || run_a11y {
            let loaded = self.load_catalogs();
            CatalogState::from_catalogs(&self.config, &loaded, false).catalog_keys.clone()
        } else {
            HashSet::new()
        };

        let mut diagnostics = Vec::new();
        if opts.includes(Category::Design) {
            checkers::design::check_file(&self.config, &file, &mut diagnostics);
        }
        if run_strings {
            checkers::strings::check_file(&self.config, &catalog_keys, &file, &mut diagnostics);
        }
        if opts.includes(Category::Logs) {
            checkers::logs::check_file(&self.config, &file, &mut diagnostics);
        }
        if opts.includes(Category::Swift) {
            checkers::swift::check_file(&self.config, &file, &mut diagnostics);
        }
        if opts.includes(Category::Numbers) {
            checkers::numbers::check_file(&self.config, &file, &mut diagnostics);
        }
        if opts.includes(Category::Tests) {
            checkers::tests::check_file(&self.config, &file, &mut diagnostics);
        }
        if run_a11y {
            checkers::a11y::check_file(&self.config, &catalog_keys, &file, &mut diagnostics);
        }

        sort_diagnostics(&mut diagnostics);
        CheckReport {
            diagnostics,
            files_scanned: 1,
            elapsed_ms: start.elapsed().as_millis() as u64,
        }
    }

    pub fn fix(&self) -> Result<Vec<FixStats>, String> {
        let mut catalogs = Vec::new();
        for cat in &self.config.i18n.catalogs {
            let full = self.root.join(&cat.path);
            if !full.is_file() {
                continue;
            }
            let raw = fs::read_to_string(&full)
                .map_err(|e| format!("failed to read {}: {}", cat.path, e))?;
            catalogs.push((full, cat.path.clone(), raw));
        }

        // Collect all stale candidate keys so we only scan Swift sources if needed
        let mut candidates: HashSet<String> = HashSet::new();
        for (_, cat_rel, raw) in &catalogs {
            if let Ok(json) = parse_json(raw) {
                if let Some(strings) = json.get("strings").and_then(|v| v.as_object()) {
                    for (k, v) in strings {
                        if !k.contains('%')
                            && v.get("extractionState").and_then(|s| s.as_str()) == Some("stale")
                        {
                            candidates.insert(k.clone());
                        }
                    }
                }
            } else {
                return Err(format!("invalid JSON in {}", cat_rel));
            }
        }

        let mut live_keys = HashSet::new();
        if !candidates.is_empty() {
            let src_files = discover_swift_files(
                &self.root,
                &self.config.project.sources,
                &self.config.project.exclude,
            );
            for path in src_files {
                let Ok(content) = fs::read_to_string(&path) else {
                    continue;
                };
                for tok in lex_swift(&content) {
                    if tok.kind == TokenKind::StringSegment {
                        let text = tok.text(&content);
                        if candidates.contains(text) {
                            live_keys.insert(text.to_string());
                        }
                    }
                }
            }
        }

        let mut all_stats = Vec::new();
        for (full, cat_rel, raw) in catalogs {
            let (updated, stats) = fix_catalog_json(&self.config, &cat_rel, &raw, &live_keys)?;
            fs::write(&full, updated)
                .map_err(|e| format!("failed to write {}: {}", cat_rel, e))?;
            all_stats.push(stats);
        }
        Ok(all_stats)
    }

    pub fn doctor(&self) -> Vec<DoctorIssue> {
        let mut issues = validate_config(&self.config);
        for cat in &self.config.i18n.catalogs {
            if !cat.path.trim().is_empty() && !self.root.join(&cat.path).is_file() {
                issues.push(DoctorIssue {
                    level: Severity::Error,
                    message: format!("catalog path does not exist: {}", cat.path),
                });
            }
        }
        for src in &self.config.project.sources {
            if src != "."
                && !src.contains('*')
                && !src.contains('?')
                && !self.root.join(src).exists()
            {
                issues.push(DoctorIssue {
                    level: Severity::Warning,
                    message: format!("configured source path does not exist: {}", src),
                });
            }
        }
        if self.config.spec.enabled {
            issues.push(DoctorIssue {
                level: Severity::Info,
                message: "spec category is enabled, but `xcodegen` subprocess checks are unavailable in Rattle std".to_string(),
            });
        }
        issues
    }
}
