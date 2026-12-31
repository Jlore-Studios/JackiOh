# `jackioh-scans`

The repository's text scans: the structural checks that read the tree and need no build of the game
(docs/v0.3.0/SURFACE.md §0). `tests/acceptance.rs`'s header lists each with its issue or ruling.

**It links no JackiOh crate**, only `serde_json`, so it compiles in seconds where the tools' tests take minutes.
That is why CI's `rust (scans)` runs all of it for every change past the skip list, and why
`scripts/ci-scope.sh` names no file for a scan (#9544). `scans_links_no_jackioh_crate` holds it.

- A new scan goes in `tests/acceptance.rs`. One that needs the built `jackioh`, or a value only a crate can
  give, goes in that crate's tests: the tools' are in `crates/tools/tests/tree.rs`.
- `src/lib.rs` holds what those tests share with the scans: a scratch git repository (`TempRepo`) and the
  readers of Rust source.
- `src/sentences.rs` is the scan of the sentences the engine and the cards write (R10100000), over `src/literals.rs`'s
  string literals; `src/sentence_rules.rs` lists what no player reads, each row with its reason.
- The tests need `git`, `cargo` (`cargo metadata` and one clippy run, no build of the workspace) and
  `shellcheck`, which `shell_scripts_pass_shellcheck` runs at warning level over every tracked shell script
  outside `bot/`, `.github/`, `.harness/` and `.squishy/` (#6298).

```
cargo test -p jackioh-scans
```
