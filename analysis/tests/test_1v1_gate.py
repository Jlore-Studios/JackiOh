"""R7024000: the 1v1 gate's game lines into the `games` and `decisions` tables."""

import json
import math
import re
from pathlib import Path

import pandas as pd
import pytest

from jackioh_records import (
    GATE_SOURCE_PATH,
    gate_counted_matchup,
    gate_matchups,
    gate_needed,
    gate_uncounted_matchups,
    load_1v1_gate,
)

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
GATE_1V1 = FIXTURES / "1v1-gate-small.jsonl"


def fixture_games():
    """The fixture's game lines, as the gate wrote them."""
    games = []
    for line in GATE_1V1.read_text(encoding="utf-8").splitlines():
        if "[gate " not in line or " game] " not in line:
            continue
        parsed = json.loads(line.split(" game] ", 1)[1])
        if "seed" in parsed:
            games.append(parsed)
    return games


def stats(nodes=12):
    return {
        "nodes": nodes,
        "determinizations": 2,
        "lines": 3,
        "simErrors": 0,
        "simPanics": 0,
        "stoppedBy": "budget",
        "replied": 1,
        "worldsScored": 2,
        "replaysCut": 0,
        "score": 0.5,
    }


def row(at, seat="p1", action=None, reason="search", fallback=False, sim_panics=0, with_stats=True, **extra):
    return {
        "at": at,
        "seat": seat,
        "action": action if action is not None or reason is None else {"type": "endTurn"},
        "reason": reason,
        "stats": stats() if with_stats else None,
        "fallback": fallback,
        "simPanics": sim_panics,
        **extra,
    }


def game(seed, flagged=(), slowest=None, **fields):
    decisions = sum(1 for each in flagged if each["fallback"])
    line = {
        "seed": seed,
        "subjectSeat": "p1",
        "won": True,
        "decisions": 40,
        "fallbacks": sum(1 for each in flagged if each["fallback"]),
        "simPanics": sum(each["simPanics"] for each in flagged),
        "decisionRowsCut": 0,
        "replayHash": "0123456789abcdef",
        "replayErrors": 0,
        "flagged": list(flagged),
        "slowestDecisionMs": 812.5 if slowest is not None else None,
        "slowestDecisionAt": slowest["at"] if slowest is not None else None,
        "slowestDecision": slowest,
    }
    line.update(fields)
    assert decisions == line["fallbacks"]
    return line


def slowest_line(matchup="ai-vs-random"):
    return {
        "timedDecisions": 30,
        "meanDecisionMs": 100.0,
        "seed": f"gate:v3:{matchup}:1",
        "seat": "p1",
        "at": 9,
        "slowestDecisionMs": 812.5,
        "row": None,
        "retimed": {"ms": 700.0, "rawMs": 812.5, "nodes": 12, "reason": "search"},
    }


def report(matchup="ai-vs-random"):
    return f"[gate {matchup}] 3 wins and 0 turn-cap draws of 3; 3 wins needed"


def write(path, lines):
    path.write_text("".join(line + "\n" for line in lines), encoding="utf-8")
    return path


def test_load_1v1_gate_reads_the_fixtures_games_and_one_row_per_kept_decision():
    lines = fixture_games()
    assert len(lines) == 3
    gate = load_1v1_gate(GATE_1V1)

    assert list(gate.games["seed"]) == [line["seed"] for line in lines]
    assert set(gate.games["matchup"]) == {"ai-vs-random", "ai-vs-greedy", "hard-vs-easy"}
    for line in lines:
        seed = line["seed"]
        played = gate.games[gate.games["seed"] == seed].iloc[0]
        assert played["matchup"] in seed
        assert played["subject_seat"] in ("p1", "p2")
        assert played["replay_errors"] == 0
        assert played["replay_hash"] != ""
        assert played["slowest_decision_ms"] == line["slowestDecisionMs"]
        assert played["slowest_decision_at"] == line["slowestDecisionAt"]
        rows = gate.decisions[gate.decisions["seed"] == seed]
        assert len(rows) == len(line["flagged"]) + (1 if line["slowestDecision"] else 0)
        kept = [kept for kept in [*line["flagged"], line["slowestDecision"]] if kept]
        assert list(rows["at"]) == sorted(each["at"] for each in kept)
        assert rows["at"].is_monotonic_increasing and rows["at"].is_unique
        assert int(rows["fallback"].sum()) == line["fallbacks"]
        assert int(rows["sim_panics"].sum()) == line["simPanics"]
    searched = gate.decisions[gate.decisions["reason"] == "search"]
    assert not searched.empty
    assert (searched["nodes"] > 0).all()


def test_load_1v1_gate_attributes_a_fallback_a_panic_and_a_replay_error(tmp_path):
    fallback = row(2, reason="fallback", fallback=True)
    panic = row(5, sim_panics=1)
    slow = row(9)
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate ai-vs-random game] "
            + json.dumps(game("gate:v3:ai-vs-random:1", [fallback, panic], slow, replayErrors=2)),
        ],
    )
    gate = load_1v1_gate(path)
    played = gate.games.iloc[0]

    assert played["seed"] == "gate:v3:ai-vs-random:1"
    assert played["matchup"] == "ai-vs-random"
    assert played["fallbacks"] == 1
    assert played["sim_panics"] == 1
    assert played["replay_errors"] == 2
    assert list(gate.decisions["at"]) == [2, 5, 9]
    assert list(gate.decisions["decided"]) == ["endTurn"] * 3
    assert list(gate.decisions["reason"]) == ["fallback", "search", "search"]
    assert list(gate.decisions["fallback"]) == [True, False, False]
    assert list(gate.decisions["sim_panics"]) == [0, 1, 0]
    assert list(gate.decisions["nodes"]) == [12, 12, 12]
    assert list(gate.decisions["stopped_by"]) == ["budget"] * 3


def test_load_1v1_gate_appends_the_past_cap_slowest_row_without_double_counting(tmp_path):
    """R7219000: a slowest row past the cap is appended once, and one already kept is not doubled."""
    slow = row(900)
    past_cap = game(
        "gate:v3:ai-vs-random:1",
        [row(2, reason="fallback", fallback=True)],
        slow,
        decisionRowsCut=3,
    )
    already_kept = row(7, reason="fallback", fallback=True)
    dupe = game("gate:v3:ai-vs-random:2", [already_kept], already_kept, decisionRowsCut=1)
    gate = load_1v1_gate(
        write(
            tmp_path / "gate.jsonl",
            [
                "[gate ai-vs-random game] " + json.dumps(past_cap),
                "[gate ai-vs-random game] " + json.dumps(dupe),
            ],
        )
    )

    first = gate.decisions[gate.decisions["seed"] == "gate:v3:ai-vs-random:1"]
    assert list(first["at"]) == [2, 900]
    assert list(first["reason"]) == ["fallback", "search"]
    assert list(first["nodes"]) == [12, 12]
    second = gate.decisions[gate.decisions["seed"] == "gate:v3:ai-vs-random:2"]
    assert list(second["at"]) == [7]
    for seed in ("gate:v3:ai-vs-random:1", "gate:v3:ai-vs-random:2"):
        rows = gate.decisions[gate.decisions["seed"] == seed]
        played = gate.games[gate.games["seed"] == seed].iloc[0]
        assert int(rows["fallback"].sum()) == played["fallbacks"]
        assert int(rows["sim_panics"].sum()) == played["sim_panics"]


def test_load_1v1_gate_skips_slowest_report_and_blank_lines_and_refuses_a_bad_line(tmp_path):
    passed = row(1)
    unanswered = row(3, reason=None, with_stats=False)
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate ai-vs-random game] " + json.dumps(game("gate:v3:ai-vs-random:1", [row(0)], passed)),
            "",
            "[gate ai-vs-random slowest] " + json.dumps(slowest_line()),
            report(),
            json.dumps(game("gate:v3:ai-vs-greedy:2", [unanswered])),
        ],
    )
    gate = load_1v1_gate(path)

    assert list(gate.games["seed"]) == ["gate:v3:ai-vs-random:1", "gate:v3:ai-vs-greedy:2"]
    assert list(gate.games["matchup"]) == ["ai-vs-random", "ai-vs-greedy"]
    assert list(gate.decisions["seed"]) == ["gate:v3:ai-vs-random:1"] * 2 + ["gate:v3:ai-vs-greedy:2"]
    assert list(gate.decisions["at"]) == [0, 1, 3]

    answered = gate.decisions[gate.decisions["at"] == 1].iloc[0]
    assert answered["decided"] == "endTurn"
    assert answered["action"] == {"type": "endTurn"}
    kept = gate.decisions[gate.decisions["at"] == 3].iloc[0]
    assert kept["decided"] == ""
    assert kept["reason"] == ""
    assert kept["stopped_by"] == ""
    assert kept["action"] is None
    assert kept["seat"] == "p1"
    assert gate.decisions["nodes"].isna().sum() == 1
    assert math.isnan(kept["score"])


def test_load_1v1_gate_reads_a_decision_the_search_never_answered_as_empty(tmp_path):
    unanswered = row(5, reason=None, fallback=True, with_stats=False)
    old = {key: value for key, value in game("gate:v3:ai-vs-random:3", [unanswered]).items() if key != "decisionRowsCut"}
    gate = load_1v1_gate(write(tmp_path / "gate.jsonl", [json.dumps(old)]))

    decision = gate.decisions.iloc[0]
    assert decision["decided"] == ""
    assert decision["reason"] == ""
    assert decision["stopped_by"] == ""
    assert decision["action"] is None
    assert bool(decision["fallback"])
    assert gate.decisions["nodes"].isna().all()
    assert gate.decisions["worlds_scored"].isna().all()
    assert math.isnan(decision["score"])
    assert gate.games.iloc[0]["decision_rows_cut"] == 0
    assert gate.games.iloc[0]["fallbacks"] == 1


def test_load_1v1_gate_reads_rejection_panic_thrown_draw_reason_actions_and_ordinal(tmp_path):
    """The new keys parse into their columns; a line predating them reads the old defaults."""
    new = game(
        "gate:v3:ai-vs-random:1",
        [row(2, reason="fallback", fallback=True)],
        row(9),
        won=False,
        rejected=1,
        firstRejected={"seat": "p2", "action": {"type": "play"}, "error": "illegal play: no mana"},
        firstSimPanic={"seat": "p1", "message": "index out of bounds: the len is 3"},
        firstThrown={"seat": "p2", "message": "controller ai threw: canned boom"},
        drawn=True,
        reason="turn-cap",
        actions=42,
        slowestDecisionOrdinal=3,
    )
    gate = load_1v1_gate(
        write(
            tmp_path / "gate.jsonl",
            [
                "[gate ai-vs-random game] " + json.dumps(new),
                json.dumps(game("gate:v3:ai-vs-greedy:1", [])),
            ],
        )
    ).games.set_index("seed")

    refused = gate.loc["gate:v3:ai-vs-random:1"]
    assert refused["rejected"] == 1
    assert refused["first_rejected_seat"] == "p2"
    assert refused["first_rejected_action"] == "play"
    assert refused["first_rejected_error"] == "illegal play: no mana"
    assert refused["first_panic_seat"] == "p1"
    assert refused["first_panic_message"] == "index out of bounds: the len is 3"
    assert refused["first_thrown_seat"] == "p2"
    assert refused["first_thrown_message"] == "controller ai threw: canned boom"
    assert bool(refused["drawn"])
    assert refused["reason"] == "turn-cap"
    assert refused["actions"] == 42
    assert refused["slowest_decision_ordinal"] == 3

    old = gate.loc["gate:v3:ai-vs-greedy:1"]
    assert old["rejected"] == 0
    assert old["first_rejected_seat"] == ""
    assert old["first_rejected_action"] == ""
    assert old["first_rejected_error"] == ""
    assert old["first_panic_seat"] == ""
    assert old["first_panic_message"] == ""
    assert old["first_thrown_seat"] == ""
    assert old["first_thrown_message"] == ""
    assert not bool(old["drawn"])
    assert old["reason"] == ""
    assert old["actions"] == 0
    assert pd.isna(old["slowest_decision_ordinal"])


def test_load_1v1_gate_derives_thrown_from_first_thrown(tmp_path):
    """A won game carrying `firstThrown` and zero other counts loads with `thrown == 1`."""
    thrown = game(
        "gate:v3:ai-vs-random:1",
        [],
        row(4),
        firstThrown={"seat": "p1", "message": "controller ai threw: canned boom"},
    )
    gate = load_1v1_gate(
        write(
            tmp_path / "gate.jsonl",
            [
                "[gate ai-vs-random game] " + json.dumps(thrown),
                json.dumps(game("gate:v3:ai-vs-greedy:1", [])),
                json.dumps({**game("gate:v3:hard-vs-easy:1", []), "firstThrown": None}),
            ],
        )
    ).games.set_index("seed")

    assert gate.loc["gate:v3:ai-vs-random:1", "thrown"] == 1
    assert gate.loc["gate:v3:ai-vs-random:1", "first_thrown_seat"] == "p1"
    assert gate.loc["gate:v3:ai-vs-random:1", "first_thrown_message"] == "controller ai threw: canned boom"
    assert gate.loc["gate:v3:ai-vs-greedy:1", "thrown"] == 0
    assert gate.loc["gate:v3:hard-vs-easy:1", "thrown"] == 0


def test_load_1v1_gate_reads_an_untimed_and_a_pre_field_line(tmp_path):
    """Slowest nulls and missing timing/replay keys read NaN/NA and a clean replay."""
    untimed = game("gate:v3:ai-vs-random:1", [], None, slowestDecisionMs=None, slowestDecisionAt=None)
    older = {
        key: value
        for key, value in game("gate:v3:ai-vs-random:2", []).items()
        if key not in ("slowestDecisionMs", "slowestDecisionAt", "slowestDecision", "replayHash", "replayErrors")
    }
    games = load_1v1_gate(write(tmp_path / "gate.jsonl", [json.dumps(untimed), json.dumps(older)])).games.set_index(
        "seed"
    )

    for seed in ("gate:v3:ai-vs-random:1", "gate:v3:ai-vs-random:2"):
        assert math.isnan(games.loc[seed, "slowest_decision_ms"])
        assert pd.isna(games.loc[seed, "slowest_decision_at"])
        assert games.loc[seed, "replay_errors"] == 0
    assert games.loc["gate:v3:ai-vs-random:2", "replay_hash"] == ""


def test_load_1v1_gate_names_the_file_and_line_it_cannot_read_and_a_seed_it_has_read(tmp_path):
    broken = write(
        tmp_path / "broken.jsonl",
        [json.dumps(game("gate:v3:ai-vs-random:1", [])), "[gate ai-vs-random game] {not json"],
    )
    with pytest.raises(ValueError, match=r"broken\.jsonl: line 2: not a 1v1 gate game"):
        load_1v1_gate(broken)

    bare = write(tmp_path / "bare.jsonl", ["{not json"])
    with pytest.raises(ValueError, match=r"bare\.jsonl: line 1: not a 1v1 gate game"):
        load_1v1_gate(bare)

    first = write(tmp_path / "first.jsonl", [json.dumps(game("gate:v3:ai-vs-random:1", []))])
    again = write(tmp_path / "again.jsonl", ["", json.dumps(game("gate:v3:ai-vs-random:1", []))])
    with pytest.raises(ValueError, match=r"again\.jsonl: line 2: game gate:v3:ai-vs-random:1 is also at .*first\.jsonl: line 1"):
        load_1v1_gate([first, again])

    seedless = write(tmp_path / "seedless.jsonl", [json.dumps({"won": True})])
    with pytest.raises(ValueError, match=r"seedless\.jsonl: line 1: not a 1v1 gate game"):
        load_1v1_gate(seedless)


def test_the_gate_floors_are_read_off_the_rust(tmp_path):
    # SPEC §9.9's two `gate_needed` counts, hard-coded like the Rust's own test; the others count no wins (R10153000).
    assert [gate_needed("ai-vs-greedy", games) for games in (50, 20)] == [37, 14]
    assert [gate_needed("ai-vs-random", 100), gate_needed("hard-vs-easy", 4)] == [None, None]
    with pytest.raises(ValueError, match="unknown matchup 'ai-vs-nobody'"):
        gate_needed("ai-vs-nobody", 20)

    bare = tmp_path / "gate.rs"
    bare.write_text("pub const AI_GATE: AiGate = AiGate {\n    false_alarm: 0.05,\n};\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no measured"):
        gate_needed("ai-vs-greedy", 20, bare)


def test_gate_needed_counts_hold_after_tail_rewrite():
    """The distribution-loop tail answers like the old `math.comb` sum where both run, so the
    screen's counts hold from gate sizes out to screen sizes."""
    assert [gate_needed("ai-vs-greedy", games) for games in (20, 50, 200, 400)] == [14, 37, 157, 320]


def test_the_gate_matchups_are_read_off_the_rust(tmp_path):
    assert gate_matchups() == ("ai-vs-random", "ai-vs-greedy", "hard-vs-easy")
    assert gate_counted_matchup() == "ai-vs-greedy"
    assert gate_uncounted_matchups() == ("ai-vs-random", "hard-vs-easy")
    assert gate_counted_matchup() in gate_matchups()
    assert tuple(matchup for matchup in gate_matchups() if matchup != gate_counted_matchup()) == (
        gate_uncounted_matchups()
    )

    text = GATE_SOURCE_PATH.read_text(encoding="utf-8")
    impl = re.search(r"impl Matchup \{(.*?)\n\}", text, re.DOTALL)
    assert impl is not None, "gate.rs has no impl Matchup"
    assert gate_matchups() == tuple(re.findall(r'Matchup::\w+ => "([^"]+)"', impl[1]))
    arms = dict(re.findall(r'Matchup::(\w+) => "([^"]+)"', impl[1]))
    needed = re.search(r"fn gate_needed\(.*?Matchup::(\w+)", text, re.DOTALL)
    assert needed is not None, "gate.rs has no gate_needed matchup"
    assert gate_counted_matchup() == arms[needed[1]]

    bare = tmp_path / "gate.rs"
    bare.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    for reader in (gate_matchups, gate_counted_matchup, gate_uncounted_matchups):
        with pytest.raises(ValueError, match=re.escape(str(bare))):
            reader(bare)
    with pytest.raises(ValueError, match=re.escape(str(bare))):
        gate_needed("ai-vs-greedy", 20, bare)
