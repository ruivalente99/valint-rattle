// Copyright 2026 Rui Valente
// SPDX-License-Identifier: MIT

//! `valint` CLI entrypoint compiled in Rattle's Rust dialect.
//!
//! Being a `.rs` root makes the binary crate unconfined so it can read files,
//! write `.xcstrings` fixes, and emit diagnostics to stdout/stderr.

mod cli;
mod engine;
mod files;

use cli::{help_text, parse_args, Command};
use engine::{CheckOptions, ValintEngine};
use files::discover_catalogs;
use std::fs;
use std::io::Read;
use std::path::Path;
use valint_core::config::{generate_starter_config, CONFIG_FILE_NAME};
use valint_core::diagnostic::{Severity, ALL_RULES};
use valint_core::format::{format_diagnostics, OutputFormat, VALINT_VERSION};
use valint_core::json::{format_pretty_json, JsonValue};

fn run_rules(format: OutputFormat) -> u8 {
    match format {
        OutputFormat::Json => {
            let items: Vec<JsonValue> = ALL_RULES
                .iter()
                .map(|r| {
                    JsonValue::Object(vec![
                        ("id".to_string(), JsonValue::String(r.id.to_string())),
                        (
                            "category".to_string(),
                            JsonValue::String(r.category.as_str().to_string()),
                        ),
                        (
                            "default_severity".to_string(),
                            JsonValue::String(r.default_severity.as_str().to_string()),
                        ),
                        (
                            "description".to_string(),
                            JsonValue::String(r.description.to_string()),
                        ),
                    ])
                })
                .collect();
            print!("{}", format_pretty_json(&JsonValue::Array(items)));
        }
        _ => {
            println!("valint built-in rules ({}):", ALL_RULES.len());
            for r in ALL_RULES {
                println!(
                    "  {:<36} {:<8} {:<8} {}",
                    r.id,
                    r.category.as_str(),
                    r.default_severity.as_str(),
                    r.description
                );
            }
        }
    }
    0
}

fn run_init(root: &Path, force: bool) -> u8 {
    let cfg_path = root.join(CONFIG_FILE_NAME);
    if cfg_path.exists() && !force {
        eprintln!(
            "valint init: {} already exists (pass --force to overwrite)",
            cfg_path.display()
        );
        return 1;
    }

    let mut sources = Vec::new();
    for candidate in &["Sources", "App", "src"] {
        if root.join(candidate).is_dir() {
            sources.push((*candidate).to_string());
        }
    }
    if sources.is_empty() {
        sources.push(".".to_string());
    }

    let mut tests = Vec::new();
    for candidate in &["Tests", "UITests"] {
        if root.join(candidate).is_dir() {
            tests.push((*candidate).to_string());
        }
    }

    let catalogs = discover_catalogs(root, &[]);
    let rendered = generate_starter_config(&sources, &tests, &catalogs);
    if let Err(e) = fs::write(&cfg_path, rendered) {
        eprintln!("valint init: failed to write {}: {}", cfg_path.display(), e);
        return 1;
    }
    println!(
        "valint init: wrote {} ({} source dirs, {} test dirs, {} catalogs)",
        cfg_path.display(),
        sources.len(),
        tests.len(),
        catalogs.len()
    );
    0
}

fn main() -> u8 {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&raw_args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("valint: {}", e);
            return 2;
        }
    };

    match args.command {
        Command::Help => {
            print!("{}", help_text());
            return 0;
        }
        Command::Version => {
            println!("valint {}", VALINT_VERSION);
            return 0;
        }
        Command::Rules => {
            return run_rules(args.format);
        }
        Command::Init => {
            return run_init(Path::new(&args.root), args.force);
        }
        Command::Doctor | Command::Check | Command::Fix => {}
    }

    let engine = match ValintEngine::from_root(Path::new(&args.root), args.config.as_deref()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("valint: {}", e);
            return 2;
        }
    };

    match args.command {
        Command::Doctor => {
            if let Some(ref cp) = engine.config_path {
                println!("valint doctor: config {}", cp.display());
            } else {
                println!("valint doctor: no .valintconfig found (using defaults)");
            }
            let issues = engine.doctor();
            let mut has_error = false;
            for issue in &issues {
                println!("[{}] {}", issue.level.cli_tag(), issue.message);
                if issue.level == Severity::Error {
                    has_error = true;
                }
            }
            if issues.is_empty() {
                println!("valint doctor: configuration OK");
            }
            if has_error {
                1
            } else {
                0
            }
        }
        Command::Fix => match engine.fix() {
            Ok(stats) => {
                for s in stats {
                    println!(
                        "fixed {}: removed {} comments, {} stale markers, synced {} twins",
                        s.path, s.removed_comments, s.removed_stale, s.synced_twins
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("valint fix: {}", e);
                1
            }
        },
        Command::Check => {
            let opts = CheckOptions {
                only: if args.only.is_empty() {
                    None
                } else {
                    Some(args.only)
                },
                skip: args.skip,
                extra_paths: args.extra_paths,
                strict: args.strict || engine.config.project.strict,
            };

            let report = if args.stdin {
                let mut buf = String::new();
                if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
                    eprintln!("valint: failed to read stdin: {}", e);
                    return 2;
                }
                engine.check_source(&args.stdin_filename, buf, &opts)
            } else {
                engine.check(&opts)
            };

            let rendered = format_diagnostics(
                &report.diagnostics,
                args.format,
                &engine.root.to_string_lossy(),
                report.files_scanned,
                report.elapsed_ms,
                args.use_color,
            );
            print!("{}", rendered);

            // Xcode format always exits 0 so Build Phases surface inline diagnostics cleanly.
            if args.format == OutputFormat::Xcode {
                0
            } else if report.has_failure(opts.strict) {
                1
            } else {
                0
            }
        }
        Command::Help | Command::Version | Command::Rules | Command::Init => 0,
    }
}
