"""R6382000: the Duos gate's game lines into the `games` and `decisions` tables."""

import json
import math
import re
from pathlib import Path

import pytest

from jackioh_records import (
    DUOS_SOURCE_PATH,
    duos_opponents,
    duos_win_floors,
    load_duos_gate,
)

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
DUOS_GATE = FIXTURES / "duos-gate-small.jsonl"


def fixture_games():
    """The fixture's game lines, as the gate wrote them."""
    games = []
    for line in DUOS_GATE.read_text(encoding="utf-8").splitlines():
        parsed = json.loads(line.removeprefix("[gate duos]").strip())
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


def row(at, seat="A1", body=None, action=None, reason="search", fallback=False, sim_panics=0, with_stats=True, **extra):
    return {
        "at": at,
        "seat": seat,
        "body": body or {"kind": "duel", "body": {"type": "endTurn"}},
        "action": action if action is not None or reason is None else {"type": "endTurn"},
        "reason": reason,
        "stats": stats() if with_stats else None,
        "fallback": fallback,
        "simPanics": sim_panics,
        **extra,
    }


def game(seed, decisions, **fields):
    line = {
        "seed": seed,
        "subject": "A",
        "opponent": "random",
        "won": True,
        "drawn": False,
        "reason": "poolEmptied",
        "actions": 40,
        "rejected": 0,
        "aiRejected": 0,
        "fallbacks": sum(1 for each in decisions if each["fallback"]),
        "simPanics": sum(each["simPanics"] for each in decisions),
        "firstSimPanic": None,
        "decisions": decisions,
        "decisionsCut": 0,
    }
    line.update(fields)
    return line


def report(opponent="random"):
    return {"opponent": opponent, "games": 1, "wins": 1, "draws": 0, "rejected": 0, "fallbacks": 0, "simPanics": 0}


def write(path, lines):
    path.write_text("".join(line + "\n" for line in lines), encoding="utf-8")
    return path


def test_load_duos_gate_reads_the_fixtures_games_and_one_row_per_ai_decision():
    lines = fixture_games()
    assert len(lines) == 2
    gate = load_duos_gate(DUOS_GATE)

    assert list(gate.games["seed"]) == [line["seed"] for line in lines]
    assert set(gate.games["opponent"]) == {"random", "greedy"}
    for line in lines:
        seed = line["seed"]
        rows = gate.decisions[gate.decisions["seed"] == seed]
        assert len(rows) == len(line["decisions"]) > 0
        assert list(rows["at"]) == [each["at"] for each in line["decisions"]]
        assert rows["at"].is_monotonic_increasing and rows["at"].is_unique
        assert int(rows["fallback"].sum()) == line["fallbacks"]
        assert int(rows["sim_panics"].sum()) == line["simPanics"]
        assert all(seat.startswith(line["subject"]) for seat in rows["seat"])
        played = gate.games[gate.games["seed"] == seed].iloc[0]
        assert played["fallbacks"] == line["fallbacks"]
        assert played["decisions_cut"] == line["decisionsCut"]
        assert (rows["at"] < played["actions"]).all()
    searched = gate.decisions[gate.decisions["reason"] == "search"]
    assert not searched.empty
    assert (searched["nodes"] > 0).all()


def test_load_duos_gate_skips_report_and_blank_lines_and_reads_a_line_without_its_prefix(tmp_path):
    passed = row(2, body={"kind": "pass", "instanceId": "c31"}, action={"type": "endTurn"})
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate duos] " + json.dumps(game("duos-gate:v1:1", [row(0), passed])),
            "",
            "[gate duos] " + json.dumps(report()),
            json.dumps(game("duos-gate:v1:greedy:1", [row(1, seat="B2")], opponent="greedy", subject="B")),
            json.dumps(report("greedy")),
        ],
    )
    gate = load_duos_gate(path)

    assert list(gate.games["seed"]) == ["duos-gate:v1:1", "duos-gate:v1:greedy:1"]
    assert list(gate.games["opponent"]) == ["random", "greedy"]
    assert list(gate.decisions["seed"]) == ["duos-gate:v1:1", "duos-gate:v1:1", "duos-gate:v1:greedy:1"]
    assert list(gate.decisions["sent"]) == ["endTurn", "pass", "endTurn"]
    assert list(gate.decisions["pass_card"]) == ["", "c31", ""]
    assert list(gate.decisions["decided"]) == ["endTurn", "endTurn", "endTurn"]
    assert list(gate.decisions["nodes"]) == [12, 12, 12]
    assert list(gate.decisions["stopped_by"]) == ["budget"] * 3
    assert gate.decisions.iloc[1]["body"] == {"kind": "pass", "instanceId": "c31"}


def test_load_duos_gate_reads_a_decision_the_1v1_search_never_answered_as_empty(tmp_path):
    unanswered = row(
        5,
        body={"kind": "duel", "body": {"type": "mulligan", "replace": []}},
        reason=None,
        fallback=True,
        with_stats=False,
    )
    old = game("duos-gate:v1:3", [unanswered])
    del old["decisionsCut"]
    gate = load_duos_gate(write(tmp_path / "gate.jsonl", [json.dumps(old)]))

    decision = gate.decisions.iloc[0]
    assert decision["sent"] == "mulligan"
    assert decision["decided"] == ""
    assert decision["reason"] == ""
    assert decision["stopped_by"] == ""
    assert decision["action"] is None
    assert bool(decision["fallback"])
    assert gate.decisions["nodes"].isna().all()
    assert gate.decisions["worlds_scored"].isna().all()
    assert math.isnan(decision["score"])
    assert gate.games.iloc[0]["decisions_cut"] == 0
    assert gate.games.iloc[0]["fallbacks"] == 1


def test_load_duos_gate_appends_the_past_cap_slowest_row_without_double_counting(tmp_path):
    """R7219000: a slowest row past the cap is appended once, and one already kept is not doubled."""
    slow = row(900)
    past_cap = game(
        "duos-gate:v1:1",
        [row(2, fallback=True)],
        decisionsCut=3,
        slowestDecision=slow,
        slowestDecisionMs=812.5,
        slowestDecisionAt=900,
        slowestDecisionOrdinal=160,
    )
    already_kept = row(7, fallback=True)
    dupe = game(
        "duos-gate:v1:2",
        [already_kept],
        slowestDecision=already_kept,
        slowestDecisionMs=100.0,
        slowestDecisionAt=7,
        slowestDecisionOrdinal=3,
    )
    gate = load_duos_gate(
        write(tmp_path / "gate.jsonl", [json.dumps(past_cap), json.dumps(dupe)])
    )

    first = gate.decisions[gate.decisions["seed"] == "duos-gate:v1:1"]
    assert list(first["at"]) == [2, 900]
    assert list(first["reason"]) == ["search", "search"]
    assert list(first["nodes"]) == [12, 12]
    assert gate.games.set_index("seed").loc["duos-gate:v1:1", "slowest_decision_at"] == 900
    second = gate.decisions[gate.decisions["seed"] == "duos-gate:v1:2"]
    assert list(second["at"]) == [7]
    for seed in ("duos-gate:v1:1", "duos-gate:v1:2"):
        rows = gate.decisions[gate.decisions["seed"] == seed]
        played = gate.games[gate.games["seed"] == seed].iloc[0]
        assert int(rows["fallback"].sum()) == played["fallbacks"]
        assert int(rows["sim_panics"].sum()) == played["sim_panics"]


def test_load_duos_gate_names_the_file_and_line_it_cannot_read_and_a_seed_it_has_read(tmp_path):
    broken = write(tmp_path / "broken.jsonl", [json.dumps(game("duos-gate:v1:1", [row(0)])), "[gate duos] {not json"])
    with pytest.raises(ValueError, match=r"broken\.jsonl: line 2: not a Duos gate game"):
        load_duos_gate(broken)

    first = write(tmp_path / "first.jsonl", [json.dumps(game("duos-gate:v1:1", [row(0)]))])
    again = write(tmp_path / "again.jsonl", ["", json.dumps(game("duos-gate:v1:1", [row(0)]))])
    with pytest.raises(ValueError, match=r"again\.jsonl: line 2: game duos-gate:v1:1 is also at .*first\.jsonl: line 1"):
        load_duos_gate([first, again])


def test_load_duos_gate_reads_first_sim_panic_into_seat_and_message_columns(tmp_path):
    message = 'index out of bounds: the len is 3, but the index is 7\n"quoted", with commas'
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate duos] " + json.dumps(game("duos-gate:v1:1", [row(0, sim_panics=1)], firstSimPanic={"seat": "a2", "message": message})),
            json.dumps(game("duos-gate:v1:2", [row(0)], firstSimPanic=None)),
            json.dumps({k: v for k, v in game("duos-gate:v1:3", [row(0)]).items() if k != "firstSimPanic"}),
        ],
    )
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "sim_panics"] == 1
    assert games.loc["duos-gate:v1:1", "first_panic_seat"] == "a2"
    assert games.loc["duos-gate:v1:1", "first_panic_message"] == message
    for seed in ("duos-gate:v1:2", "duos-gate:v1:3"):
        assert games.loc[seed, "first_panic_seat"] == ""
        assert games.loc[seed, "first_panic_message"] == ""

    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["first_panic_seat"] == "").all()
    assert (committed["first_panic_message"] == "").all()


def test_load_duos_gate_reads_first_pool_panic_into_seat_and_message_columns(tmp_path):
    message = "pool loss underflow: lender emptied twice"
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate duos] "
            + json.dumps(game("duos-gate:v1:1", [row(0)], poolPanics=1, firstPoolPanic={"seat": "b1", "message": message})),
            json.dumps(game("duos-gate:v1:2", [row(0)], firstPoolPanic=None)),
            json.dumps({k: v for k, v in game("duos-gate:v1:3", [row(0)]).items() if k != "firstSimPanic"}),
        ],
    )
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "pool_panics"] == 1
    assert games.loc["duos-gate:v1:1", "first_pool_panic_seat"] == "b1"
    assert games.loc["duos-gate:v1:1", "first_pool_panic_message"] == message
    for seed in ("duos-gate:v1:2", "duos-gate:v1:3"):
        assert games.loc[seed, "first_pool_panic_seat"] == ""
        assert games.loc[seed, "first_pool_panic_message"] == ""

    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["first_pool_panic_seat"] == "").all()
    assert (committed["first_pool_panic_message"] == "").all()


def test_load_duos_gate_reads_first_pass_panic_into_seat_and_message_columns(tmp_path):
    message = "pass target out of range: teammate b2 has no hand slot 9"
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate duos] "
            + json.dumps(game("duos-gate:v1:1", [row(0)], passPanics=1, firstPassPanic={"seat": "b1", "message": message})),
            json.dumps(game("duos-gate:v1:2", [row(0)], firstPassPanic=None)),
            json.dumps(game("duos-gate:v1:3", [row(0)])),
        ],
    )
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "pass_panics"] == 1
    assert games.loc["duos-gate:v1:1", "first_pass_panic_seat"] == "b1"
    assert games.loc["duos-gate:v1:1", "first_pass_panic_message"] == message
    for seed in ("duos-gate:v1:2", "duos-gate:v1:3"):
        assert games.loc[seed, "first_pass_panic_seat"] == ""
        assert games.loc[seed, "first_pass_panic_message"] == ""

    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["first_pass_panic_seat"] == "").all()
    assert (committed["first_pass_panic_message"] == "").all()


def test_load_duos_gate_reads_first_thrown_into_thrown_seat_and_message_columns(tmp_path):
    """#7853: a game a thrown error stopped reads thrown 1 with its seat and message; one with none, 0, "" and ""."""
    message = "the AI decider threw (round 3): a planted decider bug"
    path = write(
        tmp_path / "gate.jsonl",
        [
            "[gate duos] "
            + json.dumps(game("duos-gate:v1:1", [row(0)], won=False, reason=None, firstThrown={"seat": "a2", "message": message})),
            json.dumps(game("duos-gate:v1:2", [row(0)], firstThrown=None)),
            json.dumps(game("duos-gate:v1:3", [row(0)])),
        ],
    )
    games = load_duos_gate(path).games
    assert str(games["thrown"].dtype) == "int64"
    games = games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "thrown"] == 1
    assert games.loc["duos-gate:v1:1", "first_thrown_seat"] == "a2"
    assert games.loc["duos-gate:v1:1", "first_thrown_message"] == message
    for seed in ("duos-gate:v1:2", "duos-gate:v1:3"):
        assert games.loc[seed, "thrown"] == 0
        assert games.loc[seed, "first_thrown_seat"] == ""
        assert games.loc[seed, "first_thrown_message"] == ""

    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["thrown"] == 0).all()
    assert (committed["first_thrown_seat"] == "").all()
    assert (committed["first_thrown_message"] == "").all()


def test_the_games_table_reads_each_lines_slowest_decision_and_leaves_it_na_on_an_older_line(tmp_path):
    """R6654000's timing: loaded when the line has it, NaN and NA when it is null or absent (the fixture predates it)."""
    timed = game("duos-gate:v1:1", [row(0)], slowestDecisionMs=812.5, slowestDecisionAt=0, slowestDecisionOrdinal=0)
    untimed = game("duos-gate:v1:2", [row(0)], slowestDecisionMs=None, slowestDecisionAt=None, slowestDecisionOrdinal=None)
    older = game("duos-gate:v1:3", [row(0)])
    path = write(tmp_path / "gate.jsonl", [json.dumps(line) for line in (timed, untimed, older)])
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "slowest_decision_ms"] == 812.5
    assert games.loc["duos-gate:v1:1", "slowest_decision_at"] == 0
    assert games.loc["duos-gate:v1:1", "slowest_decision_ordinal"] == 0
    for seed in ("duos-gate:v1:2", "duos-gate:v1:3"):
        assert math.isnan(games.loc[seed, "slowest_decision_ms"])
        assert games.loc[seed, ["slowest_decision_at", "slowest_decision_ordinal"]].isna().all()

    committed = load_duos_gate(DUOS_GATE).games
    assert committed["slowest_decision_ms"].isna().all()
    assert committed["slowest_decision_at"].isna().all()
    assert committed["slowest_decision_ordinal"].isna().all()


def test_load_duos_gate_reads_each_rows_pool_panic_and_reads_an_older_row_as_false(tmp_path):
    """R6382000: the rows' pool flags sum to the game's `poolPanics`; a row without the key (the fixture's) is false."""
    rows = [row(0, poolPanic=True), row(1), row(2, poolPanic=True)]
    path = write(tmp_path / "gate.jsonl", [json.dumps(game("duos-gate:v1:1", rows, poolPanics=2, decisionsCut=5))])
    gate = load_duos_gate(path)

    assert list(gate.decisions["pool_panic"]) == [True, False, True]
    assert gate.decisions["pool_panic"].dtype == bool
    assert int(gate.decisions["pool_panic"].sum()) == gate.games.iloc[0]["pool_panics"] == 2

    older = load_duos_gate(DUOS_GATE).decisions
    assert not older.empty
    assert older["pool_panic"].dtype == bool
    assert not older["pool_panic"].any()


def test_load_duos_gate_reads_each_rows_pass_panic_and_reads_an_older_row_as_false(tmp_path):
    """The rows' pass flags sum to the game's `passPanics`, a past-cap slowest row's included; a row without the
    key (the fixture's) is false."""
    rows = [row(0, passPanic=True), row(1), row(2, poolPanic=True)]
    line = game("duos-gate:v1:1", rows, poolPanics=1, passPanics=2, decisionsCut=5, slowestDecision=row(900, passPanic=True))
    gate = load_duos_gate(write(tmp_path / "gate.jsonl", [json.dumps(line)]))

    assert list(gate.decisions["pass_panic"]) == [True, False, False, True]
    assert list(gate.decisions["pool_panic"]) == [False, False, True, False]
    assert gate.decisions["pass_panic"].dtype == bool
    assert int(gate.decisions["pass_panic"].sum()) == gate.games.iloc[0]["pass_panics"] == 2

    older = load_duos_gate(DUOS_GATE).decisions
    assert not older.empty
    assert older["pass_panic"].dtype == bool
    assert not older["pass_panic"].any()


def test_the_games_table_reads_pass_panics_and_counts_a_line_without_them_as_none(tmp_path):
    path = write(
        tmp_path / "gate.jsonl",
        [
            json.dumps(game("duos-gate:v1:1", [row(0)], passPanics=3)),
            json.dumps(game("duos-gate:v1:2", [row(0)])),
        ],
    )
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "pass_panics"] == 3
    assert games.loc["duos-gate:v1:1", "pool_panics"] == 0
    assert games.loc["duos-gate:v1:2", "pass_panics"] == 0
    assert games["pass_panics"].dtype == "int64"
    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["pass_panics"] == 0).all()


def test_the_games_table_reads_pool_panics_and_replay_errors_and_counts_a_line_without_them_as_none(tmp_path):
    path = write(
        tmp_path / "gate.jsonl",
        [
            json.dumps(game("duos-gate:v1:1", [row(0)], poolPanics=2, replayErrors=1)),
            json.dumps(game("duos-gate:v1:2", [row(0)])),
        ],
    )
    games = load_duos_gate(path).games.set_index("seed")

    assert games.loc["duos-gate:v1:1", "pool_panics"] == 2
    assert games.loc["duos-gate:v1:1", "replay_errors"] == 1
    assert games.loc["duos-gate:v1:2", "pool_panics"] == 0
    assert games.loc["duos-gate:v1:2", "replay_errors"] == 0
    committed = load_duos_gate(DUOS_GATE).games
    assert (committed["pool_panics"] == 0).all() and (committed["replay_errors"] == 0).all()


def test_the_win_floors_are_read_off_the_rust(tmp_path):
    config = (Path(__file__).resolve().parents[2] / "crates" / "ai" / "src" / "config.rs").read_text(encoding="utf-8")
    random = float(re.search(r"^pub const DUOS_GATE_WIN_FLOOR: f64 = ([\d.]+);", config, re.MULTILINE)[1])
    greedy = float(re.search(r"^pub const DUOS_GATE_GREEDY_WIN_FLOOR: f64 = ([\d.]+);", config, re.MULTILINE)[1])
    assert duos_win_floors() == {"random": random, "greedy": greedy}
    assert 0 < greedy <= random <= 1

    bare = tmp_path / "config.rs"
    bare.write_text("pub const DUOS_GATE_WIN_FLOOR: f64 = 0.5;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no DUOS_GATE_GREEDY_WIN_FLOOR"):
        duos_win_floors(bare)


def test_the_duos_opponents_are_read_off_the_rust(tmp_path):
    assert duos_opponents() == ("random", "greedy")
    assert tuple(duos_win_floors()) == duos_opponents()

    text = DUOS_SOURCE_PATH.read_text(encoding="utf-8")
    impl = re.search(r"impl std::fmt::Display for DuosOpponent \{(.*?)\n\}", text, re.DOTALL)
    assert impl is not None, "duos.rs has no Display for DuosOpponent"
    assert duos_opponents() == tuple(re.findall(r'DuosOpponent::\w+ => "([^"]+)"', impl[1]))
    all_match = re.search(r"pub const ALL:[^=]*=\s*\[(.*?)\]", text, re.DOTALL)
    assert all_match is not None, "duos.rs has no DuosOpponent ALL"
    assert len(re.findall(r"DuosOpponent::\w+", all_match[1])) == len(duos_opponents())

    bare = tmp_path / "duos.rs"
    bare.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    with pytest.raises(ValueError, match=re.escape(str(bare))):
        duos_opponents(bare)
    with pytest.raises(ValueError, match=re.escape(str(bare))):
        duos_win_floors(duos_path=bare)
