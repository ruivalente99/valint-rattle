# AGENTS.md

Engineering guide for **`valint-rattle`** — the Rattle rewrite of `valint` (zero external dependencies, Bazel workspace, hybrid pure Rattle + AnTT specs + Rust dialect).

## Repository Map

| Path | Responsibility |
| --- | --- |
| `MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bazelversion` | Bazel workspace referencing `@rattle` at `../rattle/rattle` |
| `core/BUILD.bazel` | `rattle_library(name = "valint_core")` |
| `core/src/lib.rt` | Pure Rattle root (`#![targets("x86_64-linux")]`) and re-exports |
| `core/src/diagnostic.rt` | Pure Rattle `Severity`, `Category`, `Diagnostic`, `ALL_RULES` (55 rules), `#[total]` contracts + `ordering::sort_diagnostics` |
| `core/src/lang.rt` | Pure Rattle ASCII contracts + Portuguese language heuristics |
| `core/src/suppressions.rt` | Inline suppression parser (`valint-ignore`, `valint-disable-next-line`, `valint-disable`, aliases, forbidden markers) |
| `core/src/lexer.rt` | Single-pass Swift lexer (comments, raw/multiline strings, nested interpolations, regex literals, numbers) |
| `core/src/glob.rt` | Zero-dependency glob matcher (`*`, `**`, `?`, `[...]`, `{a,b}`) |
| `core/src/json.rt` | Zero-dependency JSON parser, pretty printer, exact Xcode `.xcstrings` formatter (`" : "`, 2-space indent, sorted keys) |
| `core/src/toml.rt` | Zero-dependency TOML parser for `.valintconfig` |
| `core/src/config.rt` | Config structs, `parse_config`, `validate_config`, `generate_starter_config` |
| `core/src/format.rt` | `cli`, `xcode`, `json`, `github`, `summary`, and `sarif` (2.1.0) formatters |
| `core/src/checkers/*.rt` | 8 category checkers: `swift`, `design`, `i18n`, `strings`, `logs`, `numbers`, `tests`, `a11y` |
| `core/specs/*.antt` | AnTT specifications (`Diagnostic`, `Lang`, `Lexer`) |
| `core/proofs/Lib.antt` | Proof entry point (`default_tactic = grind;`) |
| `cli/BUILD.bazel` | `rattle_binary(name = "valint", o3 = True)` |
| `cli/src/main.rs` | Unconfined `.rs` root returning `u8` exit code |
| `cli/src/cli.rs` | Zero-dependency CLI argument parser |
| `cli/src/files.rs` | Recursive `.swift` / `.xcstrings` discovery and upward `.valintconfig` lookup |
| `cli/src/engine.rs` | `ValintEngine` orchestrating checks, fixing, and `doctor` |

## Non-Negotiable Invariants

1. **Zero external dependencies**: depend only on `@rattle//library/std`. Never introduce Cargo crates, proc-macros, `OnceLock`, or `std::process::Command`.
2. **Pure Rattle `Drop` discipline**: in `.rt` files without `#![dialect(Rust)]`, every non-`Copy` struct or enum must include `#[derive(Drop)]`.
3. **Single-pass Swift lexer (`core/src/lexer.rt`)**: never replace token-based scanning with raw-text heuristics.
4. **Deterministic ordering**: always sort diagnostics via `sort_diagnostics` by `(path, line, col, rule)`.
5. **Exact Xcode `.xcstrings` JSON formatting**: keep `format_xcode_json` using `" : "` separator, 2-space indentation, recursively sorted keys, and trailing `\n`.
6. **`ALL_RULES` is the single source of truth**: keep all 55 rules registered and synced with `README.md`.
7. **Exit codes**: `0` clean (and `--format xcode` always exits `0`), `1` lint/doctor/init error, `2` usage/config parse error.

## Verification

On x86-64 Linux with `anthropics/rattle` bootstrapped:

```sh
bazel run //core:valint_core.dev
bazel build //core:valint_core //cli:valint
```

On non-Linux hosts (such as macOS ARM64), run an out-of-tree `rustc` syntax/behavior harness in a scratch directory after stripping Rattle-only attributes and contract clauses. Never weaken contracts or add `proved = False` just to silence proof obligations.
