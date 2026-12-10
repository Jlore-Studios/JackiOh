//! #1505, #3093: the browser module (`crates/wasm`, wasm-bindgen) and the C module (`crates/wasm/c`, a plain
//! `wasm32-unknown-unknown` link, the module a Roblox port translates, #2898) wrap one set of bodies in
//! `jackioh-wasm-core`, so a binding cannot be added to one and forgotten in the other.
//!
//! One rule, no list of bindings: the C module exports every binding the browser module binds, and nothing
//! else but `C_ONLY`, its memory interface. Each shared binding also takes the same logical inputs in the
//! same order: each browser `&str` is one pointer-plus-length pair there under the same name, every other
//! input is one to one under the same name. A new binding goes in `crates/wasm/src/lib.rs`
//! (`#[wasm_bindgen]`), `crates/wasm/c/src/lib.rs` (`#[unsafe(no_mangle)]`) and `crates/wasm/c/src/tests.rs`;
//! this file needs no edit. It uses `std` only and reads files at run time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What only the C module exports: its memory interface, since a non-JavaScript host reads and writes the
/// module's memory itself.
const C_ONLY: &[(&str, &str)] = &[
    ("jackioh_alloc", C_MEMORY),
    ("jackioh_free", C_MEMORY),
    ("jackioh_result_ptr", C_MEMORY),
    ("jackioh_result_len", C_MEMORY),
];

const C_MEMORY: &str = "the C module's memory interface (`crates/wasm/c/README.md`)";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|_| panic!("cannot read {path}"))
}

/// A binding input's logical kind. The browser side spells text as `&str`; the C side spells it as one
/// `*const u8` pointer plus one `usize` length, and every other input matches one to one. Only the
/// parameter's type text decides the kind, never its name; names compare separately in
/// `signature_problems`, so reordering same-shaped inputs still fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParamKind {
    Text,
    Ptr,
    Len,
    F64,
    U32,
}

/// One binding input: its name and its logical kind.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Param {
    name: String,
    kind: ParamKind,
}

fn classify(ty: &str, attribute: &str) -> ParamKind {
    if ty.contains("&str") {
        ParamKind::Text
    } else if ty.contains("*const u8") || ty.contains("*mut u8") {
        // `*mut u8` only appears in `C_ONLY`'s memory interface, which the signature pass skips;
        // it maps here so classifying every export still holds on the real files.
        ParamKind::Ptr
    } else if ty.contains("usize") {
        ParamKind::Len
    } else if ty.contains("f64") {
        ParamKind::F64
    } else if ty.contains("u32") {
        ParamKind::U32
    } else {
        panic!("unrecognized parameter type `{ty}` after {attribute}")
    }
}

/// The functions a module binds with their inputs' names and logical kinds: for each line that trims to
/// `attribute`, the `fn` name on the next line and the parameter list the `(` there opens, joined across
/// lines until it closes at depth zero.
fn exported(source: &str, attribute: &str) -> BTreeMap<String, Vec<Param>> {
    let lines: Vec<&str> = source.lines().collect();
    let mut bindings = BTreeMap::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == attribute {
            let next = lines
                .get(index + 1)
                .unwrap_or_else(|| panic!("{attribute} at line {} has no next line", index + 1));
            let at = next
                .find("fn ")
                .unwrap_or_else(|| panic!("no `fn ` after {attribute} at line {}", index + 2));
            let rest = &next[at + "fn ".len()..];
            let end = rest
                .find('(')
                .unwrap_or_else(|| panic!("no `(` after {attribute} at line {}", index + 2));
            let name = rest[..end].trim().to_owned();
            let mut params = String::new();
            let mut depth = 0usize;
            let mut seen_open = false;
            let mut closed = false;
            'list: for (lineno, decl_line) in lines.iter().enumerate().skip(index + 1) {
                let from = if lineno == index + 1 {
                    at + "fn ".len() + end
                } else {
                    0
                };
                for ch in decl_line[from..].chars() {
                    if !seen_open {
                        if ch == '(' {
                            seen_open = true;
                            depth = 1;
                        }
                        continue;
                    }
                    if ch == '(' {
                        depth += 1;
                    }
                    if ch == ')' {
                        depth -= 1;
                        if depth == 0 {
                            closed = true;
                            break 'list;
                        }
                    }
                    params.push(ch);
                }
                params.push(' ');
            }
            if !closed {
                panic!("no `)` after {attribute} at line {}", index + 2);
            }
            let mut inputs = Vec::new();
            for item in split_top_level(&params) {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                let colon = item
                    .find(':')
                    .unwrap_or_else(|| panic!("no `:` after {attribute} at line {}", index + 2));
                inputs.push(Param {
                    name: item[..colon].trim().to_owned(),
                    kind: classify(item[colon + 1..].trim(), attribute),
                });
            }
            bindings.insert(name, inputs);
        }
    }
    bindings
}

/// Split on commas at nesting depth zero, so a comma inside brackets would not split an input.
fn split_top_level(params: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (offset, ch) in params.char_indices() {
        match ch {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(&params[start..offset]);
                start = offset + 1;
            }
            _ => {}
        }
    }
    items.push(&params[start..]);
    items
}

/// The C shape a browser signature must match: each `&str` is one pointer-plus-length pair there,
/// every other input is one to one, order kept.
fn expected_c_shape(normal: &[Param]) -> Vec<ParamKind> {
    let mut shape = Vec::new();
    for param in normal {
        match param.kind {
            ParamKind::Text => shape.extend([ParamKind::Ptr, ParamKind::Len]),
            ParamKind::F64 => shape.push(ParamKind::F64),
            ParamKind::U32 => shape.push(ParamKind::U32),
            ParamKind::Ptr | ParamKind::Len => {
                panic!("a browser binding takes a raw pointer or length, which has no C twin")
            }
        }
    }
    shape
}

/// One logical name per browser input: each input's own name. A leading underscore never counts
/// (`deadline_ms` vs `_deadline_ms`).
fn browser_names(normal: &[Param]) -> Vec<String> {
    normal
        .iter()
        .map(|param| param.name.trim_start_matches('_').to_owned())
        .collect()
}

/// One logical name per C input: each pointer-plus-length pair's shared base (its `_ptr` / `_len`
/// suffixes never count: `call` vs `call_ptr`), every other input its own name. A leading underscore
/// never counts, as on the browser side.
fn c_names(c: &[Param]) -> Vec<String> {
    let mut names = Vec::new();
    let mut index = 0;
    while index < c.len() {
        let base = c[index].name.trim_start_matches('_');
        if c[index].kind == ParamKind::Ptr && c.get(index + 1).is_some_and(|next| next.kind == ParamKind::Len)
        {
            names.push(base.strip_suffix("_ptr").unwrap_or(base).to_owned());
            index += 2;
        } else {
            names.push(base.to_owned());
            index += 1;
        }
    }
    names
}

/// Both sides' count in logical inputs: one `&str` (browser) or one pointer-plus-length pair (C) is one
/// input, every other input is one.
fn logical_len(shape: &[Param]) -> usize {
    let mut len = 0;
    let mut index = 0;
    while index < shape.len() {
        if shape[index].kind == ParamKind::Ptr
            && shape
                .get(index + 1)
                .is_some_and(|next| next.kind == ParamKind::Len)
        {
            index += 2;
        } else {
            index += 1;
        }
        len += 1;
    }
    len
}

fn describe(kind: ParamKind) -> &'static str {
    match kind {
        ParamKind::Text => "`&str`",
        ParamKind::Ptr => "a pointer (`*const u8`)",
        ParamKind::Len => "a length (`usize`)",
        ParamKind::F64 => "`f64`",
        ParamKind::U32 => "`u32`",
    }
}

/// One message when a binding both modules share takes different logical inputs in each: a different
/// count, a different kind at some position, or a different name at some logical position (a reorder of
/// same-shaped inputs). Return types never count: the browser answers `Result<_, JsError>` / `bool` / `()`
/// where the C side answers `i32` or pointers.
fn signature_problems(name: &str, normal: &[Param], c: &[Param]) -> Option<String> {
    let kinds: Vec<ParamKind> = c.iter().map(|param| param.kind).collect();
    let expected = expected_c_shape(normal);
    if expected.len() != kinds.len() {
        return Some(format!(
            "`{name}` takes {} logical inputs in `crates/wasm/src/lib.rs` but {} in \
             `crates/wasm/c/src/lib.rs` (each `&str` matching one pointer-plus-length pair): \
             bind it with the same inputs in both, or list a deliberate divergence with its reason",
            logical_len(normal),
            logical_len(c),
        ));
    }
    for (position, (want, got)) in expected.iter().zip(kinds.iter()).enumerate() {
        if want != got {
            return Some(format!(
                "`{name}` input {} is {} in `crates/wasm/src/lib.rs` but {} in \
                 `crates/wasm/c/src/lib.rs`: bind it with the same inputs in both, or list a \
                 deliberate divergence with its reason",
                position + 1,
                describe(*want),
                describe(*got),
            ));
        }
    }
    let want_names = browser_names(normal);
    let got_names = c_names(c);
    for (position, (want, got)) in want_names.iter().zip(got_names.iter()).enumerate() {
        if want != got {
            return Some(format!(
                "`{name}` input {} is `{want}` in `crates/wasm/src/lib.rs` but `{got}` in \
                 `crates/wasm/c/src/lib.rs`: bind it with the same inputs in both, or list a \
                 deliberate divergence with its reason",
                position + 1,
            ));
        }
    }
    None
}

fn normal_exports() -> BTreeMap<String, Vec<Param>> {
    exported(&read("crates/wasm/src/lib.rs"), "#[wasm_bindgen]")
}

fn c_exports() -> BTreeMap<String, Vec<Param>> {
    exported(&read("crates/wasm/c/src/lib.rs"), "#[unsafe(no_mangle)]")
}

/// One message per difference: a browser binding the C module lacks, a C export `C_ONLY` does not name,
/// a `C_ONLY` name that no longer holds, and a shared binding whose logical inputs differ.
fn parity_problems(normal: &BTreeMap<String, Vec<Param>>, c: &BTreeMap<String, Vec<Param>>) -> Vec<String> {
    let c_only: BTreeSet<&str> = C_ONLY.iter().map(|(name, _)| *name).collect();
    let mut problems = Vec::new();
    for name in normal.keys() {
        if !c.contains_key(name) {
            problems.push(format!(
                "`{name}` is bound in crates/wasm/src/lib.rs but the C module does not export it: \
                 export it in crates/wasm/c/src/lib.rs (and crates/wasm/c/src/tests.rs's test of it), \
                 or drop the binding"
            ));
        }
    }
    for name in c.keys() {
        if !normal.contains_key(name) && !c_only.contains(name.as_str()) {
            problems.push(format!(
                "`{name}` is exported in crates/wasm/c/src/lib.rs only: bind it in \
                 crates/wasm/src/lib.rs too, or list it in C_ONLY with the reason"
            ));
        }
    }
    for (name, _) in C_ONLY {
        if !c.contains_key(*name) {
            problems.push(format!(
                "`{name}` is listed in C_ONLY but crates/wasm/c/src/lib.rs does not export it"
            ));
        }
    }
    for (name, inputs) in normal {
        if c_only.contains(name.as_str()) {
            continue;
        }
        if let Some(other) = c.get(name)
            && let Some(problem) = signature_problems(name, inputs, other)
        {
            problems.push(problem);
        }
    }
    problems
}

#[test]
fn the_c_module_exports_every_browser_binding_and_its_memory_interface_alone() {
    let problems = parity_problems(&normal_exports(), &c_exports());
    assert!(problems.is_empty(), "export parity:\n{}", problems.join("\n"));
}

#[test]
fn a_browser_binding_the_c_module_lacks_fails_parity() {
    let text = read("crates/wasm/src/lib.rs") + "\n#[wasm_bindgen]\npub fn only_here() {}\n";
    let normal = exported(&text, "#[wasm_bindgen]");
    let problems = parity_problems(&normal, &c_exports());
    assert!(
        problems.iter().any(|problem| problem.contains("only_here")),
        "expected a parity problem for only_here, got: {problems:?}"
    );
}

#[test]
fn a_c_export_the_browser_module_lacks_fails_parity() {
    let text =
        read("crates/wasm/c/src/lib.rs") + "\n#[unsafe(no_mangle)]\npub extern \"C\" fn only_here() {}\n";
    let c = exported(&text, "#[unsafe(no_mangle)]");
    let problems = parity_problems(&normal_exports(), &c);
    assert!(
        problems.iter().any(|problem| problem.contains("only_here")),
        "expected a parity problem for only_here, got: {problems:?}"
    );
}

#[test]
fn a_browser_binding_with_an_extra_text_input_fails_parity_naming_it() {
    let text = read("crates/wasm/src/lib.rs").replacen(
        "pub fn seat_to_act(state_json: &str)",
        "pub fn seat_to_act(state_json: &str, extra_json: &str)",
        1,
    );
    assert!(
        text.contains("extra_json"),
        "the scratch extra input did not land in seat_to_act"
    );
    let normal = exported(&text, "#[wasm_bindgen]");
    let problems = parity_problems(&normal, &c_exports());
    assert!(
        problems.iter().any(|problem| problem.contains("seat_to_act")),
        "expected a parity problem for seat_to_act, got: {problems:?}"
    );
    let clean = parity_problems(&normal_exports(), &c_exports());
    assert!(
        clean.iter().all(|problem| !problem.contains("seat_to_act")),
        "reverting the extra input should clear seat_to_act, got: {clean:?}"
    );
}

#[test]
fn swapped_text_inputs_fail_parity() {
    // Two `&str` inputs traded places: the kinds still match in every position, but the names no
    // longer line up with the C side's pointer-plus-length pairs.
    let text = read("crates/wasm/src/lib.rs").replacen(
        "pub fn run_check_setup(setup_json: &str, unlocks_json: &str, content_json: &str)",
        "pub fn run_check_setup(unlocks_json: &str, setup_json: &str, content_json: &str)",
        1,
    );
    assert!(
        text.contains("pub fn run_check_setup(unlocks_json: &str, setup_json: &str, content_json: &str)"),
        "the scratch swap did not land in run_check_setup"
    );
    let normal = exported(&text, "#[wasm_bindgen]");
    let problems = parity_problems(&normal, &c_exports());
    assert!(
        problems.iter().any(|problem| problem.contains("run_check_setup")),
        "expected a parity problem for run_check_setup, got: {problems:?}"
    );
    let clean = parity_problems(&normal_exports(), &c_exports());
    assert!(
        clean.iter().all(|problem| !problem.contains("run_check_setup")),
        "reverting the swap should clear run_check_setup, got: {clean:?}"
    );
}

#[test]
fn swapped_c_pairs_fail_parity() {
    // The C-side mirror: two pointer-plus-length pairs traded places, so the pair bases no longer
    // line up with the browser side's `&str` names.
    let text = read("crates/wasm/c/src/lib.rs").replacen(
        "pub extern \"C\" fn run_check_setup(\n    setup_json_ptr: *const u8,\n    setup_json_len: usize,\n    unlocks_json_ptr: *const u8,\n    unlocks_json_len: usize,",
        "pub extern \"C\" fn run_check_setup(\n    unlocks_json_ptr: *const u8,\n    unlocks_json_len: usize,\n    setup_json_ptr: *const u8,\n    setup_json_len: usize,",
        1,
    );
    assert!(
        text.contains("unlocks_json_ptr: *const u8,\n    unlocks_json_len: usize,\n    setup_json_ptr"),
        "the scratch swap did not land in run_check_setup"
    );
    let c = exported(&text, "#[unsafe(no_mangle)]");
    let problems = parity_problems(&normal_exports(), &c);
    assert!(
        problems.iter().any(|problem| problem.contains("run_check_setup")),
        "expected a parity problem for run_check_setup, got: {problems:?}"
    );
    let clean = parity_problems(&normal_exports(), &c_exports());
    assert!(
        clean.iter().all(|problem| !problem.contains("run_check_setup")),
        "reverting the swap should clear run_check_setup, got: {clean:?}"
    );
}

#[test]
fn a_c_binding_with_an_extra_input_fails_parity_naming_it() {
    let text = read("crates/wasm/c/src/lib.rs").replacen(
        "pub extern \"C\" fn seat_to_act(state_json_ptr: *const u8, state_json_len: usize)",
        "pub extern \"C\" fn seat_to_act(state_json_ptr: *const u8, state_json_len: usize, \
         extra_ptr: *const u8, extra_len: usize)",
        1,
    );
    assert!(
        text.contains("extra_ptr"),
        "the scratch extra pair did not land in seat_to_act"
    );
    let c = exported(&text, "#[unsafe(no_mangle)]");
    let problems = parity_problems(&normal_exports(), &c);
    assert!(
        problems.iter().any(|problem| problem.contains("seat_to_act")),
        "expected a parity problem for seat_to_act, got: {problems:?}"
    );
    let clean = parity_problems(&normal_exports(), &c_exports());
    assert!(
        clean.iter().all(|problem| !problem.contains("seat_to_act")),
        "reverting the extra pair should clear seat_to_act, got: {clean:?}"
    );
}

#[test]
fn the_accepted_but_ignored_deadlines_still_pass() {
    // The C side accepts each deadline as `f64` in the same position and ignores it (no clock), so the
    // shape comparison holds them green by construction; bodies are never compared.
    let problems = parity_problems(&normal_exports(), &c_exports());
    for name in ["ai_decide", "lethal_hint", "bot_decide"] {
        assert!(
            problems.iter().all(|problem| !problem.contains(name)),
            "expected no parity problem for {name}, got: {problems:?}"
        );
    }
}

/// The C module is one plain `wasm32-unknown-unknown` link with an empty import section (#3093).
/// `scripts/build-wasm.sh` checks the built module's imports (`JACKIOH_WASM_C=1`, which ci.yml's
/// `web (wasm module)` job sets); this holds the sources to the same, where no build runs.
#[test]
fn the_c_module_imports_nothing_from_the_host() {
    // Comments may name what the module avoids; code and manifest lines may not.
    let code = |path: &str, comment: &str| -> String {
        read(path)
            .lines()
            .filter(|line| !line.trim_start().starts_with(comment))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let manifest = code("crates/wasm/c/Cargo.toml", "#");
    for banned in ["wasm-bindgen", "js-sys", "console_error_panic_hook", "wasi"] {
        assert!(
            !manifest.to_lowercase().contains(banned),
            "crates/wasm/c/Cargo.toml names {banned}, which the C module may not take"
        );
    }
    let source = code("crates/wasm/c/src/lib.rs", "//");
    for banned in [
        "extern \"C\" {",
        "wasm_bindgen",
        "js_sys",
        "SystemTime",
        "Instant::now",
    ] {
        assert!(
            !source.contains(banned),
            "crates/wasm/c/src/lib.rs uses {banned}, which the C module may not"
        );
    }
}
