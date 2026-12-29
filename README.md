<div align="center">
  <img src="assets/banner.svg" alt="valint-rattle — valint rewritten in Rattle" width="760" />

  <p><strong>Fork of <a href="https://github.com/ruivalente99/valint">valint</a> rewritten in Anthropic's <a href="https://github.com/anthropics/rattle">Rattle</a> language — zero external dependencies, hybrid pure Rattle + AnTT specs &amp; Rust dialect.</strong></p>
</div>

---

## Overview

`valint-rattle` is a zero-dependency rewrite of **`valint`** (a fast, configurable multi-category Swift & Xcode linter) targeting [Rattle](https://github.com/anthropics/rattle) and Bazel.

Because Rattle has no external package registry, no procedural macros, and no `std::process::Command`, every parser and matcher that relied on Cargo crates in the original Rust repo has been rewritten from scratch against `@rattle//library/std`:

- **Single-pass Swift lexer** (`core/src/lexer.rt`): handles `//`, nested `/* /* */ */`, raw strings `#"..."#`, multiline strings `"""..."""`, nested interpolations `\(...)`, regex literals `/.../`, numeric literals (`0x`, `0b`, `0o`, underscores, scientific), and backtick-escaped identifiers.
- **Zero-dependency JSON parser & exact Xcode `.xcstrings` serializer** (`core/src/json.rt`): preserves Xcode's exact formatting (`" : "` key/value separator, 2-space indent, recursively sorted keys, trailing `\n`).
- **Zero-dependency TOML parser** (`core/src/toml.rt`): supports `[table]`, `[a.b]`, `[[i18n.catalogs]]`, quoted strings with escapes, booleans, integers, floats, multi-line arrays, inline tables, and `#` comments.
- **Zero-dependency glob matcher** (`core/src/glob.rt`): supports `*`, `**`, `?`, `[...]`, and `{a,b}`.
- **55 canonical rules registered** in `ALL_RULES` (`core/src/diagnostic.rt`), with deterministic `(path, line, col, rule)` sorting.
- **All 6 output formats** (`core/src/format.rt`): `cli`, `xcode`, `json`, `github`, `summary`, and `sarif` (2.1.0).
- **8 checkers ported without `regex`**: `design`, `i18n` (including `.xcstrings` auto-fixer), `strings`, `logs`, `swift`, `numbers`, `tests`, and `a11y`.
- **Inline suppressions**: `valint-ignore:`, `valint-disable-next-line`, `valint-disable`, `ignore_aliases`, and `forbidden_ignores`.
- **Full CLI** (`cli/src/main.rs`): `check`, `fix`, `doctor`, `init`, `rules`, single-category subcommands, `--stdin`, `--format`, `--only`, `--skip`, `--strict`, `--config`, `--root`, `--color` / `--no-color`, `--force`, `--yes`.

## Architecture (Hybrid Rattle + Rust Dialect)

| Path | Dialect | Role |
| --- | --- | --- |
| `core/src/lib.rt` | Pure Rattle (`#![targets("x86_64-linux")]`) | `valint_core` crate root and public re-exports |
| `core/src/diagnostic.rt` | Pure Rattle + `ordering` Rust-dialect submodule | `Severity`, `Category`, `Diagnostic`, `ALL_RULES` (55 rules), `#[total]` contracts |
| `core/src/lang.rt` | Pure Rattle + `heuristics` Rust-dialect submodule | `is_ascii_byte`, `all_ascii_bytes`, `has_portuguese_accents` contracts + PT heuristics |
| `core/src/suppressions.rt` | `#![dialect(Rust)]` | Inline suppression parser with empty-suppression contract |
| `core/src/lexer.rt` | `#![dialect(Rust)]` | Single-pass Swift lexer with span-bounds contract |
| `core/src/glob.rt` | `#![dialect(Rust)]` | Zero-dependency glob matcher |
| `core/src/json.rt` | `#![dialect(Rust)]` | JSON parser, pretty printer, exact Xcode `.xcstrings` formatter |
| `core/src/toml.rt` | `#![dialect(Rust)]` | Zero-dependency TOML parser for `.valintconfig` |
| `core/src/config.rt` | `#![dialect(Rust)]` | Config schema, parser, validator, starter config generator |
| `core/src/format.rt` | `#![dialect(Rust)]` | `cli`, `xcode`, `json`, `github`, `summary`, `sarif` renderers |
| `core/src/checkers/*.rt` | `#![dialect(Rust)]` | `swift`, `design`, `i18n`, `strings`, `logs`, `numbers`, `tests`, `a11y` |
| `core/specs/*.antt` | AnTT | Formal specifications (`Diagnostic`, `Lang`, `Lexer`) |
| `core/proofs/Lib.antt` | AnTT | Proof entry point (`default_tactic = grind;`) |
| `cli/src/*.rs` | Rust dialect (unconfined `.rs` root) | CLI parser, filesystem discovery, engine, `main() -> u8` |

## Requirements & Building with Rattle

> [!IMPORTANT]
> Upstream [`anthropics/rattle`](https://github.com/anthropics/rattle) currently supports **x86-64 Linux only** (AVX2, 16–32 GiB RAM, Bazelisk as `bazel`). There are no prebuilt releases; the Rattle compiler must be bootstrapped from source inside `../rattle/rattle`.

1. Check out and bootstrap Rattle alongside this repository (`../rattle`):
   ```sh
   git clone https://github.com/anthropics/rattle.git ../rattle
   cd ../rattle/rattle
   (cd ../antt && rustup target add x86_64-unknown-linux-musl)
   ./bootstrap.sh
   ```

2. Point Bazel at your local Rattle checkout (`MODULE.bazel` defaults to `../rattle/rattle`).

3. Check contracts & proofs incrementally:
   ```sh
   bazel run //core:valint_core.dev
   ```

4. Build and verify the full library and optimized binary:
   ```sh
   bazel build //core:valint_core //cli:valint
   ```

5. Run the binary:
   ```sh
   bazel run //cli:valint -- rules --format json
   bazel run //cli:valint -- init --root /path/to/swift-project
   bazel run //cli:valint -- doctor --root /path/to/swift-project
   bazel run //cli:valint -- check --root /path/to/swift-project
   bazel run //cli:valint -- fix --root /path/to/swift-project
   ```

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Clean run, or `--format xcode` (always exits `0` so Xcode Build Phases report inline issues cleanly) |
| `1` | Lint failure (errors, or warnings with `--strict`), `doctor` error, or `init` refusal without `--force` |
| `2` | CLI usage error or `.valintconfig` parse error |

## Known Limitations vs. Original Rust `valint`

- **Subprocess features omitted**: `git diff` filtering and `xcodegen dump` (`spec` category execution) are unavailable because Rattle's `std` cannot spawn subprocesses. The 4 `spec/*` rules remain registered in `ALL_RULES` for schema/SARIF parity, and `[spec].enabled` defaults to `false`.
- **No TTY detection (`IsTerminal`)**: color output defaults to enabled unless `NO_COLOR` is set, and can be controlled explicitly with `--color` / `--no-color`.
- **Single-threaded scanning**: Rattle `std` does not ship `rayon`, so files are scanned sequentially in deterministic sorted order.
- **No interactive TUI wizard**: `valint init` operates non-interactively by inspecting directories and `.xcstrings` files.
- **Regex config patterns**: `logs.logger_patterns`, `strings.non_ui_line_patterns`, `tests.assertion_patterns`, and `a11y.sensitive_formatters` use substring matching (with common regex escapes stripped for `logger_patterns`).
- **Proof completion**: `core/proofs/Lib.antt` starts with `default_tactic = grind;`. Because Rattle cannot run on macOS/ARM64, any remaining open proof goals must be inspected and closed on x86-64 Linux with `bazel run //core:valint_core.dev`.

## License

MIT — see [LICENSE](LICENSE). Upstream `valint`: <https://github.com/ruivalente99/valint>.
