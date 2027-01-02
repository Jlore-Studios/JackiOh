"""R4319000: a Jlards screen side's games and shop cards into the `games` and `cards` tables."""

import json
import math
import re
from pathlib import Path

import pytest

from jackioh_records import (
    JLARDS_KINDS_SOURCE_PATH,
    SHARED_CONFIG_SOURCE_PATH,
    _binomial_tail,
    jlards_purchase_kinds,
    jlards_screen_min_decided,
    load_jlards,
    paired_interval,
    server_min_sample,
    share_text,
    signed,
)

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
JLARDS_SMALL = FIXTURES / "jlards-small.json"


def jlards_row(game=0, seed="jlards:0", a_seat="p1", winner="p1", reason="hero-death", actions=82):
    """One `gameRows` entry, as `jlards-sim --json` writes it (R10836000: with its slowest fields)."""
    return {
        "game": game,
        "seed": seed,
        "aSeat": a_seat,
        "winner": winner,
        "reason": reason,
        "actions": actions,
        "slowestDecisionMs": 12.5,
        "slowestDecisionSeat": a_seat,
        "slowestDecisionAt": 7,
    }


def jlards_decision(action, seat="p1", turn=1, reason="search", **fields):
    """One entry of a game row's `decisions`, as `jlards-sim --json` writes it (R10634000)."""
    row = {
        "turn": turn,
        "seat": seat,
        "action": action,
        "reason": reason,
        "nodes": 12,
        "determinizations": 1,
        "fallback": False,
        "simPanics": 0,
    }
    row.update(fields)
    return row


def jlards_buy(pile, seat="p1", **action):
    return jlards_decision({"type": "buy", "pile": pile, **action}, seat)


def jlards_card(id="jlorejlards-003", kind="resource"):
    """One report `cards` entry, as `jlards-sim --json` writes it."""
    return {
        "id": id,
        "name": "Gold",
        "kind": kind,
        "offered": 12,
        "bought": 34,
        "radiant": 12,
        "boughtBy": {"won": 9.0, "of": 18.0},
        "inWinners": 0.75,
        "alone": {"won": 2.0, "of": 4.0},
        "firstTurn": 4.388888888888889,
        "played": 3.0294117647058822,
    }


def jlards_report(rows, cards=(), **fields):
    """A whole `jlards-sim --json` document over `rows`, with the report's own figures as given."""
    report = {
        "games": len(rows),
        "seconds": 1.0,
        "gamesAMinute": 60.0,
        "gameRows": list(rows),
        "a": {"won": 0.0, "of": float(len(rows))},
        "playerOne": {"won": 0.0, "of": float(len(rows))},
        "draws": 0,
        "turnsEach": 14.0,
        "turnsTenths": [],
        "reasons": {},
        "purchases": {"resource": 0.0, "valor": 0.0, "draft": 0.0, "prophet": 0.0},
        "finalValor": 0.0,
        "cards": list(cards),
        "turns": [],
        "decks": [],
        "nodes": 0.0,
        "mostNodes": 0,
        "decisions": 0,
        "faults": 0,
        "slowestDecisionMs": 12.5,
        "slowestDecisionSeed": "jlards:0",
        "meanDecisionMs": 4.5,
    }
    report.update(fields)
    return report


def write_report(path, report):
    path.write_text(json.dumps(report), encoding="utf-8")
    return path


def test_load_jlards_holds_games_to_the_reports_own_numbers():
    report = json.loads(JLARDS_SMALL.read_text(encoding="utf-8"))
    screen = load_jlards(JLARDS_SMALL)
    games = screen.games

    assert len(games) == report["games"] == len(report["gameRows"])
    assert list(games["seed"]) == [row["seed"] for row in report["gameRows"]]
    assert list(games["a_seat"]) == [row["aSeat"] for row in report["gameRows"]]
    # Per-game scores sum to policy a's own share, as `jlards-compare` scores them.
    assert games["score"].sum() == pytest.approx(report["a"]["won"])
    assert float(len(games)) == pytest.approx(report["a"]["of"])
    assert int((games["winner"] == "draw").sum()) == report["draws"]
    reasons = games.groupby("reason").size().to_dict()
    assert reasons == report["reasons"]
    winners = games.groupby("winner").size().to_dict()
    assert sum(winners.values()) == report["games"]
    # The joined report figures are the report's own numbers.
    assert (games["turns_each"] == report["turnsEach"]).all()
    assert (games["final_valor"] == report["finalValor"]).all()
    assert (games["nodes"] == report["nodes"]).all()
    assert (games["faults"] == report["faults"]).all()
    for kind, purchases in report["purchases"].items():
        assert (games[f"purchases_{kind}"] == purchases).all()
    # One row per report card row, with the report's own figures.
    assert len(screen.cards) == len(report["cards"])
    assert list(screen.cards["id"]) == [card["id"] for card in report["cards"]]
    first = screen.cards.iloc[0]
    expected = report["cards"][0]
    assert first["name"] == expected["name"]
    assert first["kind"] == expected["kind"]
    assert first["offered"] == expected["offered"]
    assert first["bought"] == expected["bought"]
    assert first["bought_by_won"] == expected["boughtBy"]["won"]
    assert first["bought_by_of"] == expected["boughtBy"]["of"]
    assert first["in_winners"] == expected["inWinners"]


def test_load_jlards_scores_a_win_a_draw_and_anything_else_like_jlards_compare(tmp_path):
    path = write_report(
        tmp_path / "scores.json",
        jlards_report(
            [
                jlards_row(0, "jlards:0", "p1", "p1"),
                jlards_row(1, "jlards:1", "p1", "p2"),
                jlards_row(2, "jlards:2", "p2", "p2"),
                jlards_row(3, "jlards:3", "p1", "draw", reason="turn-cap"),
                jlards_row(4, "jlards:4", "p1", "unfinished", reason="unfinished", actions=12),
            ]
        ),
    )
    scores = load_jlards(path).games.set_index("seed")["score"]
    assert scores["jlards:0"] == 1.0
    assert scores["jlards:1"] == 0.0
    assert scores["jlards:2"] == 1.0
    assert scores["jlards:3"] == 0.5
    assert scores["jlards:4"] == 0.0


def test_load_jlards_refuses_a_seed_read_twice(tmp_path):
    first = write_report(tmp_path / "first.json", jlards_report([jlards_row(0, "jlards:0")]))
    second = write_report(tmp_path / "second.json", jlards_report([jlards_row(0, "jlards:0")], faults=1))
    with pytest.raises(ValueError) as raised:
        load_jlards([first, second])
    message = str(raised.value)
    assert "game jlards:0 is also at" in message
    assert str(first) in message and str(second) in message


def test_load_jlards_names_the_file_and_row_it_cannot_read(tmp_path):
    rows = [jlards_row(0, "jlards:0"), {"game": 1, "seed": "jlards:1", "winner": "p1", "reason": "hero-death", "actions": 10}]
    path = write_report(tmp_path / "bad.json", jlards_report(rows))
    with pytest.raises(ValueError) as raised:
        load_jlards(path)
    assert f"{path}: row 2" in str(raised.value)
    assert "aSeat" in str(raised.value)


def test_load_jlards_names_the_json_rerun_for_what_is_not_a_report(tmp_path):
    plain = tmp_path / "plain.txt"
    plain.write_text("jlards:0 p1 wins\n", encoding="utf-8")
    with pytest.raises(ValueError, match="--json"):
        load_jlards(plain)

    one_row = tmp_path / "row.json"
    one_row.write_text(json.dumps(jlards_row()) + "\n", encoding="utf-8")
    with pytest.raises(ValueError, match="--json"):
        load_jlards(one_row)


def test_load_jlards_reads_a_blank_file_as_no_games(tmp_path):
    empty = tmp_path / "empty.json"
    empty.write_text("", encoding="utf-8")
    screen = load_jlards(empty)
    assert screen.games.empty
    assert screen.cards.empty


def test_load_jlards_refuses_an_unknown_purchase_kind(tmp_path):
    path = write_report(
        tmp_path / "kinds.json",
        jlards_report([jlards_row()], purchases={"resource": 1.0, "mana": 2.0}),
    )
    with pytest.raises(ValueError, match="unknown kind"):
        load_jlards(path)


def test_the_jlards_screen_floor_is_read_off_the_rust(tmp_path):
    # The screen's own floor, hard-coded like the Rust's own test: below it a screen measures nothing.
    assert jlards_screen_min_decided() == 20
    bare = tmp_path / "arena.rs"
    bare.write_text("pub const SOMETHING_ELSE: usize = 3;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no SCREEN_MIN_DECIDED"):
        jlards_screen_min_decided(bare)


def test_the_jlards_purchase_kinds_are_read_off_the_rust(tmp_path):
    kinds = jlards_purchase_kinds()
    assert kinds == ("resource", "valor", "draft", "prophet")
    text = JLARDS_KINDS_SOURCE_PATH.read_text(encoding="utf-8")
    assert kinds == tuple(re.findall(r'PileKind::\w+ => "([^"]+)"', text))
    bare = tmp_path / "jlards_sim.rs"
    bare.write_text("pub const SOMETHING_ELSE: u32 = 1;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no kind_name"):
        jlards_purchase_kinds(bare)


def test_load_jlards_holds_decisions_to_the_reports_own_numbers():
    report = json.loads(JLARDS_SMALL.read_text(encoding="utf-8"))
    screen = load_jlards(JLARDS_SMALL)
    decisions = screen.decisions

    assert len(decisions) == report["decisions"] > 0
    assert decisions["nodes"].mean() == pytest.approx(report["nodes"])
    assert decisions["nodes"].max() == report["mostNodes"]
    assert decisions.groupby("seed", sort=False).size().to_dict() == {
        row["seed"]: len(row["decisions"]) for row in report["gameRows"]
    }
    buys = decisions[decisions["type"] == "buy"]
    assert buys.groupby("pile").size().to_dict() == {
        card["id"]: card["bought"] for card in report["cards"] if card["bought"]
    }
    assert int(buys["radiant"].sum()) == sum(card["radiant"] for card in report["cards"])
    seats = decisions.merge(screen.games[["seed", "a_seat"]], on="seed")
    assert ((seats["seat"] == seats["a_seat"]) == (seats["policy"] == "a")).all()
    # A clean run: it searched, and no search panicked or fell back.
    searched = decisions[(decisions["reason"] == "search") & (decisions["nodes"] > 0)]
    assert not searched.empty
    assert (searched["determinizations"] > 0).all()
    assert (decisions["sim_panics"] == 0).all()
    assert not decisions["fallback"].any()


def test_load_jlards_reads_a_fallback_row_with_no_action(tmp_path):
    rows = [
        jlards_decision(None, "p2", 3, None, fallback=True, nodes=0, determinizations=0),
        jlards_decision({"type": "endTurn"}, "p2", 3, "fallback", fallback=True, simPanics=2),
        jlards_buy("jlorejlards-003", radiant=True),
    ]
    path = write_report(tmp_path / "fallback.json", jlards_report([{**jlards_row(), "decisions": rows}], faults=3))
    decisions = load_jlards(path).decisions
    assert list(decisions["policy"]) == ["b", "b", "a"]
    assert list(decisions["fallback"]) == [True, True, False]
    assert list(decisions["reason"]) == ["", "fallback", "search"]
    assert list(decisions["type"]) == ["", "endTurn", "buy"]
    assert list(decisions["sim_panics"]) == [0, 2, 0]
    assert list(decisions["pile"]) == ["", "", "jlorejlards-003"]
    assert list(decisions["radiant"]) == [False, False, True]
    assert decisions.iloc[0]["action"] is None
    assert decisions.iloc[1]["action"] == {"type": "endTurn"}


def test_load_jlards_reads_a_file_without_decisions(tmp_path):
    path = write_report(tmp_path / "old.json", jlards_report([jlards_row()], decisions=82))
    screen = load_jlards(path)
    assert len(screen.games) == 1
    assert screen.games.iloc[0]["decisions"] == 82
    assert screen.decisions.empty


@pytest.mark.parametrize("field", ["turn", "seat", "action", "reason", "nodes", "determinizations", "fallback", "simPanics"])
def test_load_jlards_names_the_decision_it_cannot_read(tmp_path, field):
    broken = jlards_decision({"type": "endTurn"})
    del broken[field]
    rows = [jlards_decision({"type": "endTurn"}), broken]
    path = write_report(tmp_path / "bad.json", jlards_report([{**jlards_row(), "decisions": rows}]))
    with pytest.raises(ValueError) as raised:
        load_jlards(path)
    assert f"{path}: row 1, decision 2" in str(raised.value)
    assert field in str(raised.value)


def test_share_text_matches_jlards_sim_format():
    """`Share::text` (`jlards_sim.rs`): `100*rate:.1f%` with `±100*margin:.1f`."""
    assert share_text(0.0, 4.0) == "0.0% ±0.0"
    assert share_text(9.0, 18.0) == "50.0% ±23.1"
    assert share_text(3.0, 4.0) == "75.0% ±42.4"
    assert share_text(1.0, 3.0) == "33.3% ±53.3"
    assert share_text(0.0, 0.0) == "0.0% ±0.0"


def test_paired_interval_matches_arena_edge_cases():
    """`arena::paired_interval`: the empty and single-edge intervals span [-1, 1], and a wide
    spread clamps there."""
    assert paired_interval([]) == (0.0, -1.0, 1.0)
    assert paired_interval([0.5]) == (0.5, -1.0, 1.0)
    assert paired_interval([1.0, -1.0]) == (0.0, -1.0, 1.0)
    mean, low, high = paired_interval([0.5, -0.5, 0.5, -0.5])
    assert mean == pytest.approx(0.0)
    assert (low, high) == pytest.approx((-0.5658032638058332, 0.5658032638058332))


def test_signed_matches_screen_verdict():
    """`screen_verdict::signed`: the share with its sign, to three places."""
    assert signed(0.125) == "+0.125"
    assert signed(-1.0) == "-1.000"
    assert signed(0.0) == "+0.000"


def test_server_min_sample_reads_shared_config(tmp_path):
    """The server's `CARD_STATS_MIN_SAMPLE`, read off `shared`'s config."""
    assert server_min_sample() == 20
    text = SHARED_CONFIG_SOURCE_PATH.read_text(encoding="utf-8")
    assert f"CARD_STATS_MIN_SAMPLE: i64 = {server_min_sample()};" in text
    bare = tmp_path / "config.rs"
    bare.write_text("pub const SOMETHING_ELSE: i64 = 3;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no CARD_STATS_MIN_SAMPLE"):
        server_min_sample(bare)


def test_binomial_tail_answers_at_screen_sizes():
    """The `gate.rs` distribution loop sums the same tail as the old `math.comb` form where both
    run, and answers at screen sizes where the old form overflows."""
    def old_tail(games, rate, wins):
        if wins <= 0:
            return 1.0
        if wins > games:
            return 0.0
        return math.fsum(
            math.comb(games, made) * rate**made * (1.0 - rate) ** (games - made)
            for made in range(wins, games + 1)
        )

    assert _binomial_tail(20, 0.5, 0) == 1.0
    assert _binomial_tail(20, 0.5, 21) == 0.0
    for games, rate, wins in ((20, 0.5, 14), (50, 0.75, 37), (200, 0.6, 130), (400, 0.9, 370)):
        assert _binomial_tail(games, rate, wins) == pytest.approx(old_tail(games, rate, wins), abs=3.3e-16)
    assert isinstance(_binomial_tail(2000, 0.5, 1000), float)
    with pytest.raises(OverflowError):
        old_tail(2000, 0.5, 1000)


def test_load_jlards_maps_the_slowest_fields_onto_the_games_columns(tmp_path):
    rows = [
        {**jlards_row(0, "jlards:0"), "decisions": [jlards_buy("jlorejlards-003")] * 8},
        {
            **jlards_row(1, "jlards:1", "p2"),
            "slowestDecisionMs": 30.0,
            "slowestDecisionSeat": "p1",
            "slowestDecisionAt": 41,
            "decisions": [jlards_buy("jlorejlards-003", "p2")] * 42,
        },
    ]
    path = write_report(
        tmp_path / "timed.json",
        jlards_report(rows, slowestDecisionMs=30.0, slowestDecisionSeed="jlards:1", meanDecisionMs=9.0),
    )
    games = load_jlards(path).games
    first, second = games.iloc[0], games.iloc[1]
    assert (first["slowest_decision_ms"], first["slowest_decision_seat"]) == (12.5, "p1")
    assert first["slowest_decision_at"] == 7
    assert (second["slowest_decision_ms"], second["slowest_decision_seat"]) == (30.0, "p1")
    assert second["slowest_decision_at"] == 41
    # The report's slowest seed and mean ride along on every row.
    assert (second["slowest_decision_seed"], second["mean_decision_ms"]) == ("jlards:1", 9.0)
    assert (first["slowest_decision_seed"], first["mean_decision_ms"]) == ("jlards:1", 9.0)


def test_load_jlards_numbers_each_decision_by_its_action(tmp_path):
    rows = [{**jlards_row(), "decisions": [jlards_buy("jlorejlards-003")] * 3}]
    decisions = load_jlards(write_report(tmp_path / "at.json", jlards_report(rows))).decisions
    assert list(decisions["at"]) == [0, 1, 2]


@pytest.mark.parametrize("field", ["slowestDecisionMs", "slowestDecisionSeat", "slowestDecisionAt"])
def test_load_jlards_refuses_a_game_row_without_its_slowest_fields(tmp_path, field):
    row = jlards_row()
    del row[field]
    path = write_report(tmp_path / "bad.json", jlards_report([row]))
    with pytest.raises(ValueError) as raised:
        load_jlards(path)
    assert f"{path}: row 1" in str(raised.value)
    assert field in str(raised.value)


@pytest.mark.parametrize("field", ["slowestDecisionMs", "slowestDecisionSeed", "meanDecisionMs"])
def test_load_jlards_refuses_a_report_without_its_slowest_figures(tmp_path, field):
    report = jlards_report([jlards_row()])
    del report[field]
    path = write_report(tmp_path / "bad.json", report)
    with pytest.raises(ValueError) as raised:
        load_jlards(path)
    assert "--json" in str(raised.value)
    assert field in str(raised.value)


def test_load_jlards_reads_null_timings_as_no_timed_decision(tmp_path):
    row = {
        **jlards_row(),
        "slowestDecisionMs": None,
        "slowestDecisionSeat": None,
        "slowestDecisionAt": None,
    }
    report = jlards_report(
        [row], slowestDecisionMs=None, slowestDecisionSeed=None, meanDecisionMs=None
    )
    games = load_jlards(write_report(tmp_path / "null.json", report)).games
    assert len(games) == 1
    first = games.iloc[0]
    assert first["slowest_decision_ms"] != first["slowest_decision_ms"]  # NaN
    assert first["slowest_decision_seat"] == ""
    assert str(first["slowest_decision_at"]) == "<NA>"
    assert first["slowest_decision_seed"] == ""
    assert first["mean_decision_ms"] != first["mean_decision_ms"]  # NaN


@pytest.mark.parametrize(
    "field,value",
    [
        ("slowestDecisionMs", "slow"),
        ("slowestDecisionSeat", 7),
        ("slowestDecisionAt", "early"),
    ],
)
def test_load_jlards_refuses_a_mistyped_slowest_field(tmp_path, field, value):
    row = jlards_row()
    row[field] = value
    path = write_report(tmp_path / "bad.json", jlards_report([row]))
    with pytest.raises(ValueError) as raised:
        load_jlards(path)
    assert f"{path}: row 1" in str(raised.value)
    assert field in str(raised.value)

