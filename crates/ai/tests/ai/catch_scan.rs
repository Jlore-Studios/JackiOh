//! #7793: every `catch_unwind` in the AI's decision path, the lethal hint and the concession check
//! (#7919) counts what it swallows (§9.9): its handler calls `note_sim_panic`, or the site is named in
//! `EXEMPT` with its reason.

/// The decision-path modules, read at compile time (the crate is pure: no disk).
const MODULES: &[(&str, &str)] = &[
    ("decide.rs", include_str!("../../src/decide.rs")),
    ("skill.rs", include_str!("../../src/skill.rs")),
    ("baselines.rs", include_str!("../../src/baselines.rs")),
    ("simulate.rs", include_str!("../../src/simulate.rs")),
    ("evaluate.rs", include_str!("../../src/evaluate.rs")),
    ("reply.rs", include_str!("../../src/reply.rs")),
    ("candidates.rs", include_str!("../../src/candidates.rs")),
    ("lethal.rs", include_str!("../../src/lethal.rs")),
    ("unstoppable.rs", include_str!("../../src/unstoppable.rs")),
];

/// The modules that hold catches today, so the scan cannot pass by finding none.
const HOLDING: &[&str] = &[
    "decide.rs",
    "simulate.rs",
    "evaluate.rs",
    "reply.rs",
    "lethal.rs",
    "unstoppable.rs",
];

/// (file, a fragment of the catch's line, why it may swallow uncounted). Each must match exactly one site.
const EXEMPT: &[(&str, &str, &str)] = &[];

const CATCH: &str = "catch_unwind(";
const COUNT: &str = "note_sim_panic(";

/// One `catch_unwind(` call: its line and whether its handler counts.
#[derive(Debug, PartialEq)]
struct Site {
    line: usize,
    counted: bool,
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `source` with comments, strings and char literals blanked to spaces, newlines kept.
fn blank(source: &str) -> Vec<char> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = chars.clone();
    let wipe = |out: &mut Vec<char>, from: usize, to: usize| {
        for slot in out.iter_mut().take(to.min(chars.len())).skip(from) {
            if *slot != '\n' {
                *slot = ' ';
            }
        }
    };
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Not inside an identifier, a `b` prefix (b"…", br"…", b'…') aside.
        let starts =
            i == 0 || !is_ident(chars[i - 1]) || chars[i - 1] == 'b' && (i < 2 || !is_ident(chars[i - 2]));
        if c == '/' && at(i + 1) == '/' {
            let end = (i..chars.len())
                .find(|&j| chars[j] == '\n')
                .unwrap_or(chars.len());
            wipe(&mut out, i, end);
            i = end;
        } else if c == '/' && at(i + 1) == '*' {
            let (mut j, mut depth) = (i + 2, 1);
            while j < chars.len() && depth > 0 {
                if chars[j] == '/' && at(j + 1) == '*' {
                    depth += 1;
                    j += 2;
                } else if chars[j] == '*' && at(j + 1) == '/' {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            wipe(&mut out, i, j);
            i = j;
        } else if c == 'r' && starts {
            let hashes = (i + 1..chars.len()).take_while(|&j| chars[j] == '#').count();
            if at(i + 1 + hashes) != '"' {
                i += 1;
                continue;
            }
            let close: String = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let close: Vec<char> = close.chars().collect();
            let mut j = i + 2 + hashes;
            while j < chars.len() && chars[j..].get(..close.len()) != Some(&close[..]) {
                j += 1;
            }
            let end = (j + close.len()).min(chars.len());
            wipe(&mut out, i, end);
            i = end;
        } else if c == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            wipe(&mut out, i, j + 1);
            i = j + 1;
        } else if c == '\'' && starts {
            // A char literal ('x', '\n', '}'), not a lifetime or a label ('a, '_, 'static).
            let end = if at(i + 1) == '\\' {
                (i + 3..chars.len()).find(|&j| chars[j] == '\'').map(|j| j + 1)
            } else if at(i + 2) == '\'' {
                Some(i + 3)
            } else {
                None
            };
            match end {
                Some(end) => {
                    wipe(&mut out, i, end);
                    i = end;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    out
}

fn find(haystack: &[char], needle: &str, from: usize) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (from..haystack.len())
        .find(|&i| haystack[i..].starts_with(&needle) && (i == 0 || !is_ident(haystack[i - 1])))
}

/// The catches of `source` before its first `#[cfg(test)]`. A catch's handler runs to the next catch or
/// the close of the innermost block holding it, whichever comes first.
fn sites(source: &str) -> Vec<Site> {
    let mut code = blank(source);
    if let Some(cut) = find(&code, "#[cfg(test)]", 0) {
        code.truncate(cut);
    }
    let mut found = Vec::new();
    let mut next = find(&code, CATCH, 0);
    while let Some(start) = next {
        next = find(&code, CATCH, start + 1);
        let mut depth = 0usize;
        let mut close = code.len();
        for (j, c) in code.iter().enumerate().skip(start) {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    close = j;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        let end = next.map_or(close, |next| next.min(close));
        found.push(Site {
            line: code[..start].iter().filter(|c| **c == '\n').count() + 1,
            counted: find(&code[..end], COUNT, start).is_some(),
        });
    }
    found
}

#[test]
fn every_decision_path_catch_counts_what_it_swallows() {
    let mut offenders = Vec::new();
    let mut exempt_hits = vec![0; EXEMPT.len()];
    for (file, source) in MODULES {
        let found = sites(source);
        assert!(
            !HOLDING.contains(file) || !found.is_empty(),
            "{file}: the scan found no catch_unwind"
        );
        for site in found.iter().filter(|site| !site.counted) {
            let text = source.lines().nth(site.line - 1).unwrap_or("").trim();
            let exemption = EXEMPT
                .iter()
                .position(|(exempt_file, fragment, _)| exempt_file == file && text.contains(fragment));
            match exemption {
                Some(index) => exempt_hits[index] += 1,
                None => offenders.push(format!("{file}:{}: {text}", site.line)),
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "catch_unwind sites whose handler never calls note_sim_panic (count it, or name it in EXEMPT):\n{}",
        offenders.join("\n")
    );
    for ((file, fragment, _), hits) in EXEMPT.iter().zip(exempt_hits) {
        assert_eq!(
            hits, 1,
            "the exemption {file} `{fragment}` must match exactly one uncounted site"
        );
    }
}

#[test]
fn the_catch_scan_flags_a_silent_catch_on_samples() {
    let silent = "fn a() {\n    let x = catch_unwind(AssertUnwindSafe(|| f())).unwrap_or(None);\n}\n";
    assert_eq!(
        sites(silent),
        vec![Site {
            line: 2,
            counted: false
        }]
    );

    let counted = "fn a() {\n    catch_unwind(AssertUnwindSafe(|| f())).unwrap_or_else(|p| {\n        note_sim_panic(c, p.as_ref());\n        false\n    })\n}\n";
    assert_eq!(
        sites(counted),
        vec![Site {
            line: 2,
            counted: true
        }]
    );

    // The old `decide_in`: the first catch returns uncounted, the count after the second is not its own.
    let two = "fn a() {\n    match catch_unwind(AssertUnwindSafe(|| t())) {\n        Ok(true) => {}\n        _ => return None,\n    }\n    let o = catch_unwind(AssertUnwindSafe(|| p()));\n    o.unwrap_or_else(|p| { note_sim_panic(&c, p.as_ref()); q() })\n}\n";
    assert_eq!(
        sites(two),
        vec![
            Site {
                line: 2,
                counted: false
            },
            Site {
                line: 6,
                counted: true
            }
        ]
    );

    // A count past the close of the catch's own block is not its own.
    let outside = "fn a() {\n    {\n        catch_unwind(f);\n    }\n    note_sim_panic(c, p);\n}\n";
    assert_eq!(
        sites(outside),
        vec![Site {
            line: 3,
            counted: false
        }]
    );

    // Braces and names inside strings, char literals and comments neither close a block nor count.
    let lexed = "fn a<'x>(s: &'x str) {\n    let o = catch_unwind(AssertUnwindSafe(|| {\n        let b = '}';\n        let y = b'}';\n        let e = '\\'';\n        let s = \"}} {index} note_sim_panic(\";\n        let r = r#\"} \"note_sim_panic(\" }\"#;\n        // note_sim_panic(\n        /* } note_sim_panic( */\n        'outer: loop { break 'outer; }\n        g()\n    }));\n    note_sim_panic(c, p);\n}\n";
    assert_eq!(
        sites(lexed),
        vec![Site {
            line: 2,
            counted: true
        }]
    );
    let lexed_silent = lexed.replace("    note_sim_panic(c, p);\n", "");
    assert_eq!(
        sites(&lexed_silent),
        vec![Site {
            line: 2,
            counted: false
        }]
    );

    // An import and a test module are not sites.
    let skipped = "use std::panic::{AssertUnwindSafe, catch_unwind};\n#[cfg(test)]\nmod tests {\n    fn t() { catch_unwind(f); }\n}\n";
    assert_eq!(sites(skipped), Vec::new());
}
