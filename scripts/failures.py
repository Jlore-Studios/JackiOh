#!/usr/bin/env python3
"""A failed CI job's failing tests, small enough to read without its log (#6010).

    python3 scripts/failures.py --job "<the job's name>" [--ignored] [--component] [--status <job.status>] <dir>

reads every log in <dir> that a test step of `.github/workflows/super.yml` or `ci.yml` wrote there
(`… 2>&1 | tee -a "$RUNNER_TEMP/failures/<kind>.log"`), and writes `failures.json` (`--out`), which `.github/actions/failures` uploads as the artifact `failures-<slug>`. A
log's kind is its file name's first word:

  fuzz-*.log     `jackioh fuzz`'s report: each failure signature, its seeds and its message, the
                 wave from the report's header; beside them the changed cards' Duos rotation
                 (`seed N: …`), fused pairs, carried eras, the changed Battlegrounds rotation's
                 lobbies (`changed-bg-N: …`) and the changed Jlards rotation's quick-AI games
                 (`jlards AI game of seed N …`), each only with its own `reproduce:` line, as are the
                 daily Battlegrounds wave's (`fuzz-N: …`)
                 (`fuzz-duos*.log`: the Duos wave's `seed N: …` lines, with that line or without)
  cargo-*.log    `cargo test`: each failed test's full name and its panic, or the first compile error
  cypress-*.log  Cypress: each failing test's spec, title and error block, and each spec whose page died
  vitest-*.log   vitest: each failing test's file, title and error block
  gate-*.log     `jackioh gate merge`: each matchup whose wins fell short of the wins it needs

Each failure carries the command that replays it alone; a forced rotation's, a fused pair's, a
carried era's, a Battlegrounds lobby's and a quick-AI Jlards game's failure carry the report's
own `reproduce:` line (#4369). The file is text only and at most FILE_BYTES; what does not fit is counted, not shown.
With no failure found it writes nothing, and whoever reads it falls back to the job's log
(super.yml's `report`, the harness's CI fix).

A job that ran out of time ends `cancelled`, not failed (`--status cancelled`, the job's own
`job.status`): the file then starts with where it was, which is the log written last and that
log's last lines, since a job cannot read its own steps' names (super.yml's `report` adds the
step's name from the API). The failures found before the time ran out follow it.

The file is {"job": <name>, "count": <failures found>, "text": <the block>}: `text` is what the
issue and the prompt show, fenced, so super.yml's `report` and the harness
(bot/go/internal/cifail) print it as it is and never parse a log themselves.

A failed job that left no failures.json (a step before its tests failed, as a pull of postgres:16
that Docker Hub refused did in #6611, or nothing here parses its output) gets one from its log:

    python3 scripts/failures.py --job "<the job's name>" --tail <the job's log> [--step <name>] --out <file>

writes the failed step's last TAIL_LINES lines, up to the first line GitHub marks `##[error]`, as the
harness's CI fix shows such a job (bot/go/internal/cifail `Tail`). super.yml's `report` runs it on the
log it reads from the API, for each red job of its table with no block, so the night bot is never
left with a table of links it cannot open. Its `count` is 0: it names no failing test.

Beside it goes `findings.json`, {"job": <name>, "keys": [<key>, …], "more": <keys left out>}: one
key a finding, the name that lasts from one run to the next (#6077), which scripts/findings.py
keeps the report-only issue's table by. A fuzz finding's key is its wave, seed and invariant (a
fused pair's its two card ids, a carried era's its version and card, a Battlegrounds lobby's its
number, a quick-AI Jlards game's its seed); a
test's its full name and binary; the pool probe's the suite's package and the test that leans on a
roll, at the probe's one rotation; a gate's its matchup and the wins it needs. At most KEYS_BYTES,
in its own file so the block above keeps its 4 KB. `more` counts the keys that did not fit and a fuzz
signature's seeds past its twelfth, so scripts/findings.py knows the list was cut.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import sys
from pathlib import Path
from typing import Callable

#: The most a job's failures.json may hold (#6010: "capped at 4 KB a job").
FILE_BYTES = 4096
#: What the block may take of it, leaving room for the job's name and the JSON around it.
TEXT_BYTES = 3600
#: The longest one failure's detail is shown, so one long panic leaves room for the next.
DETAIL_CHARS = 900
#: The most lines of one failure's detail.
DETAIL_LINES = 12
#: The seeds one fuzz signature lists, and keys, before it says how many there are.
FUZZ_SEEDS_SHOWN = 12
#: `job.status` of a job that ran out of time, or that a person stopped.
CANCELLED = "cancelled"
#: The most findings.json may hold (#6077), and the longest one key.
KEYS_BYTES = 8192
KEY_CHARS = 140
#: The file beside failures.json that holds the keys.
KEYS_FILE = "findings.json"
#: A failed job's log with no failing test found in it (`--tail`, #6611): the most lines of it the
#: block shows, as the harness's CI fix shows one (bot/go/internal/cifail TailLines), and the most
#: characters, inside TEXT_BYTES.
TAIL_LINES = 60
TAIL_CHARS = 3000
#: The mark GitHub gives a step's error line in a job's log (cifail's errorMark): the tail ends there.
ERROR_MARK = "##[error]"
#: The features every replayed `cargo test` takes, as CLAUDE.md's Commands run the workspace.
CARGO_FEATURES = "--features jackioh-engine/testkit,jackioh-engine/ts"

ANSI = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")
#: GitHub's log prefix when a log is read back from the API (`2026-12-08T07:17:00.1234567Z `).
STAMP = re.compile(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z ?")


def clean(text: str) -> list[str]:
    return [STAMP.sub("", ANSI.sub("", line)).rstrip() for line in text.replace("\r", "").split("\n")]


def detail(lines: list[str]) -> str:
    kept = [line for line in lines if line.strip()][:DETAIL_LINES]
    text = "\n".join(kept)
    if len(text) > DETAIL_CHARS:
        text = text[: DETAIL_CHARS - 1].rstrip() + "…"
    return text


def key(text: str) -> str:
    """A finding's key: one line a Markdown table cell and a code span can hold."""
    flat = " ".join(text.replace("`", "'").replace("|", "/").split())
    return flat if len(flat) <= KEY_CHARS else flat[: KEY_CHARS - 1].rstrip() + "…"


def failure(test: str, lines: list[str], replay: str, keys: list[str] | None = None, unkeyed: int = 0) -> dict:
    """One failure of the block; `keys` are its findings' keys (#6077), none for one with no name
    of its own (a build that does not compile, a job out of time), which the job's name stands for.
    `unkeyed` counts the findings of this failure that were given no key."""
    return {"test": test.strip(), "detail": detail(lines), "replay": replay, "keys": [key(k) for k in keys or []],
            "unkeyed": unkeyed}


# ---------------------------------------------------------------------------------------------
# fuzz
# ---------------------------------------------------------------------------------------------

FUZZ_HEADER = re.compile(r"^(M4 fuzz gate|fuzz-handicap|fuzz-jlards): \d+ of \d+ seeds failed")
FUZZ_SIGNATURE = re.compile(r"^--- signature \d+/\d+ ")
DUOS_SEED = re.compile(r"^seed (\d+): (.*)$")
#: A Duos invariant failure's id, read off the error its `seed N: ` line leads with: after the step, and
#: after the duel (and seat) that broke it when one did. A later id the message quotes is not read.
DUOS_INVARIANT = re.compile(r"^at step \d+: (?:duel \d+(?: \(seat \S+\))?: )?(I\d+)\b")
#: The first lines of a fused pair's failure (fused_pairs.rs `report`) and a carried era's (carried.rs).
FUSED_PAIR = re.compile(r"^fused pair (\S+) \+ (\S+) \(seed \S+\): (.*)$")
CARRIED = re.compile(r"^carried (\S+) (\S+?)(?: \(its era through \S+\))?: (.*)$")
#: The first line of a changed Jlards rotation's quick-AI game's failure (fuzz.rs
#: `play_jlards_ai_seeds`): the fault text follows the seed, on that same line.
JLARDS_AI = re.compile(r"^jlards AI game of seed (\d+) (.*)$")
#: The first line of a Battlegrounds lobby's failure, the changed rotation's or the daily wave's
#: (battlegrounds/fuzz.rs names each fault by the lobby's seed), and the line naming the ids no lobby
#: held (fuzz.rs `bg_passed_over_line`).
BG_LOBBY = re.compile(r"^(changed-bg|fuzz)-(\d+): (.*)$")
BG_PASSED_OVER = "changed battlegrounds passed over: "
#: An invariant failure's id, read off its `message: ` line, which leads with the id and SPEC
#: reference (`message: I21 Spell reached Immune to Spells: … (§6.1, R4453000)`). The signature
#: line cannot carry it: `signature_of` blanks numbers, so `I21` reaches the report as `[invariant] IN …`.
FUZZ_INVARIANT = re.compile(r"^(I\d+)\b")
#: How much of any other signature a key holds.
FUZZ_SIGNATURE_CHARS = 60
#: The tail of a `seeds:` line that fuzz.rs `report` cut short, with the signature's true count.
FUZZ_SEEDS_TOTAL = re.compile(r"^… \((\d+) total\)$")


#: A forced rotation bucket's own replay (fuzz.rs `report` and duos_fuzz.rs `failure_report`
#: print it as `reproduce: <command>`, #4369): the triage files it instead of the synthesized one,
#: which would replay a different deal. Log text is data, so only a line that starts with our command
#: counts, and only when it names the seed, pair or era the failure files.
REPRODUCE_1V1 = "cargo jackioh fuzz --from "
REPRODUCE_DUOS = "cargo jackioh fuzz --duos "
#: The changed Jlards rotation's quick-AI replay (fuzz.rs `jlards_ai_replay`).
REPRODUCE_JLARDS = "cargo jackioh jlards-sim "
#: The lines that open a failure or a report, each ending the block before it.
BLOCK_STARTS = (DUOS_SEED, FUSED_PAIR, CARRIED, BG_LOBBY, JLARDS_AI, FUZZ_HEADER, FUZZ_SIGNATURE)


def block_after(lines: list[str], i: int) -> list[str]:
    """The lines of the block opened at lines[i], after that one."""
    end = next((j for j in range(i + 1, len(lines)) if any(start.match(lines[j]) for start in BLOCK_STARTS)),
               len(lines))
    return lines[i + 1:end]


def reproduce_line(lines: list[str], i: int, ours: Callable[[str], bool]) -> str:
    """The command of a `reproduce:` line `ours` takes in the block opened at lines[i], or ""."""
    for line in block_after(lines, i):
        body = line.strip()
        if body.startswith("reproduce: ") and ours(body[len("reproduce: "):]):
            return body[len("reproduce: "):]
    return ""


def duos_replay(lines: list[str], i: int, seed: str) -> str:
    return reproduce_line(lines, i, lambda c: c.startswith(REPRODUCE_DUOS) and f"--from {seed} " in c)


def duos_failure(seed: str, error: str, replay: str) -> dict:
    invariant = DUOS_INVARIANT.match(error)
    what = f" ({invariant.group(1)})" if invariant else ""
    return failure(f"duos wave, seed {seed}", [error], replay, [f"fuzz duos seed {seed}{what}"])


def bg_failure(lines: list[str], i: int, prefix: str, lobby: str, fault: str) -> dict | None:
    """A Battlegrounds lobby's failure, in the changed rotation or the daily wave by its seed's prefix.
    Its replay is the printed command whole, since the ids a rotation forces cannot be rebuilt from the
    fault. The passed-over ids print once, after the last lobby, so they show as context there and
    nowhere else."""
    command = f"cargo jackioh battlegrounds fuzz --seed {prefix} --from {lobby} --seeds 1"
    replay = reproduce_line(lines, i, lambda c: c == command or c.startswith(command + " "))
    if not replay:
        return None
    if prefix == "fuzz":
        return failure(f"battlegrounds wave, seed {lobby}", [fault], replay, [f"fuzz battlegrounds seed {lobby}"])
    passed = [line for line in block_after(lines, i) if line.startswith(BG_PASSED_OVER)]
    return failure(f"battlegrounds rotation, lobby {lobby}", [fault] + passed[:1], replay,
                   [f"fuzz battlegrounds lobby {lobby}"])


def changed_failure(lines: list[str], i: int) -> dict | None:
    """The changed cards' failure opened at lines[i] that the bare gate prints beside its 1v1 reports
    (#8815): the Duos rotation's, a fused pair's, a carried era's, a Battlegrounds lobby's or a
    quick-AI Jlards game's. Only with its own `reproduce:` line, so a line of a message cannot
    pass for one."""
    if m := DUOS_SEED.match(lines[i]):
        replay = duos_replay(lines, i, m.group(1))
        return duos_failure(m.group(1), m.group(2), replay) if replay else None
    if m := BG_LOBBY.match(lines[i]):
        return bg_failure(lines, i, m.group(1), m.group(2), m.group(3))
    if m := JLARDS_AI.match(lines[i]):
        seed, fault = m.group(1), m.group(2)
        replay = reproduce_line(lines, i, lambda c: c.startswith(REPRODUCE_JLARDS) and f"--from {seed} " in c)
        if not replay:
            return None
        return failure(f"jlards AI, seed {seed}", [fault], replay, [f"fuzz jlards ai seed {seed}"])
    if m := FUSED_PAIR.match(lines[i]):
        body, text = m.group(1), m.group(2)
        test, name = f"fused pair {body} + {text}", f"fuzz fused pair {body}+{text}"
        command = f"cargo jackioh fused-pairs --pair {body}+{text}"
    elif m := CARRIED.match(lines[i]):
        version, card = m.group(1), m.group(2)
        test, name = f"carried era {version} {card}", f"fuzz carried {version} {card}"
        command = f"cargo jackioh carried --catalog {version} --card {card}"
    else:
        return None
    if not reproduce_line(lines, i, command.__eq__):
        return None
    return failure(test, [m.group(3)], command, [name])


def fuzz(lines: list[str], duos: bool) -> list[dict]:
    found: list[dict] = []
    if duos:
        for i, line in enumerate(lines):
            if m := DUOS_SEED.match(line):
                seed = m.group(1)
                replay = duos_replay(lines, i, seed) or f"cargo jackioh fuzz --duos --from {seed} --seeds 1"
                found.append(duos_failure(seed, m.group(2), replay))
        return found
    wave, flag = "plain", ""
    i = 0
    while i < len(lines):
        header = FUZZ_HEADER.match(lines[i])
        if header:
            if header.group(1) == "fuzz-handicap":
                wave, flag = ("handicap", " --handicap")
            elif header.group(1) == "fuzz-jlards":
                wave, flag = ("jlards", " --jlards")
            else:
                wave, flag = ("plain", "")
        if FUZZ_SIGNATURE.match(lines[i]):
            signature = lines[i + 1].strip() if i + 1 < len(lines) else ""
            message, seeds, reproduce = "", [], ""
            j = i + 2
            while j < len(lines) and not FUZZ_SIGNATURE.match(lines[j]) and not FUZZ_HEADER.match(lines[j]) \
                    and not changed_failure(lines, j):
                body = lines[j].strip()
                if body.startswith("message: ") and not message:
                    message = body[len("message: "):]
                elif body.startswith("seeds: "):
                    seeds = [s.strip() for s in body[len("seeds: "):].split(",")]
                elif body.startswith("reproduce: ") and not reproduce:
                    reproduce = body[len("reproduce: "):]
                j += 1
            shown = [s for s in seeds if s.isdigit()]
            total = next((int(m.group(1)) for s in seeds if (m := FUZZ_SEEDS_TOTAL.match(s))), len(shown))
            keyed = shown[:FUZZ_SEEDS_SHOWN]
            more = f", … ({len(shown)} listed)" if len(shown) > FUZZ_SEEDS_SHOWN else ""
            if shown:
                invariant = FUZZ_INVARIANT.match(message)
                what = invariant.group(1) if invariant else signature[:FUZZ_SIGNATURE_CHARS]
                replay = f"cargo jackioh fuzz --from {shown[0]} --seeds 1{flag}"
                if reproduce.startswith(REPRODUCE_1V1) and f"--from {shown[0]} " in reproduce:
                    replay = reproduce
                found.append(failure(
                    f"{wave} wave, seed(s) {', '.join(keyed)}{more}",
                    [signature, message.split("\n")[0]],
                    replay,
                    [f"fuzz {wave} seed {seed} ({what})" for seed in keyed],
                    total - len(keyed)))
            i = j
            continue
        if changed := changed_failure(lines, i):
            found.append(changed)
        i += 1
    return found


# ---------------------------------------------------------------------------------------------
# cargo test
# ---------------------------------------------------------------------------------------------

RUNNING = re.compile(r"^\s*Running (?:unittests )?(\S+) \(([^)]+)\)")
#: ci.yml's `rust (test …)` jobs start each test binary themselves (.github/ci/rust_tests.py, #6040),
#: and say so as `Running <kind> <target> (<binary>)`, the kind cargo gives the target.
BUILT = re.compile(r"^\s*Running (\S+) (\S+) \(([^)]+)\)")
DOC_TESTS = re.compile(r"^\s*Doc-tests (\S+)")
FAILED = re.compile(r"^test (.+?) \.\.\. FAILED$")
STDOUT = re.compile(r"^---- (.+?) stdout ----$")
COMPILE_ERROR = re.compile(r"^error(\[E\d+\])?: (?!test failed|\d+ targets failed)")
#: Where a panic's message ends: the backtrace, or the note that offers one.
BACKTRACE = ("stack backtrace:", "note: run with", "note: Some details are omitted")


def cargo_target(source: str, binary: str) -> str:
    """The `cargo test` arguments that pick the test binary cargo printed as `Running <source> (<binary>)`."""
    name = Path(binary).name.rsplit("-", 1)[0]
    if source.startswith("tests/"):
        return f"--workspace --test {Path(source).stem}"
    if source.endswith("main.rs") or "/bin/" in source:
        return f"--workspace --bin {name}"
    return f"-p {name.replace('_', '-')} --lib"


def built_target(kind: str, name: str) -> str:
    """The same for a binary rust_tests.py printed as `Running <kind> <target> (<binary>)`."""
    if kind == "test":
        return f"--workspace --test {name}"
    if kind == "bin":
        return f"--workspace --bin {name}"
    return f"-p {name.replace('_', '-')} --lib"


#: The pool probe's report (crates/tools/tests/pool_probe.rs `report`): the tests that lean on where
#: a roll lands, one a line, between its first sentence and `Convert each`, and the package they are in.
#: pool_probe.rs's `the_report_names_every_failed_test_and_both_fixes` reads these two lines.
PROBE_START = "the pool probe (every random pool rotated one place"
PROBE_END = "Convert each"
PROBE_PACKAGE = re.compile(r"cargo test -p (\S+) --features jackioh-engine/pool-probe")


def pool_probe(block: list[str]) -> list[str]:
    """The keys of a pool-probe test's panic: each inner test, with its package and the rotation."""
    start = next((k for k, line in enumerate(block) if PROBE_START in line), None)
    if start is None:
        return []
    end = next((k for k in range(start + 1, len(block)) if block[k].startswith(PROBE_END)), len(block))
    package = next((m.group(1) for line in block[end:] if (m := PROBE_PACKAGE.search(line))), "?")
    return [f"pool probe, one place: {package} {line.strip()}" for line in block[start + 1:end] if line.startswith("  ")]


def cargo(lines: list[str], ignored: bool) -> list[dict]:
    target = "--workspace"
    failed: list[tuple[str, str]] = []
    blocks: dict[str, list[str]] = {}
    current: str | None = None
    for line in lines:
        running = RUNNING.match(line)
        built = BUILT.match(line)
        doc = DOC_TESTS.match(line)
        if running:
            target, current = cargo_target(running.group(1), running.group(2)), None
            continue
        if built:
            target, current = built_target(built.group(1), built.group(2)), None
            continue
        if doc:
            target, current = f"-p {doc.group(1).replace('_', '-')} --doc", None
            continue
        m = FAILED.match(line)
        if m:
            failed.append((m.group(1), target))
            continue
        m = STDOUT.match(line)
        if m:
            current = m.group(1)
            blocks[current] = []
            continue
        if current is not None:
            if line in ("failures:", "successes:") or line.startswith("test result: "):
                current = None
            else:
                blocks[current].append(line)
    found: list[dict] = []
    seen: set[str] = set()
    for name, where in failed:
        if name in seen:
            continue
        seen.add(name)
        block = blocks.get(name, [])
        at = next((k for k, line in enumerate(block) if "panicked at" in line), None)
        shown = block[at:] if at is not None else block
        cut = next((k for k, line in enumerate(shown) if line.startswith(BACKTRACE)), len(shown))
        shown = shown[:cut]
        tail = " --ignored" if ignored else ""
        found.append(failure(name, shown or ["(no output: the job's log has the rest)"],
                             f"cargo test {where} {CARGO_FEATURES} -- --exact {shlex.quote(name)}{tail}",
                             pool_probe(block) or [f"test {name} ({where})"]))
    if not found:
        for k, line in enumerate(lines):
            if COMPILE_ERROR.match(line):
                end = next((e for e in range(k + 1, len(lines)) if not lines[e].strip()), len(lines))
                found.append(failure("the build", lines[k:end],
                                     f"cargo test --workspace --no-run {CARGO_FEATURES}"))
                break
    return found


# ---------------------------------------------------------------------------------------------
# Cypress
# ---------------------------------------------------------------------------------------------

CY_RUNNING = re.compile(r"Running:\s+(\S+\.cy\.tsx?)")
CY_FAILING = re.compile(r"^\s*\d+ failing\s*$")
CY_NUMBERED = re.compile(r"^  (\d+)\) (.*)$")
CY_END = re.compile(r"^\s*\(Results\)|^\s*\(Run Finished\)|Running:\s|^\s*[┌│└╔║╚]")
CY_ERROR = re.compile(r"^\s+(\w*(Error|Exception)\b|Error:)")
#: A page or a browser that died: Cypress fails the spec with no `N failing` block (#9791).
CY_CRASHED = re.compile(r"^\s*We detected that the .+ process just crashed")
#: What e2e/support/stallWatch.ts (STALL_MARK) prints as it kills the page of a spec that never ends.
CY_STALLED = re.compile(r"^\[e2e\] stalled: ")
#: The most lines before a crash that its failure shows: the suite or the last test the spec printed.
CY_CRASH_LINES = 4


def cypress_replay(spec: str, mode: str) -> str:
    return f"pnpm --dir e2e exec cypress run {mode}--browser chrome --spec {shlex.quote('cypress/**/' + Path(spec).name)}"


def cypress(lines: list[str], component: bool) -> list[dict]:
    found: list[dict] = []
    spec = "?"
    i = 0
    mode = "--component " if component else ""
    began = 0
    crashed = False
    while i < len(lines):
        m = CY_RUNNING.search(lines[i])
        if m:
            spec = m.group(1)
            began = i + 1
            crashed = False
        if CY_CRASHED.match(lines[i]) and not crashed:
            crashed = True
            before = [line for line in lines[began:i] if line.strip()]
            stalled = any(CY_STALLED.match(line) for line in before)
            what = "the page never returned and was killed" if stalled else "the page or the browser crashed"
            found.append(failure(f"{spec}: {what}", before[-CY_CRASH_LINES:] + [lines[i]], cypress_replay(spec, mode),
                                 [f"spec {spec}: {what}"]))
        if CY_FAILING.match(lines[i]):
            i += 1
            while i < len(lines) and not CY_END.search(lines[i]):
                head = CY_NUMBERED.match(lines[i])
                if not head:
                    i += 1
                    continue
                title = [head.group(2).strip()]
                i += 1
                while i < len(lines) and lines[i].strip() and not CY_ERROR.match(lines[i]) \
                        and not CY_NUMBERED.match(lines[i]):
                    title.append(lines[i].strip())
                    i += 1
                error: list[str] = []
                while i < len(lines) and not CY_NUMBERED.match(lines[i]) and not CY_END.search(lines[i]):
                    stripped = lines[i].strip()
                    if stripped and not stripped.startswith("at "):
                        error.append(stripped)
                    i += 1
                name = " > ".join(t.rstrip(":") for t in title)
                found.append(failure(f"{spec}: {name}", error, cypress_replay(spec, mode), [f"spec {spec}: {name}"]))
            continue
        i += 1
    return found


# ---------------------------------------------------------------------------------------------
# vitest
# ---------------------------------------------------------------------------------------------

#: ` FAIL  |web| src/a.test.ts > block > test`; in colour the project is a bare word (` web `).
VI_FAIL = re.compile(r"^\s*FAIL\s+(?:\|([^|]+)\|\s+|([\w-]+)\s+(?=\S*[/.]))?(\S+)(?: > (.+?))?(?:\s+\[.*\])?\s*$")
#: A frame of vitest's stack outside our code.
VI_FOREIGN = re.compile(r"^\s*❯ .*node_modules")
VI_RULE = re.compile(r"^\s*⎯")


def vitest(lines: list[str]) -> list[dict]:
    found: list[dict] = []
    seen: set[str] = set()
    started = False
    i = 0
    while i < len(lines):
        if "Failed Tests" in lines[i] or "Failed Suites" in lines[i]:
            started = True
        m = VI_FAIL.match(lines[i]) if started else None
        if not m:
            i += 1
            continue
        project, file, title = m.group(1) or m.group(2), m.group(3), m.group(4) or ""
        i += 1
        error: list[str] = []
        while i < len(lines) and not VI_RULE.match(lines[i]) and not VI_FAIL.match(lines[i]):
            if not VI_FOREIGN.match(lines[i]):
                error.append(lines[i])
            i += 1
        name = f"{file} > {title}"
        if name in seen:
            continue
        seen.add(name)
        proj = f"--project {project.strip()} " if project else ""
        last = title.split(" > ")[-1]
        pick = f" -t {shlex.quote(last)}" if last else ""
        found.append(failure(name if title else file, error,
                             f"pnpm exec vitest run {proj}{shlex.quote(file)}{pick}",
                             [f"vitest {name if title else file}"]))
    return found


# ---------------------------------------------------------------------------------------------
# the AI's gates
# ---------------------------------------------------------------------------------------------

#: `jackioh gate merge`'s line for a matchup (crates/tools/src/gate.rs).
GATE_WINS = re.compile(r"^\[gate ([^\]]+)\] (\d+) wins and \d+ turn-cap draws of (\d+); (\d+) wins needed")


def gate(lines: list[str]) -> list[dict]:
    found: list[dict] = []
    for line in lines:
        m = GATE_WINS.match(line)
        if m and int(m.group(2)) < int(m.group(4)):
            name, wins, total, needed = m.group(1), m.group(2), m.group(3), m.group(4)
            found.append(failure(f"gate {name}: {wins} wins of {total}, {needed} needed", [line],
                                 "cargo jackioh gate --full", [f"gate {name} (needs {needed} wins)"]))
    return found


# ---------------------------------------------------------------------------------------------
# the file
# ---------------------------------------------------------------------------------------------


def fence_safe(text: str) -> str:
    """Text that cannot close the fence it is printed in."""
    return re.sub(r"`{3,}", "'''", re.sub(r"~{3,}", "---", text))


def render(found: list[dict]) -> str:
    parts: list[str] = []
    used = 0
    for k, f in enumerate(found):
        lines = [f["test"]]
        lines += ["  " + line for line in f["detail"].split("\n") if line]
        if f["replay"]:
            lines.append("  replay: " + f["replay"])
        part = fence_safe("\n".join(lines))
        size = len(part.encode()) + 2
        if parts and used + size > TEXT_BYTES:
            parts.append(f"… and {len(found) - k} more failure(s): the job's log has them")
            break
        if not parts and size > TEXT_BYTES:
            part = part.encode()[:TEXT_BYTES - 4].decode(errors="ignore") + "…"
        parts.append(part)
        used += size
    return "\n\n".join(parts)


def collect(folder: Path, ignored: bool, component: bool) -> list[dict]:
    found: list[dict] = []
    for path in sorted(folder.glob("*.log")):
        lines = clean(path.read_text(errors="replace"))
        kind = path.name.split("-", 1)[0].split(".", 1)[0]
        if kind == "fuzz":
            found += fuzz(lines, path.name.startswith("fuzz-duos"))
        elif kind == "cargo":
            found += cargo(lines, ignored)
        elif kind == "cypress":
            found += cypress(lines, component)
        elif kind == "vitest":
            found += vitest(lines)
        elif kind == "gate":
            found += gate(lines)
    return found


def ran_out(folder: Path) -> dict:
    """Where a job that ran out of time was: the log written last, and its last lines."""
    logs = sorted(folder.glob("*.log"), key=lambda path: (path.stat().st_mtime_ns, path.name)) if folder.is_dir() else []
    if not logs:
        return failure("the job ran out of time (or was stopped) before a test step wrote any output: "
                       "a build or a setup step, which the job's page names", [], "")
    last = logs[-1]
    lines = [line for line in clean(last.read_text(errors="replace")) if line.strip()][-DETAIL_LINES:]
    # `detail` keeps a failure's first characters; here the newest lines say where the job was (#9791).
    while len(lines) > 1 and len("\n".join(lines)) > DETAIL_CHARS:
        lines.pop(0)
    return failure(f"the job ran out of time (or was stopped) in the step that writes {last.name}, whose last lines were:",
                   lines, "")


def tail(text: str, step: str = "") -> dict:
    """A failed job's log, read back from the API, as one block: its last TAIL_LINES lines up to the
    first error GitHub marked (what follows is the job's cleanup), else up to its end, at most
    TAIL_CHARS, the newest lines kept."""
    lines = clean(text)
    while lines and not lines[-1].strip():
        lines.pop()
    end = next((i + 1 for i, line in enumerate(lines) if ERROR_MARK in line), len(lines))
    kept = []
    for line in lines[max(0, end - TAIL_LINES):end]:
        line = line.replace("##[group]", "").replace(ERROR_MARK, "error: ")
        if line.strip() and line.strip() != "##[endgroup]":
            kept.append(line)
    while len(kept) > 1 and len("\n".join(kept)) > TAIL_CHARS:
        kept.pop(0)
    shown = "\n".join(kept)
    if len(shown) > TAIL_CHARS:
        shown = "…" + shown[-(TAIL_CHARS - 1):]
    where = f'the step "{step}"' if step else "its failed step"
    return {"test": f"no failing test was found in this job's output; {where} ended with these lines of its log:",
            "detail": shown, "replay": "", "keys": []}


def fit(job: str, block: dict) -> dict:
    """A tail's block with its oldest lines dropped until the block fits TEXT_BYTES and its file
    FILE_BYTES, which a log's quotes and wide characters can pass at TAIL_CHARS (JSON escapes them)."""
    def fits(b: dict) -> bool:
        part = fence_safe("\n".join([b["test"]] + ["  " + line for line in b["detail"].split("\n") if line]))
        doc = json.dumps({"job": job, "count": 0, "text": part}, ensure_ascii=False)
        return len(part.encode()) + 2 <= TEXT_BYTES and len(doc.encode()) <= FILE_BYTES
    block = dict(block)
    while block["detail"] and not fits(block):
        lines = block["detail"].split("\n")
        block["detail"] = "\n".join(lines[1:]) if len(lines) > 1 else lines[0][len(lines[0]) // 2:]
    return block


def document(job: str, found: list[dict], count: int | None = None) -> str:
    """The file: `count` is the failing tests found, which leaves out the note of a job out of time."""
    doc = json.dumps({"job": job, "count": len(found) if count is None else count, "text": render(found)},
                     ensure_ascii=False)
    assert len(doc.encode()) <= FILE_BYTES, len(doc.encode())
    return doc


def keys_document(job: str, found: list[dict]) -> str:
    """findings.json: every finding's key, in the order found, as many as KEYS_BYTES hold; `more`
    counts those left out, with the findings that were given no key."""
    keys: list[str] = []
    for f in found:
        keys += [k for k in f["keys"] if k not in keys]
    unkeyed = sum(f["unkeyed"] for f in found)
    kept = list(keys)
    while True:
        doc = json.dumps({"job": job, "keys": kept, "more": len(keys) - len(kept) + unkeyed}, ensure_ascii=False)
        if len(doc.encode()) <= KEYS_BYTES:
            return doc
        kept.pop()


def slug(job: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "-", job).strip("-").lower()


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--job", required=True, help="the job's name, as the run lists it")
    parser.add_argument("--ignored", action="store_true", help="the tests ran with -- --ignored")
    parser.add_argument("--component", action="store_true", help="Cypress ran --component")
    parser.add_argument("--status", default="", help="the job's `job.status`: `cancelled` is a job that ran out of time")
    parser.add_argument("--tail", type=Path, help="a failed job's log with no failures.json: its failed step's last lines")
    parser.add_argument("--step", default="", help="with --tail, the step that failed, as the API names it")
    parser.add_argument("--out", default="failures.json")
    parser.add_argument("folder", type=Path, nargs="?")
    args = parser.parse_args(argv)
    if args.tail is not None:
        block = fit(args.job, tail(args.tail.read_text(errors="replace"), args.step))
        if not block["detail"]:
            print(f"{args.tail} is empty: the job's page is the record")
            return 0
        Path(args.out).write_text(document(args.job, [block], 0), encoding="utf-8")
        print(f"the last lines of {args.tail} in {args.out}")
        return 0
    if args.folder is None:
        parser.error("give the folder of the job's logs, or --tail and a log")
    found = collect(args.folder, args.ignored, args.component) if args.folder.is_dir() else []
    count = len(found)
    if args.status == CANCELLED:
        found.insert(0, ran_out(args.folder))
    out = os.environ.get("GITHUB_OUTPUT")
    if out:
        with open(out, "a", encoding="utf-8") as fh:
            fh.write(f"slug={slug(args.job)}\nfound={len(found)}\n")
    if not found:
        print(f"no failing test found in {args.folder}: the job's log is the record")
        return 0
    Path(args.out).write_text(document(args.job, found, count), encoding="utf-8")
    Path(args.out).with_name(KEYS_FILE).write_text(keys_document(args.job, found), encoding="utf-8")
    print(f"{count} failure(s) in {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
