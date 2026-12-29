// Copyright 2026 Rui Valente
// SPDX-License-Identifier: MIT

//! Zero-dependency CLI argument parser for `valint` (Rattle edition).

use valint_core::diagnostic::Category;
use valint_core::format::OutputFormat;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Check,
    Fix,
    Doctor,
    Init,
    Rules,
    Help,
    Version,
}

#[derive(Debug, Clone)]
pub struct CliArgs {
    pub command: Command,
    pub root: String,
    pub config: Option<String>,
    pub format: OutputFormat,
    pub only: Vec<Category>,
    pub skip: Vec<Category>,
    pub strict: bool,
    pub stdin: bool,
    pub stdin_filename: String,
    pub use_color: bool,
    pub force: bool,
    pub yes: bool,
    pub extra_paths: Vec<String>,
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            command: Command::Check,
            root: ".".to_string(),
            config: None,
            format: OutputFormat::Cli,
            only: Vec::new(),
            skip: Vec::new(),
            strict: false,
            stdin: false,
            stdin_filename: "stdin.swift".to_string(),
            use_color: std::env::var_os("NO_COLOR").is_none(),
            force: false,
            yes: false,
            extra_paths: Vec::new(),
        }
    }
}

fn parse_categories_csv(raw: &str, flag: &str) -> Result<Vec<Category>, String> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let cat = Category::parse(p)
            .ok_or_else(|| format!("unknown category `{}` in {}", p, flag))?;
        if !out.contains(&cat) {
            out.push(cat);
        }
    }
    Ok(out)
}

fn next_value(args: &[String], idx: &mut usize, flag: &str) -> Result<String, String> {
    if *idx + 1 >= args.len() {
        return Err(format!("missing value for {}", flag));
    }
    *idx += 1;
    Ok(args[*idx].clone())
}

/// Parses raw process arguments (excluding argv[0]).
pub fn parse_args(args: &[String]) -> Result<CliArgs, String> {
    let mut parsed = CliArgs::default();
    let mut saw_subcommand = false;
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();

        if !saw_subcommand && !arg.starts_with('-') {
            saw_subcommand = true;
            match arg {
                "check" => parsed.command = Command::Check,
                "fix" => parsed.command = Command::Fix,
                "doctor" => parsed.command = Command::Doctor,
                "init" => parsed.command = Command::Init,
                "rules" => parsed.command = Command::Rules,
                "help" => parsed.command = Command::Help,
                "version" => parsed.command = Command::Version,
                other => {
                    if let Some(cat) = Category::parse(other) {
                        parsed.command = Command::Check;
                        if !parsed.only.contains(&cat) {
                            parsed.only.push(cat);
                        }
                    } else {
                        return Err(format!("unknown subcommand `{}` (try `--help`)", other));
                    }
                }
            }
            i += 1;
            continue;
        }

        if let Some(val) = arg.strip_prefix("--format=") {
            parsed.format = OutputFormat::parse(val)
                .ok_or_else(|| format!("unknown output format `{}`", val))?;
        } else if arg == "--format" || arg == "-f" {
            let val = next_value(args, &mut i, arg)?;
            parsed.format = OutputFormat::parse(&val)
                .ok_or_else(|| format!("unknown output format `{}`", val))?;
        } else if let Some(val) = arg.strip_prefix("--only=") {
            parsed.only.extend(parse_categories_csv(val, "--only")?);
        } else if arg == "--only" {
            let val = next_value(args, &mut i, arg)?;
            parsed.only.extend(parse_categories_csv(&val, "--only")?);
        } else if let Some(val) = arg.strip_prefix("--skip=") {
            parsed.skip.extend(parse_categories_csv(val, "--skip")?);
        } else if arg == "--skip" {
            let val = next_value(args, &mut i, arg)?;
            parsed.skip.extend(parse_categories_csv(&val, "--skip")?);
        } else if let Some(val) = arg.strip_prefix("--config=") {
            parsed.config = Some(val.to_string());
        } else if arg == "--config" || arg == "-c" {
            parsed.config = Some(next_value(args, &mut i, arg)?);
        } else if let Some(val) = arg.strip_prefix("--root=") {
            parsed.root = val.to_string();
        } else if arg == "--root" || arg == "-r" {
            parsed.root = next_value(args, &mut i, arg)?;
        } else if let Some(val) = arg.strip_prefix("--stdin-filename=") {
            parsed.stdin_filename = val.to_string();
        } else if arg == "--stdin-filename" {
            parsed.stdin_filename = next_value(args, &mut i, arg)?;
        } else if arg == "--stdin" {
            parsed.stdin = true;
        } else if arg == "--strict" {
            parsed.strict = true;
        } else if arg == "--color" {
            parsed.use_color = true;
        } else if arg == "--no-color" {
            parsed.use_color = false;
        } else if arg == "--force" {
            parsed.force = true;
        } else if arg == "--yes" || arg == "-y" {
            parsed.yes = true;
        } else if arg == "--help" || arg == "-h" {
            parsed.command = Command::Help;
            return Ok(parsed);
        } else if arg == "--version" || arg == "-V" {
            parsed.command = Command::Version;
            return Ok(parsed);
        } else if arg == "--" {
            i += 1;
            while i < args.len() {
                parsed.extra_paths.push(args[i].clone());
                i += 1;
            }
            break;
        } else if arg.starts_with('-') {
            return Err(format!("unknown flag `{}` (try `--help`)", arg));
        } else {
            parsed.extra_paths.push(arg.to_string());
        }

        i += 1;
    }

    Ok(parsed)
}

pub fn help_text() -> &'static str {
    "valint (Rattle edition) — fast, configurable multi-category Swift & Xcode linter

USAGE:
  valint [COMMAND] [OPTIONS] [PATHS...]

COMMANDS:
  check       Run all enabled lint categories (default)
  fix         Auto-fix `.xcstrings` localization catalogs (exact Xcode JSON format)
  doctor      Validate `.valintconfig` paths, rule names, and settings
  init        Create a starter `.valintconfig` by scanning the project layout
  rules       List all 55 built-in rules (supports --format json)
  <category>  Run a single category (design, i18n, strings, logs, swift, numbers, tests, a11y)

OPTIONS:
  -f, --format <FMT>         cli | xcode | json | github | summary | sarif
      --only <CATS>          Comma-separated categories to run
      --skip <CATS>          Comma-separated categories to skip
      --strict               Treat warnings as failures (exit code 1)
  -c, --config <PATH>        Explicit path to `.valintconfig`
  -r, --root <PATH>          Project root directory (default: `.`)
      --stdin                Lint Swift source read from standard input
      --stdin-filename <P>   Virtual filename for `--stdin` (default: stdin.swift)
      --color / --no-color   Force or disable ANSI color output
      --force                Overwrite existing `.valintconfig` during `init`
  -y, --yes                  Non-interactive defaults during `init`
  -h, --help                 Show this help message
  -V, --version              Show version information

EXIT CODES:
  0  Clean (and always 0 when `--format xcode` is used)
  1  Lint, doctor, or init failure
  2  CLI usage or config parse error
"
}
