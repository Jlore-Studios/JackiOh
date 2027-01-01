"""R377's card win rates: the loader's figures against the Rust's (`jackioh_engine::card_stats`), and the
sweep and generation loaders.

The fixture is a development run (`cargo jackioh stats --games 40`) and its report is what
`cargo jackioh stats report` printed over it, so these tests hold the notebooks' arithmetic to the engine's.
The hand-written records are the engine's own R377 test, counted on the fingers.
"""

import json
import math
import re
from pathlib import Path

import pandas as pd
import pytest
from helpers import record, seat, write_records
from jackioh_records import (
    AI_SWEEP_FIELDS,
    STATS_SOURCE_PATH,
    SWEEP_SOURCE_PATH,
    BREAKDOWNS,
    ai_held_cards,
    ai_sweep,
    card_stats,
    game_modes,
    game_sources,
    load,
    load_catalog,
    load_generations,
    loser_draws_reasons,
    load_sweep,
    load_sweep_pass2,
    load_sweep_suspects,
    source_filters,
    sweep_faces,
)

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
RATE_TOLERANCE = 1e-9

# The report names its breakdowns the way the wire does.
WIRE_NAMES = {
    "in_deck": "inDeck",
    "opening_hand": "openingHand",
    "going_first": "goingFirst",
    "going_second": "goingSecond",
    "played": "played",
    "drawn_not_played": "drawnNotPlayed",
    "not_drawn": "notDrawn",
}


def tally(stats, card, breakdown):
    row = stats[stats["card"] == card].iloc[0]
    return (
        int(row[f"{breakdown}_games"]),
        int(row[f"{breakdown}_wins"]),
        int(row[f"{breakdown}_draws"]),
    )


def assert_matches_report(stats, report):
    """Every figure of the Rust report: integers exactly, rates to RATE_TOLERANCE."""
    assert stats.attrs["games"] == report["games"]
    assert stats.attrs["decks"] == report["decks"]
    assert list(stats["card"]) == [row["card"] for row in report["cards"]]
    for row, expected in zip(stats.to_dict("records"), report["cards"], strict=True):
        rates = {}
        for breakdown in BREAKDOWNS:
            want = expected[WIRE_NAMES[breakdown]]
            assert row[f"{breakdown}_games"] == want["games"], (row["card"], breakdown)
            assert row[f"{breakdown}_wins"] == want["wins"], (row["card"], breakdown)
            assert row[f"{breakdown}_draws"] == want["draws"], (row["card"], breakdown)
            if want["games"] == 0:
                assert math.isnan(row[f"{breakdown}_rate"]), (row["card"], breakdown)
                rates[breakdown] = None
            else:
                rates[breakdown] = want["wins"] / want["games"]
                assert row[f"{breakdown}_rate"] == pytest.approx(rates[breakdown], abs=RATE_TOLERANCE)
        # The played delta, in percentage points, shows nothing while either side has no games.
        if rates["played"] is None or rates["drawn_not_played"] is None:
            assert math.isnan(row["played_delta"]), row["card"]
        else:
            delta = 100 * (rates["played"] - rates["drawn_not_played"])
            assert row["played_delta"] == pytest.approx(delta, abs=RATE_TOLERANCE), row["card"]
        # The drawn delta, in percentage points, shows nothing while the drawn or the never-drawn
        # side has no games.
        drawn_games = row["played_games"] + row["drawn_not_played_games"]
        if drawn_games == 0 or row["not_drawn_games"] == 0:
            assert math.isnan(row["drawn_delta"]), row["card"]
            assert expected["drawnDelta"] is None, row["card"]
        else:
            drawn_rate = (row["played_wins"] + row["drawn_not_played_wins"]) / drawn_games
            assert row["drawn_delta"] == pytest.approx(
                100 * (drawn_rate - rates["not_drawn"]), abs=RATE_TOLERANCE
            ), row["card"]
            assert row["drawn_delta"] == pytest.approx(
                100 * expected["drawnDelta"], abs=RATE_TOLERANCE
            ), row["card"]


def test_card_stats_equals_the_rust_report_on_the_fixture():
    report = json.loads((FIXTURES / "dev-40.report.json").read_text(encoding="utf-8"))
    assert report["filter"]["source"] == "all"
    assert report["games"] == 40 and report["cards"]
    stats = card_stats(load(FIXTURES / "dev-40.jsonl"), source="all")
    assert_matches_report(stats, report)


def test_card_stats_reads_live_games_unless_a_development_run_is_asked_for_by_name():
    records = load(FIXTURES / "dev-40.jsonl")
    assert set(records.games["source"]) == {"dev"}
    live = card_stats(records)
    assert live.attrs["games"] == 0 and live.attrs["decks"] == 0
    assert live.empty
    assert card_stats(records, source="dev").attrs["games"] == 40
    # Both seats of a development game are the AI's, and the run files every game under one patch.
    patch = records.games["patch"].iloc[0]
    everything = card_stats(records, source="all")
    for narrowed in (
        card_stats(records, source="dev"),
        card_stats(records, source="all", pilot="ai"),
        card_stats(records, source="all", mode="random", patch=patch),
    ):
        assert narrowed.equals(everything)
    assert card_stats(records, source="all", pilot="human").empty
    assert card_stats(records, source="all", mode="bo1").empty
    assert card_stats(records, source="all", patch="v0.0.0").empty


def test_every_card_of_the_fixture_is_in_the_catalog():
    catalog = load_catalog()
    stats = card_stats(load(FIXTURES / "dev-40.jsonl"), source="all")
    assert set(stats["card"]) <= set(catalog.index)
    core_001 = catalog.loc["core-001"]
    assert (core_001["name"], core_001["set"], core_001["rarity"], core_001["type"]) == (
        "Big D-fender",
        "Core",
        "Common",
        "Unit",
    )
    assert core_001["cost"] == 2 and core_001["tags"] == ("Human",)


def test_counts_each_deck_once_per_game_a_mirror_once_per_deck_and_a_draw_as_a_game_not_won(tmp_path):
    path = write_records(
        tmp_path / "hand.jsonl",
        [
            # p1 wins going first. p1 opens with a, draws b and plays a; c stays in its library.
            record(
                "g1",
                seat(["a", "b", "c"], ["a"], ["b"], ["a"]),
                # p2 holds a too: the mirror counts it once more, as a loss going second.
                seat(["a", "d"], ["core-t-coin", "d"], ["a"], ["d"]),
            ),
            # p2 wins going second with a in its opening hand, played twice (still one game).
            record(
                "g2",
                seat(["b", "c"], ["b", "c"], [], ["c"]),
                seat(["a", "b"], ["a"], [], ["a", "a"]),
                winner="p2",
            ),
            # A draw: both decks hold b, drawn and never played.
            record("g3", seat(["b"], [], ["b"], []), seat(["b"], ["b"], [], []), winner="draw"),
        ],
    )
    stats = card_stats(load(path))
    assert (stats.attrs["games"], stats.attrs["decks"]) == (3, 6)
    assert list(stats["card"]) == ["a", "b", "c", "d"]

    # (games, wins, draws)
    assert tally(stats, "a", "in_deck") == (3, 2, 0)
    assert tally(stats, "a", "opening_hand") == (2, 2, 0)
    assert tally(stats, "a", "going_first") == (1, 1, 0)
    assert tally(stats, "a", "going_second") == (2, 1, 0)
    assert tally(stats, "a", "played") == (2, 2, 0)
    assert tally(stats, "a", "drawn_not_played") == (1, 0, 0)

    assert tally(stats, "b", "in_deck") == (5, 2, 2)
    assert tally(stats, "b", "opening_hand") == (2, 0, 1)
    assert tally(stats, "b", "played") == (0, 0, 0)
    # g1 p1 (drawn), g2 p1 (opening), g3 both: never played. g2 p2 held b and never drew it.
    assert tally(stats, "b", "drawn_not_played") == (4, 1, 2)

    # c never reached g1's hand, so it is in neither side of the delta there.
    assert tally(stats, "c", "in_deck")[0] == 2
    assert tally(stats, "c", "played") == (1, 0, 0)
    assert tally(stats, "c", "drawn_not_played") == (0, 0, 0)

    # Never drawn is in deck less both drawn sides: a drew everywhere, b missed g2's p2, c g1's p1.
    assert tally(stats, "a", "not_drawn") == (0, 0, 0)
    assert tally(stats, "b", "not_drawn") == (1, 1, 0)
    assert tally(stats, "c", "not_drawn") == (1, 1, 0)

    # The Coin was in an opening hand and is in no deck, so it has no entry.
    assert "core-t-coin" not in set(stats["card"])

    # a: played 2 of 2 won, drawn and not played 0 of 1; no rate where there are no games, and no delta.
    row = stats.set_index("card")
    assert row.loc["a", "played_delta"] == pytest.approx(100.0)
    assert math.isnan(row.loc["b", "played_rate"]) and math.isnan(row.loc["b", "played_delta"])
    assert math.isnan(row.loc["c", "drawn_not_played_rate"]) and math.isnan(row.loc["c", "played_delta"])
    assert row.loc["b", "in_deck_rate"] == pytest.approx(2 / 5)
    # The drawn delta: b drew 1 of 4 and missed a win, c drew a loss and missed a win, a drew everywhere.
    assert row.loc["b", "drawn_delta"] == pytest.approx(-75.0)
    assert row.loc["c", "drawn_delta"] == pytest.approx(-100.0)
    assert math.isnan(row.loc["a", "drawn_delta"])


def test_filters_by_source_mode_patch_and_pilot_and_counts_only_games_with_a_seat_it_counts(tmp_path):
    def simple(id, **fields):
        return record(id, seat(["a", "b", "c"]), seat(["a", "b", "c"]), **fields)

    path = write_records(
        tmp_path / "filters.jsonl",
        [
            simple("1", mode="bo1", patch="v0.1.1"),
            simple("2", mode="random", patch="v0.1.1"),
            simple("3", mode="bo3", patch="v0.2.3"),
            # One human seat, one AI seat; the AI's deck holds only z.
            record(
                "4",
                seat(["a", "b", "c"]),
                seat(["z"]),
                winner="p2",
                mode="random",
                patch="v0.2.3",
                pilots=("human", "ai"),
            ),
            record(
                "dev:v0.2.3:dev:1",
                seat(["a"]),
                seat(["a"]),
                source="dev",
                mode="random",
                patch="v0.2.3",
                pilots=("ai", "ai"),
            ),
        ],
    )
    records = load(path)

    def games(**filters):
        return card_stats(records, **filters).attrs["games"]

    assert games() == 4
    assert games(mode="random") == 2
    assert games(patch="v0.2.3") == 2
    assert games(mode="random", patch="v0.2.3") == 1
    assert games(mode="bo1", patch="v0.2.3") == 0
    assert games(source="dev") == 1
    assert games(source="all") == 5
    assert games(source="all", mode="random", patch="v0.2.3") == 2

    human = card_stats(records, pilot="human")
    assert human.attrs["decks"] == 7
    assert list(human["card"]) == ["a", "b", "c"]
    ai = card_stats(records, pilot="ai")
    assert (ai.attrs["games"], ai.attrs["decks"]) == (1, 1)
    assert list(ai["card"]) == ["z"]
    assert tally(ai, "z", "in_deck") == (1, 1, 0)
    unified = card_stats(records, pilot="unified")
    assert unified.attrs["decks"] == 8
    assert tally(unified, "a", "in_deck")[0] == 7


def test_r807000_names_no_pilot_and_counts_every_seat_of_every_source(tmp_path):
    path = write_records(
        tmp_path / "bot.jsonl",
        [
            # A person (p1) against a ladder bot (p2, the `ai` pilot), and a development game.
            record("m1", seat(["a", "b"]), seat(["z"]), winner="p2", pilots=("human", "ai")),
            record("dev:v0.1.1:dev:1", seat(["a"]), seat(["z"]), source="dev", pilots=("ai", "ai")),
        ],
    )
    records = load(path)

    live = card_stats(records)
    assert (live.attrs["games"], live.attrs["decks"]) == (1, 2)
    assert live.attrs["filter"]["pilot"] == "unified"
    assert list(live["card"]) == ["a", "b", "z"]
    assert live.equals(card_stats(records, pilot="unified"))
    # One pilot's seats, asked for.
    human = card_stats(records, pilot="human")
    assert (human.attrs["decks"], list(human["card"])) == (1, ["a", "b"])
    assert list(card_stats(records, pilot="ai")["card"]) == ["z"]
    # Development data, alone or with the live games, counts every seat unless a pilot is named.
    for source, decks in (("dev", 2), ("all", 4)):
        read = card_stats(records, source=source)
        assert (read.attrs["filter"]["pilot"], read.attrs["decks"]) == ("unified", decks)


def test_a_fled_game_scores_its_winner_a_win_and_its_loser_a_draw(tmp_path):
    path = write_records(
        tmp_path / "fled.jsonl",
        [
            record("f1", seat(["a"]), seat(["b"]), winner="p1", reason="fled"),
            record("f2", seat(["a"]), seat(["b"]), winner="p1"),
            record("f3", seat(["a"]), seat(["b"]), winner="draw", reason="fled"),
        ],
    )
    records = load(path)
    results = {(row.game, row.seat): row.result for row in records.seats.itertuples()}
    assert (results["f1", "p1"], results["f1", "p2"]) == ("win", "draw")
    # A game that ended by a hero's death still scores its loser a loss, and a drawn game stays drawn.
    assert (results["f2", "p1"], results["f2", "p2"]) == ("win", "loss")
    assert (results["f3", "p1"], results["f3", "p2"]) == ("draw", "draw")

    fled = load(write_records(tmp_path / "one.jsonl", [record("f1", seat(["a"]), seat(["b"]), reason="fled")]))
    stats = card_stats(fled)
    assert tally(stats, "a", "in_deck") == (1, 1, 0)
    assert tally(stats, "b", "in_deck") == (1, 0, 1)


def test_loser_draws_reasons_are_read_off_engine_config_ts(tmp_path):
    assert loser_draws_reasons() == ("fled",)
    bare = tmp_path / "engineConfig.ts"
    bare.write_text("export const HAND_CAP = 10;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no LOSER_DRAWS_REASONS"):
        loser_draws_reasons(bare)
    empty = tmp_path / "empty.ts"
    empty.write_text("export const LOSER_DRAWS_REASONS: readonly GameOverReason[] = [];\n", encoding="utf-8")
    with pytest.raises(ValueError, match="names no reason"):
        loser_draws_reasons(empty)
    other = tmp_path / "other.ts"
    other.write_text('export const LOSER_DRAWS_REASONS: readonly GameOverReason[] = ["a", "b"];\n', encoding="utf-8")
    assert loser_draws_reasons(other) == ("a", "b")


def test_refuses_a_filter_it_does_not_know_rather_than_reading_something_else(tmp_path):
    records = load(write_records(tmp_path / "one.jsonl", [record("1", seat(["a"]), seat(["b"]))]))
    for bad in ({"source": "practice"}, {"mode": "bo5"}, {"pilot": "robot"}):
        with pytest.raises(ValueError, match="must be one of"):
            card_stats(records, **bad)


def test_card_stats_filter_words_are_read_off_the_rust(tmp_path):
    assert game_sources() == ("live", "dev")
    assert source_filters() == ("live", "dev", "all")
    assert game_modes() == ("bo1", "bo3", "random")

    stats_text = STATS_SOURCE_PATH.read_text(encoding="utf-8")

    def words_of(enum):
        block = re.search(rf"pub enum {enum} \{{(.*?)\n\}}", stats_text, re.DOTALL)
        assert block is not None, f"stats.rs has no pub enum {enum}"
        return tuple(re.findall(r'"([^"]+)"', block[1]))

    assert game_sources() == words_of("GameSource")
    assert source_filters() == words_of("SourceFilter")
    assert game_modes() == words_of("GameMode")

    records = load(write_records(tmp_path / "one.jsonl", [record("1", seat(["a"]), seat(["b"]))]))
    for source in source_filters():
        card_stats(records, source=source)
    for mode in game_modes():
        card_stats(records, source="all", mode=mode)
    for bad in ({"source": "practice"}, {"mode": "bo5"}):
        with pytest.raises(ValueError, match="must be one of"):
            card_stats(records, **bad)

    bare = tmp_path / "stats.rs"
    bare.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    for reader in (game_sources, source_filters, game_modes):
        with pytest.raises(ValueError, match=re.escape(str(bare))):
            reader(bare)


# The loaders for the sweep and the AI's generations (the third notebook's inputs).

REPO_ROOT = Path(__file__).resolve().parents[2]


def sweep_line(card, tier, **fields):
    line = {
        "defId": card,
        "games": 8,
        "drawnGames": 4,
        "affordableTurns": 5,
        "plays": 4,
        "errors": 0,
        "timeouts": 0,
        "evalDeltaSum": 20.0,
        "evalDeltaCount": 4,
        "tier": tier,
        "flags": [],
        "unswept": False,
    }
    line.update(fields)
    return line


def test_load_sweep_reads_the_fixtures_lines_one_row_per_card_and_tier():
    sweep = load_sweep(FIXTURES / "sweep-small.jsonl")
    # The fixture also holds pass-2 lines, which `load_sweep` skips.
    lines = [json.loads(line) for line in (FIXTURES / "sweep-small.jsonl").read_text(encoding="utf-8").splitlines()]
    lines = [line for line in lines if "defId" in line]

    assert [(row.card, row.tier) for row in sweep.itertuples()] == [(line["defId"], line["tier"]) for line in lines]
    assert len(sweep) == 10 and set(sweep["tier"]) == {"easy", "hard"}
    # The fixture's lines predate faces (#4466): every one reads as a base line.
    assert set(sweep["face"]) == {"base"}
    for row, line in zip(sweep.to_dict("records"), lines, strict=True):
        assert row["games"] == line["games"]
        assert row["drawn_games"] == line["drawnGames"]
        assert row["affordable_turns"] == line["affordableTurns"]
        assert row["draw_cast_games"] == line.get("drawCastGames", 0)
        assert row["playable_turns"] == line.get("playableTurns", 0)
        assert row["plays"] == line["plays"]
        assert row["uses"] == line.get("uses", 0)
        assert row["landed_uses"] == line.get("landedUses", 0)
        assert row["errors"] == line["errors"] and row["timeouts"] == line["timeouts"]
        assert row["raw_timeouts"] == line.get("rawTimeouts", 0)
        assert row["eval_delta_sum"] == line["evalDeltaSum"] and row["eval_delta_count"] == line["evalDeltaCount"]
        assert row["eval_delta_mean"] == pytest.approx(line["evalDeltaSum"] / line["evalDeltaCount"])
        assert row["losing_plays"] == line.get("losingPlays", 0)
        assert row["flags"] == line["flags"] and row["unswept"] == line["unswept"]
    for column in ("draw_cast_games", "uses", "landed_uses"):
        assert sweep[column].dtype == "int64", column
    # The two core-001 lines carry the nonzero counters; the older eight predate all three fields.
    nonzero = sweep.set_index(["card", "tier"])
    assert nonzero.loc[("core-001", "easy"), "uses"] == 6
    assert nonzero.loc[("core-001", "easy"), "landed_uses"] == 3
    assert nonzero.loc[("core-001", "easy"), "draw_cast_games"] == 2
    assert nonzero.loc[("core-001", "hard"), "uses"] == 5
    assert sweep["games"].dtype == "int64" and sweep["eval_delta_mean"].dtype == "float64"
    assert sweep["unswept"].dtype == "bool"
    # The fixture's pass-1 lines predate `rawTimeouts` (R977000): every one reads 0.
    assert sweep["raw_timeouts"].dtype == "int64" and set(sweep["raw_timeouts"]) == {0}
    assert set(sweep["card"]) <= set(load_catalog().index)


def test_load_sweep_keeps_the_flags_as_a_list_and_no_plays_as_no_mean(tmp_path):
    path = write_records(
        tmp_path / "flags.jsonl",
        [
            sweep_line("a", "easy", flags=["error", "selfHarm"], errors=2, evalDeltaSum=-200.0),
            sweep_line("a", "hard"),
            sweep_line("b", "easy", flags=["neverPlayed"], plays=0, evalDeltaSum=0.0, evalDeltaCount=0),
            sweep_line("c", "easy", affordableTurns=0, plays=0, evalDeltaSum=0.0, evalDeltaCount=0, unswept=True),
        ],
    )
    sweep = load_sweep(path).set_index(["card", "tier"])
    assert sweep.loc[("a", "easy"), "flags"] == ["error", "selfHarm"]
    assert sweep.loc[("a", "easy"), "eval_delta_mean"] == -50.0
    assert sweep.loc[("a", "hard"), "flags"] == []
    # A card with no plays has no mean (the Rust divides by one there; a table must not show a mean of zero).
    assert math.isnan(sweep.loc[("b", "easy"), "eval_delta_mean"])
    assert sweep.loc[("c", "easy"), "unswept"]


def test_load_sweep_reads_the_raw_timeouts_beside_the_counted_ones_and_0_for_a_line_with_none(tmp_path):
    path = write_records(
        tmp_path / "raw.jsonl",
        [
            # Twelve slow decisions, all cleared by the re-timer: nothing counted, nothing flagged.
            sweep_line("a", "easy", rawTimeouts=12),
            sweep_line("a", "hard", flags=["timeout"], timeouts=2, rawTimeouts=5),
            # A line that predates the field.
            sweep_line("b", "easy"),
        ],
    )
    table = load_sweep(path)
    columns = list(table.columns)
    assert columns.index("raw_timeouts") == columns.index("timeouts") + 1
    assert table["raw_timeouts"].dtype == "int64"
    sweep = table.set_index(["card", "tier"])
    counted_and_raw = sweep[["timeouts", "raw_timeouts"]].itertuples(index=False, name=None)
    assert list(counted_and_raw) == [(0, 12), (2, 5), (0, 0)]
    # Raw bans, watches and clears nothing: the flags stay as the lines wrote them.
    assert sweep.loc[("a", "easy"), "flags"] == []
    assert sweep.loc[("a", "hard"), "flags"] == ["timeout"]


def test_load_sweep_reads_playable_turns_and_losing_plays_and_0_for_a_line_without_them(tmp_path):
    path = write_records(
        tmp_path / "playable.jsonl",
        [
            sweep_line("a", "easy", playableTurns=6, losingPlays=2),
            sweep_line("a", "hard", playableTurns=0, losingPlays=0),
            # A line from a slice before R2425000 names neither count.
            sweep_line("b", "easy"),
        ],
    )
    table = load_sweep(path)
    columns = list(table.columns)
    assert columns.index("draw_cast_games") == columns.index("affordable_turns") + 1
    assert columns.index("playable_turns") == columns.index("draw_cast_games") + 1
    assert columns.index("losing_plays") == columns.index("eval_delta_mean") + 1
    assert table["playable_turns"].dtype == "int64" and table["losing_plays"].dtype == "int64"
    sweep = table.set_index(["card", "tier"])
    assert sweep.loc[("a", "easy"), "playable_turns"] == 6
    assert sweep.loc[("a", "easy"), "losing_plays"] == 2
    assert sweep.loc[("a", "hard"), "playable_turns"] == 0
    assert sweep.loc[("a", "hard"), "losing_plays"] == 0
    assert sweep.loc[("b", "easy"), "playable_turns"] == 0
    assert sweep.loc[("b", "easy"), "losing_plays"] == 0


def test_load_sweep_reads_the_fixtures_capped_games_and_winning_plays_as_0():
    lines = [json.loads(line) for line in (FIXTURES / "sweep-small.jsonl").read_text(encoding="utf-8").splitlines()]
    # The fixture's pass-1 lines predate both fields, so every row reads 0 for them.
    assert not any("cappedGames" in line or "winningPlays" in line for line in lines if "defId" in line)
    sweep = load_sweep(FIXTURES / "sweep-small.jsonl")
    for column in ("capped_games", "winning_plays"):
        assert sweep[column].dtype == "int64" and set(sweep[column]) == {0}


def test_load_sweep_reads_capped_games_and_winning_plays_and_0_for_a_line_without_them(tmp_path):
    path = write_records(
        tmp_path / "capped.jsonl",
        [
            # A capped game is also a timeout (R5248000); winning plays sit beside the losing ones (R390).
            sweep_line("a", "easy", timeouts=3, rawTimeouts=3, cappedGames=2, losingPlays=1, winningPlays=5),
            sweep_line("b", "easy"),
        ],
    )
    table = load_sweep(path)
    columns = list(table.columns)
    assert columns.index("capped_games") == columns.index("raw_timeouts") + 1
    assert columns.index("winning_plays") == columns.index("losing_plays") + 1
    assert table["capped_games"].dtype == "int64" and table["winning_plays"].dtype == "int64"
    sweep = table.set_index(["card", "tier"])
    assert (sweep.loc[("a", "easy"), "capped_games"], sweep.loc[("a", "easy"), "winning_plays"]) == (2, 5)
    assert sweep.loc[("a", "easy"), "timeouts"] - sweep.loc[("a", "easy"), "capped_games"] == 1
    assert (sweep.loc[("b", "easy"), "capped_games"], sweep.loc[("b", "easy"), "winning_plays"]) == (0, 0)
    # Neither reads a flag: the line's flags are the sweep's, as written.
    assert list(sweep.loc[("a", "easy"), "flags"]) == []


def test_load_sweep_reads_uses_landed_uses_and_draw_cast_games_and_0_for_a_line_without_them(tmp_path):
    path = write_records(
        tmp_path / "uses.jsonl",
        [
            sweep_line("a", "easy", drawCastGames=3, uses=6, landedUses=2),
            sweep_line("a", "hard", drawCastGames=0, uses=0, landedUses=0),
            # A line from a slice before R6496000 and R6622000 names none of the three counters.
            sweep_line("b", "easy"),
        ],
    )
    table = load_sweep(path)
    columns = list(table.columns)
    assert columns.index("draw_cast_games") == columns.index("affordable_turns") + 1
    assert columns.index("uses") == columns.index("plays") + 1
    assert columns.index("landed_uses") == columns.index("uses") + 1
    for column in ("draw_cast_games", "uses", "landed_uses"):
        assert table[column].dtype == "int64", column
    sweep = table.set_index(["card", "tier"])
    counted = sweep[["draw_cast_games", "uses", "landed_uses"]].itertuples(index=False, name=None)
    assert list(counted) == [(3, 6, 2), (0, 0, 0), (0, 0, 0)]
    # Report-only counters: the flags stay as the lines wrote them.
    assert sweep.loc[("a", "easy"), "flags"] == []


def test_load_sweep_reads_the_first_failing_game_and_blank_for_a_line_without_one(tmp_path):
    erred = {"seed": "sweep:easy:a:5", "error": {"seat": "p1", "message": "controller ai threw: boom"}}
    slow = {"seed": "sweep:hard:a:2"}

    def lines(with_failures):
        failure = (lambda value: {"firstFailure": value}) if with_failures else (lambda value: {})
        return [
            sweep_line("a", "easy", flags=["error"], errors=1, **failure(erred)),
            sweep_line("a", "hard", flags=["timeout"], timeouts=1, **failure(slow)),
            sweep_line("b", "easy"),
        ]

    table = load_sweep(write_records(tmp_path / "with.jsonl", lines(True)))
    plain = load_sweep(write_records(tmp_path / "without.jsonl", lines(False)))
    by_key = table.set_index(["card", "tier"])
    shown = ["first_failure_seed", "first_failure_seat", "first_failure_message"]
    assert list(by_key.loc[("a", "easy"), shown]) == ["sweep:easy:a:5", "p1", "controller ai threw: boom"]
    assert list(by_key.loc[("a", "hard"), shown]) == ["sweep:hard:a:2", "", ""]
    # A line with no failed game, and a line from an older slice, read "".
    assert list(by_key.loc[("b", "easy"), shown]) == ["", "", ""]
    assert (plain[shown] == "").all().all()
    assert list(table.columns[-3:]) == shown
    for name in shown:
        assert table[name].dtype == "str", name
    # Display only: the flags are unchanged with and without the failures.
    assert table["flags"].tolist() == plain["flags"].tolist()


@pytest.mark.parametrize("failure", ["boom", {"error": {"seat": "p1", "message": "x"}}, {"seed": "s", "error": "x"}])
def test_load_sweep_names_the_line_of_a_malformed_first_failure(tmp_path, failure):
    path = write_records(tmp_path / "bad.jsonl", [sweep_line("a", "easy", firstFailure=failure)])
    with pytest.raises(ValueError, match="line 1: not a sweep result"):
        load_sweep(path)


def test_load_sweep_reads_several_files_skips_pass_2_lines_and_ignores_fields_it_does_not_know(tmp_path):
    first = write_records(tmp_path / "a.jsonl", [sweep_line("a", "easy")])
    pass_2 = {"forced": "a", "tier": "easy", "games": 24, "cards": [], "suspects": []}
    second = write_records(tmp_path / "b.jsonl", [sweep_line("b", "hard", somethingNew=[1]), pass_2])
    sweep = load_sweep([second, str(first)])
    assert [(row.card, row.tier) for row in sweep.itertuples()] == [("b", "hard"), ("a", "easy")]
    assert list(load_sweep(first)["card"]) == ["a"]
    # No lines is an empty table with its columns, not an error.
    empty = tmp_path / "empty.jsonl"
    empty.write_text("\n", encoding="utf-8")
    assert load_sweep(empty).empty and "eval_delta_mean" in load_sweep(empty).columns


def test_load_sweep_names_the_file_and_line_it_cannot_read_and_a_card_and_tier_it_has_read(tmp_path):
    good = json.dumps(sweep_line("a", "easy"))
    garbled = tmp_path / "garbled.jsonl"
    garbled.write_text(good + "\nnot json\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"garbled\.jsonl: line 2: not a sweep result"):
        load_sweep(garbled)
    partial = tmp_path / "partial.jsonl"
    partial.write_text(good + '\n{"defId": "b"}\n', encoding="utf-8")
    with pytest.raises(ValueError, match=r"partial\.jsonl: line 2: not a sweep result"):
        load_sweep(partial)
    # A slice cut short and run again writes its finished cards twice; the table would count them twice.
    again = write_records(
        tmp_path / "again.jsonl", [sweep_line("a", "easy"), sweep_line("a", "hard"), sweep_line("a", "easy")]
    )
    with pytest.raises(ValueError, match=r"again\.jsonl: line 3: a at easy is also at .*again\.jsonl: line 1"):
        load_sweep(again)


def test_load_sweep_reads_each_face_and_a_line_without_one_as_base(tmp_path):
    path = write_records(
        tmp_path / "faces.jsonl",
        [
            sweep_line("a", "easy", face="base"),
            sweep_line("a", "easy", face="radiant", flags=["error"], errors=1),
            sweep_line("b", "easy"),
        ],
    )
    sweep = load_sweep(path)
    assert list(sweep["face"]) == ["base", "radiant", "base"]
    assert list(sweep.columns[:3]) == ["card", "tier", "face"]
    by_face = sweep.set_index(["card", "tier", "face"])
    assert by_face.loc[("a", "easy", "base"), "flags"] == []
    assert by_face.loc[("a", "easy", "radiant"), "flags"] == ["error"]
    assert by_face.loc[("a", "easy", "radiant"), "errors"] == 1


def test_load_sweep_refuses_a_card_tier_and_face_it_has_read_and_a_face_it_does_not_know(tmp_path):
    again = write_records(
        tmp_path / "again.jsonl",
        [sweep_line("a", "easy", face="radiant"), sweep_line("a", "easy"), sweep_line("a", "easy", face="radiant")],
    )
    with pytest.raises(ValueError, match=r"again\.jsonl: line 3: a at easy \(radiant\) is also at .*again\.jsonl: line 1"):
        load_sweep(again)
    golden = write_records(tmp_path / "golden.jsonl", [sweep_line("a", "easy", face="golden")])
    with pytest.raises(ValueError, match=r"golden\.jsonl: line 1: not a sweep result"):
        load_sweep(golden)


def pass2_entry(card, **fields):
    entry = {
        "defId": card,
        "games": 24,
        "drawnGames": 18,
        "affordableTurns": 30,
        "playableTurns": 30,
        "plays": 12,
        "errors": 0,
        "timeouts": 0,
        "evalDeltaSum": 24.0,
        "evalDeltaCount": 12,
        "losingPlays": 0,
    }
    entry.update(fields)
    return entry


def pass2_line(forced, tier, *entries, suspects=(), **fields):
    """A pass-2 line with its suspect games: one dict per suspect (`defId`, `seed`, `forced`, `errors`,
    `timeouts`), as `suspects_of` writes them (`crates/ai/src/sweep.rs`)."""
    line = {"forced": forced, "tier": tier, "games": 24, "cards": list(entries), "suspects": list(suspects)}
    line.update(fields)
    return line


def test_load_sweep_pass2_reads_the_fixtures_pass_2_lines():
    fixture = FIXTURES / "sweep-small.jsonl"
    lines = [json.loads(line) for line in fixture.read_text(encoding="utf-8").splitlines()]
    pass2 = [line for line in lines if "forced" in line]
    assert pass2, "the fixture holds no pass-2 line: remake it with `sweep --pass2` (analysis/README.md)"

    table = load_sweep_pass2(fixture)
    forced = table[table["forced"]]

    def face_of_forced(line):
        return next(card.get("face", "base") for card in line["cards"] if card["defId"] == line["forced"])

    assert [(row.card, row.tier, row.face) for row in forced.itertuples()] == [
        (line["forced"], line["tier"], face_of_forced(line)) for line in pass2
    ]
    assert table["games"].sum() == sum(card["games"] for line in pass2 for card in line["cards"])
    assert set(table["status"]) <= {"banned", "watched", "cleared", "unswept"}
    # Pass-1 lines are the same ten rows with or without the pass-2 ones beside them.
    assert len(load_sweep(fixture)) == 10


def test_load_sweep_pass2_reads_no_played_card_of_the_fixture_as_unswept():
    """R8153000: a play is evidence, so a row with plays is never unswept, even one of the fixture's filler rows
    written before a play counted its turn affordable (`affordableTurns` 0 beside `plays` 1)."""
    table = load_sweep_pass2(FIXTURES / "sweep-small.jsonl")
    played = table[table["plays"] > 0]
    assert ((played["affordable_turns"] == 0) & (played["draw_cast_games"] == 0)).any()
    assert not (played["status"] == "unswept").any()
    assert not load_sweep(FIXTURES / "sweep-small.jsonl").query("plays > 0")["unswept"].any()


def test_load_sweep_pass2_sums_a_card_over_every_game_it_was_dealt_in_forced_or_filler(tmp_path):
    path = write_records(
        tmp_path / "pass2.jsonl",
        [
            pass2_line(
                "a",
                "easy",
                pass2_entry("a", games=10, plays=3, evalDeltaSum=-30.0, evalDeltaCount=3),
                pass2_entry("b", games=6, plays=2, evalDeltaSum=10.0, evalDeltaCount=2),
            ),
            pass2_line(
                "b",
                "easy",
                pass2_entry("b", games=8, plays=0, evalDeltaSum=0.0, evalDeltaCount=0),
                pass2_entry("a", games=4, plays=1, evalDeltaSum=-10.0, evalDeltaCount=1),
            ),
            pass2_line("a", "easy", pass2_entry("a", face="radiant", games=24)),
        ],
    )
    table = load_sweep_pass2(path)
    assert [(row.card, row.tier, row.face, row.forced) for row in table.itertuples()] == [
        ("a", "easy", "base", True),
        ("b", "easy", "base", True),
        ("a", "easy", "radiant", True),
    ]
    by_key = table.set_index(["card", "tier", "face"])
    # a: forced in 10 games and dealt as filler in 4 more; the verdict counts the 14 together.
    assert by_key.loc[("a", "easy", "base"), "games"] == 14
    assert by_key.loc[("a", "easy", "base"), "plays"] == 4
    assert by_key.loc[("a", "easy", "base"), "eval_delta_count"] == 4
    assert by_key.loc[("a", "easy", "base"), "eval_delta_mean"] == pytest.approx(-10.0)
    assert by_key.loc[("b", "easy", "base"), "games"] == 14
    assert by_key.loc[("b", "easy", "base"), "eval_delta_mean"] == pytest.approx(5.0)
    assert by_key.loc[("a", "easy", "radiant"), "games"] == 24
    # No plays, no mean (not a mean of zero).
    no_plays = [pass2_line("c", "hard", pass2_entry("c", plays=0, evalDeltaSum=0.0, evalDeltaCount=0))]
    assert math.isnan(load_sweep_pass2(write_records(tmp_path / "none.jsonl", no_plays)).loc[0, "eval_delta_mean"])
    assert list(table.columns) == [
        "card", "tier", "face", "forced", "games", "drawn_games", "affordable_turns", "draw_cast_games",
        "playable_turns", "plays", "uses", "landed_uses", "errors", "timeouts", "raw_timeouts", "capped_games", "eval_delta_sum", "eval_delta_count",
        "eval_delta_mean", "losing_plays", "winning_plays", "flags", "half_flags", "status",
        "first_failure_seed", "first_failure_seat", "first_failure_message",
    ]  # fmt: skip
    for name in ("games", "drawn_games", "affordable_turns", "draw_cast_games", "playable_turns", "plays", "uses", "landed_uses", "errors"):
        assert table[name].dtype == "int64"
    for name in ("timeouts", "raw_timeouts", "capped_games", "losing_plays", "winning_plays"):
        assert table[name].dtype == "int64"
    assert table["eval_delta_sum"].dtype == "float64" and table["eval_delta_mean"].dtype == "float64"
    assert table["forced"].dtype == "bool"


def test_load_sweep_pass2_carries_the_first_failing_game_of_a_forced_card_for_display_only(tmp_path):
    erred = {"seed": "sweep2:easy:a:5", "error": {"seat": "p1", "message": "controller ai threw: boom"}}
    slow = {"seed": "sweep2:hard:a:2"}

    def lines(with_failures):
        failure = (lambda value: {"firstFailure": value}) if with_failures else (lambda value: {})
        return [
            pass2_line("a", "easy", pass2_entry("a", errors=1), pass2_entry("b"), **failure(erred)),
            pass2_line("a", "hard", pass2_entry("a", timeouts=1), **failure(slow)),
            pass2_line("c", "easy", pass2_entry("c")),
        ]

    table = load_sweep_pass2(write_records(tmp_path / "with.jsonl", lines(True)))
    plain = load_sweep_pass2(write_records(tmp_path / "without.jsonl", lines(False)))
    by_key = table.set_index(["card", "tier", "face"])
    shown = ["first_failure_seed", "first_failure_seat", "first_failure_message"]
    assert list(by_key.loc[("a", "easy", "base"), shown]) == ["sweep2:easy:a:5", "p1", "controller ai threw: boom"]
    assert list(by_key.loc[("a", "hard", "base"), shown]) == ["sweep2:hard:a:2", "", ""]
    # A filler-only row, a line with no failed game and a line from an older slice read "".
    assert list(by_key.loc[("b", "easy", "base"), shown]) == ["", "", ""]
    assert list(by_key.loc[("c", "easy", "base"), shown]) == ["", "", ""]
    assert (plain[shown] == "").all().all()
    # Display only: no flag and no status reads them.
    assert table["flags"].tolist() == plain["flags"].tolist()
    assert table["status"].tolist() == plain["status"].tolist()
    assert list(table.columns[-3:]) == shown


@pytest.mark.parametrize("failure", ["boom", {"error": {"seat": "p1", "message": "x"}}, {"seed": "s", "error": "x"}])
def test_load_sweep_pass2_names_the_line_of_a_malformed_first_failure(tmp_path, failure):
    path = write_records(tmp_path / "bad.jsonl", [pass2_line("a", "easy", pass2_entry("a"), firstFailure=failure)])
    with pytest.raises(ValueError, match="line 1: not a sweep result"):
        load_sweep_pass2(path)


def test_load_sweep_pass2_flags_at_the_sweeps_thresholds_and_names_the_status(tmp_path):
    rules = ai_sweep()
    ban_turns = int(rules["ban_affordable_turns"])
    min_turns = int(rules["min_affordable_turns"])
    harm_plays = int(rules["ban_harm_plays"])
    ban_losing = int(rules["ban_losing_plays"])
    def harm(plays, mean):
        return dict(plays=plays, evalDeltaSum=mean * plays, evalDeltaCount=plays)

    cases = {
        # card: (entry fields, flags, half_flags, status)
        "never": (dict(playableTurns=ban_turns, plays=0), ["neverPlayed"], ["neverPlayed"], "banned"),
        "never-short": (dict(playableTurns=ban_turns - 1, plays=0), [], ["neverPlayed"], "watched"),
        "never-once": (dict(playableTurns=ban_turns, plays=1), [], ["neverPlayed"], "watched"),
        "half-never": (dict(playableTurns=min_turns, plays=1), [], ["neverPlayed"], "watched"),
        "harm": (harm(harm_plays, -60.0), ["selfHarm"], ["selfHarm"], "banned"),
        "harm-few": (harm(harm_plays - 1, -60.0), [], ["selfHarm"], "watched"),
        "harm-mild": (harm(harm_plays, -25.0), [], ["selfHarm"], "watched"),
        "kill": (dict(losingPlays=ban_losing), ["selfKill"], ["selfKill"], "banned"),
        "kill-short": (dict(losingPlays=ban_losing - 1), [], ["selfKill"], "watched"),
        "error": (dict(errors=1), ["error"], [], "banned"),
        "timeout": (dict(timeouts=1), ["timeout"], [], "banned"),
        # A capped game is also a timeout, so it still flags through `timeouts`; capped_games alone reads no flag.
        "capped": (dict(timeouts=2, cappedGames=2), ["timeout"], [], "banned"),
        "capped-only": (dict(cappedGames=2), [], [], "cleared"),
        # Winning plays raise nothing at any strength.
        "winning": (dict(winningPlays=12), [], [], "cleared"),
        # Raw timeouts the re-timer cleared raise nothing at any strength.
        "raw-only": (dict(rawTimeouts=12), [], [], "cleared"),
        "fine": ({}, [], [], "cleared"),
        "dormant": (
            dict(affordableTurns=0, playableTurns=0, plays=0, evalDeltaSum=0.0, evalDeltaCount=0),
            [], [], "unswept",
        ),
        # R6622000: a cast-on-draw card never affordable in hand, but drawn and cast, is swept.
        "draw-cast": (
            dict(affordableTurns=0, playableTurns=0, plays=0, evalDeltaSum=0.0, evalDeltaCount=0, drawCastGames=3),
            [], [], "cleared",
        ),
        # R8153000: a play is evidence, even on a line whose play counted no turn.
        "played-uncounted": (
            dict(affordableTurns=0, playableTurns=0, plays=1, evalDeltaSum=0.0, evalDeltaCount=1),
            [], [], "cleared",
        ),
        # An error in its games still bans it.
        "draw-cast-error": (
            dict(affordableTurns=0, playableTurns=0, plays=0, evalDeltaSum=0.0, evalDeltaCount=0, drawCastGames=3,
                 errors=1),
            ["error"], [], "banned",
        ),
    }  # fmt: skip
    lines = [pass2_line(card, "easy", pass2_entry(card, **fields)) for card, (fields, *_rest) in cases.items()]
    table = load_sweep_pass2(write_records(tmp_path / "pass2.jsonl", lines)).set_index("card")
    for card, (_fields, flags, half_flags, status) in cases.items():
        assert table.loc[card, "flags"] == flags, card
        assert table.loc[card, "half_flags"] == half_flags, card
        assert table.loc[card, "status"] == status, card


def test_load_sweep_pass2_bans_a_face_never_played_only_when_its_other_faces_rate_makes_that_unlikely(tmp_path):
    """R8416000: a face never played on `ban_affordable_turns` playable turns is flagged only when no play has odds
    at or below `never_played_odds` at its other face's rate at that tier; spared, it is watched. With no rate (the
    other face never played, or on fewer than `ban_affordable_turns` turns) it is flagged as before."""
    rules = ai_sweep()
    ban_turns = int(rules["ban_affordable_turns"])
    # One play on the other face's ban_turns turns, and the first turn count whose odds reach the bound.
    bound = next(n for n in range(ban_turns, 1000) if (1 - 1 / ban_turns) ** n <= rules["never_played_odds"])
    assert bound > ban_turns

    def card(name, face, playable, plays):
        return pass2_entry(name, face=face, affordableTurns=playable, playableTurns=playable, plays=plays,
                           evalDeltaSum=0.0, evalDeltaCount=plays)

    cases = {
        # card: (base turns and plays, Radiant turns and plays, base row's (flags, status), Radiant row's)
        "spared": ((ban_turns, 1), (bound - 1, 0), ([], "watched"), ([], "watched")),
        "at-bound": ((ban_turns, 1), (bound, 0), ([], "watched"), (["neverPlayed"], "banned")),
        "base-spared": ((bound - 1, 0), (ban_turns, 1), ([], "watched"), ([], "watched")),
        "short": ((ban_turns - 1, 2), (ban_turns, 0), ([], "cleared"), (["neverPlayed"], "banned")),
        "neither": ((ban_turns, 0), (ban_turns, 0), (["neverPlayed"], "banned"), (["neverPlayed"], "banned")),
    }  # fmt: skip
    lines = []
    for name, ((base_turns, base_plays), (radiant_turns, radiant_plays), _base, _radiant) in cases.items():
        lines.append(pass2_line(name, "hard", card(name, "base", base_turns, base_plays)))
        lines.append(pass2_line(name, "hard", card(name, "radiant", radiant_turns, radiant_plays)))
    table = load_sweep_pass2(write_records(tmp_path / "pass2.jsonl", lines)).set_index(["card", "face"])
    for name, (_base_numbers, _radiant_numbers, base, radiant) in cases.items():
        for face, (flags, status) in (("base", base), ("radiant", radiant)):
            assert table.loc[(name, face), "flags"] == flags, (name, face)
            assert table.loc[(name, face), "status"] == status, (name, face)
    # A Radiant face on its own, with no base row, is judged as before.
    alone = pass2_line("alone", "hard", card("alone", "radiant", ban_turns, 0))
    row = load_sweep_pass2(write_records(tmp_path / "alone.jsonl", [alone])).iloc[0]
    assert (row["flags"], row["status"]) == (["neverPlayed"], "banned")


def test_load_sweep_pass2_reads_older_slices(tmp_path):
    entry = pass2_entry("a")
    del entry["playableTurns"], entry["losingPlays"]
    assert "cappedGames" not in entry and "winningPlays" not in entry
    assert "uses" not in entry and "landedUses" not in entry
    path = write_records(tmp_path / "old.jsonl", [pass2_line("a", "easy", entry)])
    row = load_sweep_pass2(path).iloc[0]
    assert (row["playable_turns"], row["losing_plays"], row["raw_timeouts"], row["face"]) == (0, 0, 0, "base")
    assert (row["capped_games"], row["winning_plays"]) == (0, 0)
    assert (row["uses"], row["landed_uses"]) == (0, 0)


def test_load_sweep_pass2_reads_capped_games_and_winning_plays_from_the_fixture():
    fixture = FIXTURES / "sweep-small.jsonl"
    lines = [json.loads(line) for line in fixture.read_text(encoding="utf-8").splitlines()]
    entries = [card for line in lines if "forced" in line for card in line["cards"]]
    table = load_sweep_pass2(fixture)
    # The fixture predates cappedGames, so every row reads 0 for it.
    assert not any("cappedGames" in card for card in entries)
    assert table["capped_games"].dtype == "int64" and set(table["capped_games"]) == {0}
    assert table["winning_plays"].dtype == "int64"
    assert table["winning_plays"].sum() == sum(card.get("winningPlays", 0) for card in entries)


def test_load_sweep_pass2_sums_capped_games_over_forced_games_and_winning_plays_over_every_game(tmp_path):
    path = write_records(
        tmp_path / "capped.jsonl",
        [
            # a forced: 3 of its timeouts are capped games, and its 5 winning plays count with the filler's.
            pass2_line("a", "easy", pass2_entry("a", timeouts=4, cappedGames=3, winningPlays=5), pass2_entry("b", winningPlays=2)),
            # b forced; a is filler, whose sweep line carries 0 for the forced-only numbers but its own winning plays.
            pass2_line("b", "easy", pass2_entry("b", timeouts=1, cappedGames=1, winningPlays=4), pass2_entry("a", winningPlays=1)),
            pass2_line("c", "hard", pass2_entry("c")),
        ],
    )
    table = load_sweep_pass2(path)
    by_card = table.set_index("card")
    assert dict(by_card["capped_games"]) == {"a": 3, "b": 1, "c": 0}
    assert dict(by_card["winning_plays"]) == {"a": 6, "b": 6, "c": 0}
    # A capped game stays inside timeouts, so the verdict's slow decisions are the difference.
    assert dict(by_card["timeouts"]) == {"a": 4, "b": 1, "c": 0}
    assert dict(by_card["timeouts"] - by_card["capped_games"]) == {"a": 1, "b": 0, "c": 0}
    assert by_card.loc["a", "flags"] == ["timeout"] and by_card.loc["b", "flags"] == ["timeout"]
    assert by_card.loc["c", "flags"] == []


def test_load_sweep_pass2_shows_the_fixtures_raw_timeouts_beside_the_counted_ones():
    fixture = FIXTURES / "sweep-small.jsonl"
    lines = [json.loads(line) for line in fixture.read_text(encoding="utf-8").splitlines()]
    entries = [card for line in lines if "forced" in line for card in line["cards"]]
    table = load_sweep_pass2(fixture)
    assert table["raw_timeouts"].sum() == sum(card.get("rawTimeouts", 0) for card in entries) == 8

    by_key = table.set_index(["card", "tier", "face"])
    # The Radiant face of the forced core-001 at hard: eight slow decisions, none counted, so no timeout flag.
    radiant = by_key.loc[("core-001", "hard", "radiant")]
    assert (radiant["timeouts"], radiant["raw_timeouts"]) == (0, 8)
    assert "timeout" not in radiant["flags"]
    assert (by_key["raw_timeouts"] > 0).sum() == 1
    assert by_key.loc[("core-001", "hard", "base"), "raw_timeouts"] == 0


def test_load_sweep_pass2_sums_raw_timeouts_over_every_game_and_reads_0_for_an_entry_with_none(tmp_path):
    path = write_records(
        tmp_path / "raw.jsonl",
        [
            pass2_line("a", "easy", pass2_entry("a", rawTimeouts=7), pass2_entry("b")),
            pass2_line("b", "easy", pass2_entry("b", rawTimeouts=3), pass2_entry("a", rawTimeouts=1)),
            pass2_line("c", "hard", pass2_entry("c")),
        ],
    )
    by_card = load_sweep_pass2(path).set_index("card")
    assert dict(by_card["raw_timeouts"]) == {"a": 8, "b": 3, "c": 0}
    assert set(by_card["timeouts"]) == {0}


def test_load_sweep_pass2_reads_uses_and_landed_uses_and_0_for_an_entry_without_them(tmp_path):
    path = write_records(
        tmp_path / "uses.jsonl",
        [
            # a forced: 4 Activates, 2 on plays made that turn; b's filler line adds 1 more of each.
            pass2_line("a", "easy", pass2_entry("a", uses=4, landedUses=2), pass2_entry("b", uses=1, landedUses=1)),
            # b forced; a is filler, adding 2 Activates with 1 landed.
            pass2_line("b", "easy", pass2_entry("b", uses=3), pass2_entry("a", uses=2, landedUses=1)),
            pass2_line("c", "hard", pass2_entry("c")),
        ],
    )
    table = load_sweep_pass2(path)
    columns = list(table.columns)
    assert columns.index("uses") == columns.index("plays") + 1
    assert columns.index("landed_uses") == columns.index("uses") + 1
    assert table["uses"].dtype == "int64" and table["landed_uses"].dtype == "int64"
    by_card = table.set_index("card")
    # The pair sums over every game the card was dealt in, forced or filler, like plays.
    assert (by_card.loc["a", "uses"], by_card.loc["a", "landed_uses"]) == (6, 3)
    assert (by_card.loc["b", "uses"], by_card.loc["b", "landed_uses"]) == (4, 1)
    assert (by_card.loc["c", "uses"], by_card.loc["c", "landed_uses"]) == (0, 0)
    # Report-only counters: no flag and no status reads them.
    assert table["flags"].tolist() == [[], [], []]
    assert table["status"].tolist() == ["cleared", "cleared", "cleared"]


def test_load_sweep_pass2_skips_pass_1_lines_and_load_sweep_is_unchanged_by_pass_2_lines(tmp_path):
    pass1 = [sweep_line("a", "easy"), sweep_line("a", "hard")]
    mixed = write_records(tmp_path / "mixed.jsonl", [*pass1, pass2_line("a", "easy", pass2_entry("a"))])
    pass1_only = write_records(tmp_path / "pass1.jsonl", pass1)
    pd.testing.assert_frame_equal(load_sweep(mixed), load_sweep(pass1_only))

    assert load_sweep_pass2(pass1_only).empty
    assert list(load_sweep_pass2(pass1_only).columns) == list(load_sweep_pass2(mixed).columns)
    # A whole sweep's files named together: pass 2's rows are the same wherever pass 1's lines sit.
    other = write_records(tmp_path / "other.jsonl", [pass2_line("b", "hard", pass2_entry("b"))])
    both = load_sweep_pass2([str(pass1_only), mixed, other])
    assert [(row.card, row.tier) for row in both.itertuples()] == [("a", "easy"), ("b", "hard")]
    empty = tmp_path / "empty.jsonl"
    empty.write_text("\n", encoding="utf-8")
    assert load_sweep_pass2(empty).empty and "status" in load_sweep_pass2(empty).columns


def test_load_sweep_pass2_names_the_file_and_line_it_cannot_read_and_a_card_tier_and_face_it_has_read(tmp_path):
    good = json.dumps(pass2_line("a", "easy", pass2_entry("a")))
    golden = json.dumps(pass2_line("a", "hard", pass2_entry("a", face="golden")))
    for name, bad in (
        ("garbled", "not json"),
        ("partial", json.dumps({"forced": "a"})),
        ("neither", json.dumps({"x": 1})),
        ("list", json.dumps([1])),
        ("golden", golden),
    ):
        path = tmp_path / f"{name}.jsonl"
        path.write_text(good.replace('"a"', '"z"') + "\n" + bad + "\n", encoding="utf-8")
        with pytest.raises(ValueError, match=rf"{name}\.jsonl: line 2: not a sweep result"):
            load_sweep_pass2(path)
    # A pass 2 run again writes its cards twice; the table would count their games twice.
    a_easy, a_hard = pass2_line("a", "easy", pass2_entry("a")), pass2_line("a", "hard", pass2_entry("a"))
    again = write_records(tmp_path / "again.jsonl", [a_easy, a_hard, a_easy])
    with pytest.raises(ValueError, match=r"again\.jsonl: line 3: a at easy is also at .*again\.jsonl: line 1"):
        load_sweep_pass2(again)
    a_radiant = pass2_line("a", "easy", pass2_entry("a", face="radiant"))
    radiant = write_records(tmp_path / "radiant.jsonl", [a_radiant, a_easy, a_radiant])
    with pytest.raises(ValueError, match=r"radiant\.jsonl: line 3: a at easy \(radiant\) is also at .*radiant\.jsonl: line 1"):
        load_sweep_pass2(radiant)
    # One card forced on both faces is two rows, not a repeat.
    faces = write_records(
        tmp_path / "faces.jsonl",
        [pass2_line("a", "easy", pass2_entry("a")), pass2_line("a", "easy", pass2_entry("a", face="radiant"))],
    )
    assert list(load_sweep_pass2(faces)["face"]) == ["base", "radiant"]


def test_load_sweep_suspects_reads_every_suspect_with_seed_errors_and_timeouts(tmp_path):
    path = write_records(
        tmp_path / "suspects.jsonl",
        [
            sweep_line("a", "easy"),
            pass2_line(
                "a",
                "easy",
                pass2_entry("a", errors=1),
                pass2_entry("b"),
                suspects=[{"defId": "b", "seed": "sweep2:easy:a:3", "forced": "a", "errors": 1, "timeouts": 0}],
            ),
            pass2_line(
                "c",
                "hard",
                pass2_entry("c", face="radiant", timeouts=2),
                pass2_entry("d"),
                pass2_entry("e"),
                suspects=[
                    {"defId": "d", "seed": "sweep2:hard:c:radiant:9", "forced": "c", "errors": 0, "timeouts": 2},
                    {"defId": "e", "seed": "sweep2:hard:c:radiant:9", "forced": "c", "errors": 0, "timeouts": 2},
                ],
            ),
            pass2_line("f", "easy", pass2_entry("f")),
        ],
    )
    table = load_sweep_suspects(path)
    # One row per suspect; the pass-1 line and the suspect-free line read nothing.
    assert list(table.columns) == [
        "forced",
        "tier",
        "face",
        "suspect",
        "seed",
        "errors",
        "timeouts",
        "first_error_seat",
        "first_error_message",
    ]
    assert [(row.forced, row.tier, row.face, row.suspect) for row in table.itertuples()] == [
        ("a", "easy", "base", "b"),
        ("c", "hard", "radiant", "d"),
        ("c", "hard", "radiant", "e"),
    ]
    by_suspect = table.set_index("suspect")
    assert list(by_suspect.loc["b", ["seed", "errors", "timeouts"]]) == ["sweep2:easy:a:3", 1, 0]
    assert list(by_suspect.loc["d", ["seed", "errors", "timeouts"]]) == ["sweep2:hard:c:radiant:9", 0, 2]
    assert by_suspect.loc["e", "seed"] == "sweep2:hard:c:radiant:9"
    assert table["errors"].dtype == "int64" and table["timeouts"].dtype == "int64"
    for name in ("forced", "tier", "face", "suspect", "seed", "first_error_seat", "first_error_message"):
        assert table[name].dtype == "str", name
    # The face is the forced card's face in its line: the filler counts as its ordinary face.
    assert set(table[table["forced"] == "c"]["face"]) == {"radiant"}


def test_load_sweep_suspects_carries_the_suspect_games_first_error_for_display_only(tmp_path):
    path = write_records(
        tmp_path / "errors.jsonl",
        [
            pass2_line(
                "a",
                "easy",
                pass2_entry("a", errors=1, timeouts=1),
                pass2_entry("b"),
                pass2_entry("c"),
                pass2_entry("d"),
                suspects=[
                    {
                        "defId": "b",
                        "seed": "sweep2:easy:a:3",
                        "forced": "a",
                        "errors": 1,
                        "timeouts": 0,
                        "firstError": {"seat": "p1", "message": "index out of bounds"},
                    },
                    # A game that only timed out has no first error.
                    {"defId": "c", "seed": "sweep2:easy:a:4", "forced": "a", "errors": 0, "timeouts": 1},
                    {"defId": "d", "seed": "sweep2:easy:a:5", "forced": "a", "errors": 0, "timeouts": 1, "firstError": None},
                ],
            )
        ],
    )
    by_suspect = load_sweep_suspects(path).set_index("suspect")
    assert list(by_suspect.loc["b", ["first_error_seat", "first_error_message"]]) == ["p1", "index out of bounds"]
    for blank in ("c", "d"):
        assert list(by_suspect.loc[blank, ["first_error_seat", "first_error_message"]]) == ["", ""]


def test_load_sweep_suspects_reads_no_suspects_as_empty_and_names_a_bad_line(tmp_path):
    aged = pass2_line("a", "easy", pass2_entry("a"))
    del aged["suspects"]
    path = write_records(tmp_path / "none.jsonl", [sweep_line("a", "easy"), aged])
    table = load_sweep_suspects(path)
    assert table.empty
    assert list(table.columns) == [
        "forced",
        "tier",
        "face",
        "suspect",
        "seed",
        "errors",
        "timeouts",
        "first_error_seat",
        "first_error_message",
    ]
    empty = tmp_path / "empty.jsonl"
    empty.write_text("\n", encoding="utf-8")
    assert load_sweep_suspects(empty).empty and "seed" in load_sweep_suspects(empty).columns

    good = json.dumps(pass2_line("a", "easy", pass2_entry("a")))
    for name, bad in (
        ("malformed", json.dumps(pass2_line("a", "easy", pass2_entry("a"), suspects=[{"defId": "b"}]))),
        ("not-object", json.dumps(pass2_line("a", "easy", pass2_entry("a"), suspects=["boom"]))),
        (
            "bad-error",
            json.dumps(
                pass2_line(
                    "a",
                    "easy",
                    pass2_entry("a"),
                    suspects=[
                        {"defId": "b", "seed": "s", "forced": "a", "errors": 1, "timeouts": 0, "firstError": "boom"}
                    ],
                )
            ),
        ),
        ("neither", json.dumps({"x": 1})),
    ):
        check = tmp_path / f"{name}.jsonl"
        check.write_text(good + "\n" + bad + "\n", encoding="utf-8")
        with pytest.raises(ValueError, match=rf"{name}\.jsonl: line 2: not a sweep result"):
            load_sweep_suspects(check)


def test_ai_sweep_reads_the_numbers_off_the_rust(tmp_path):
    rules = ai_sweep()
    assert tuple(rules) == AI_SWEEP_FIELDS
    assert rules["ban_affordable_turns"] >= rules["min_affordable_turns"]
    assert rules["self_harm_delta"] < 0
    empty = tmp_path / "sweep.rs"
    empty.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no AI_SWEEP"):
        ai_sweep(empty)


def test_the_sweep_faces_are_read_off_the_rust(tmp_path):
    faces = sweep_faces()
    assert faces == ("base", "radiant")
    text = SWEEP_SOURCE_PATH.read_text(encoding="utf-8")
    assert faces == tuple(re.findall(r'SweepFace::\w+ => "([^"]+)"', text))
    bare = tmp_path / "sweep.rs"
    bare.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    with pytest.raises(ValueError, match="no SweepFace face"):
        sweep_faces(bare)


def test_a_card_the_ai_holds_on_purpose_is_never_flagged_never_played(tmp_path):
    """R10405000: a card on one of the AI's hold lists is never flagged `neverPlayed`, at ban or half strength, on
    either face; the same numbers on any other card still are. A list missing from `config.rs` raises."""
    held = ai_held_cards()
    assert held
    turns = 10 * int(ai_sweep()["ban_affordable_turns"])

    def rows(plays):
        lines = [
            pass2_line(card, "hard", pass2_entry(card, face=face, affordableTurns=turns, playableTurns=turns,
                                                 plays=plays, evalDeltaSum=0.0, evalDeltaCount=plays))
            for card in [*sorted(held), "unheld"]
            for face in ("base", "radiant")
        ]  # fmt: skip
        return load_sweep_pass2(write_records(tmp_path / f"held-{plays}.jsonl", lines))

    for plays, unheld in ((0, (["neverPlayed"], ["neverPlayed"], "banned")), (1, ([], ["neverPlayed"], "watched"))):
        table = rows(plays)
        assert len(table) == 2 * (len(held) + 1)
        for row in table.itertuples():
            expected = ([], [], "cleared") if row.card in held else unheld
            assert (row.flags, row.half_flags, row.status) == expected, (row.card, row.face, plays)

    lists = {
        "AI_LAST_RESORT": 'pub const AI_LAST_RESORT: &[&str] = &["a-1", "a-2"];\n',
        "AI_HELD_WHILE_DOOMED": 'pub const AI_HELD_WHILE_DOOMED: &[&str] = &[\n    "b-1",\n];\n',
        "AI_HELD_UNSUPPORTED": 'pub const AI_HELD_UNSUPPORTED: &[&str] = &["c-1"];\n',
    }
    whole = tmp_path / "config.rs"
    whole.write_text("".join(lists.values()), encoding="utf-8")
    assert ai_held_cards(whole) == {"a-1", "a-2", "b-1", "c-1"}
    for missing in lists:
        part = tmp_path / f"without-{missing}.rs"
        part.write_text("".join(text for name, text in lists.items() if name != missing), encoding="utf-8")
        with pytest.raises(ValueError, match=f"no {missing}$"):
            ai_held_cards(part)


def _row_key(row: dict) -> tuple[str, str, str]:
    return (row["card"], row["tier"], row["face"])


def test_load_sweep_pass2_holds_flags_half_flags_and_status_to_the_rust_verdict_rows():
    """R390: the Rust verdict (`sweep_verdict`) over `sweep-verdict.jsonl` is `sweep-verdict.expected.json`, which
    `r390_sweep_verdict_rows_match_the_analysis_fixture` (crates/ai/tests/ai/shadow_ban.rs) holds to the Rust.
    Nothing here reads `ai_sweep()`: the rows land on today's bounds, so a comparison changed on one side only,
    or a threshold retuned on one side only, fails the side left alone."""
    expected = json.loads((FIXTURES / "sweep-verdict.expected.json").read_text(encoding="utf-8"))
    table = load_sweep_pass2(FIXTURES / "sweep-verdict.jsonl")
    rows = [
        {
            "card": row.card,
            "tier": row.tier,
            "face": row.face,
            "flags": list(row.flags),
            "halfFlags": list(row.half_flags),
            "status": row.status,
        }
        for row in table.itertuples()
    ]
    assert sorted(rows, key=_row_key) == sorted(expected, key=_row_key)
    # The rows leave no flag or status unexercised, so a fixture thinned out cannot pass.
    assert {flag for row in expected for flag in row["flags"]} == {
        "error",
        "timeout",
        "neverPlayed",
        "selfHarm",
        "selfKill",
    }
    assert {flag for row in expected for flag in row["halfFlags"]} == {"neverPlayed", "selfHarm", "selfKill"}
    assert {row["status"] for row in expected} == {"banned", "watched", "cleared", "unswept"}


def _function_body(text: str, name: str) -> str:
    """The text of `fn <name>` in a Rust source, up to the closing brace at its own indentation."""
    found = re.search(rf"^(?:pub )?fn {name}\b.*?^\}}", text, re.DOTALL | re.MULTILINE)
    if found is None:
        raise AssertionError(f"sweep.rs has no fn {name}: a rename must be followed here, not skipped")
    return found[0]


# The functions that decide a card's verdict (`sweep_flags` and `half_flags` judge a stats row, `pass2_stats` folds
# the games, `no_play_odds` weighs a face never played against its other face's rate (R8416000), `judge_card` and
# `face_flags` judge a face, `sweep_verdict` the card), and those among them that read a
# threshold today. `flag_detail` and `numbers_of` only word the reason, and are left out.
VERDICT_FUNCTIONS = (
    "sweep_flags",
    "half_flags",
    "pass2_stats",
    "no_play_odds",
    "judge_card",
    "face_flags",
    "sweep_verdict",
)
VERDICT_FUNCTIONS_READING_A_THRESHOLD = ("sweep_flags", "half_flags", "no_play_odds", "judge_card")
# Read only by `sweep_flags` for pass 1's strength: `judge_card` hands it `eval_delta_count` 0, so no pass-2
# verdict reads it and the loader, which judges pass 2 alone, has no use for it.
PASS_1_ONLY_THRESHOLDS = frozenset({"min_harm_plays"})


def test_ai_sweep_fields_cover_every_threshold_the_pass_2_verdict_reads():
    """Every `AI_SWEEP.<name>` the verdict code reads (R390) is in `AI_SWEEP_FIELDS`, bar the pass-1-only ones, and
    `AI_SWEEP_FIELDS` holds nothing else, so a threshold added to any verdict function fails here."""
    text = SWEEP_SOURCE_PATH.read_text(encoding="utf-8")
    read = set()
    for name in VERDICT_FUNCTIONS:
        found = re.findall(r"\bAI_SWEEP\.(\w+)", _function_body(text, name))
        if name in VERDICT_FUNCTIONS_READING_A_THRESHOLD:
            assert found, f"fn {name} reads no AI_SWEEP threshold: the scan no longer finds them"
        read.update(found)
    # The exclusion is still read, so it cannot go stale and shield a later threshold of that name.
    assert PASS_1_ONLY_THRESHOLDS <= read
    assert read - PASS_1_ONLY_THRESHOLDS == set(AI_SWEEP_FIELDS)


def test_load_generations_reads_the_fixture_repository_oldest_first():
    generations = load_generations(FIXTURES / "repo")
    assert list(generations["generation"]) == [1, 2, 3]
    assert list(generations["lane"]) == ["improve", "improve", "unban"]
    assert list(generations["vs_random_wins"]) == [91, 93, 93]
    assert list(generations["vs_random_games"]) == [100, 100, 100]
    assert list(generations["vs_parent_wins"]) == [86, 88, 77]
    assert list(generations["shadow_ban"]) == [11, 11, 9]
    assert list(generations["parent_shadow_ban"]) == [11, 11, 11]
    assert generations["generation"].dtype == "int64" and generations["vs_parent_wins"].dtype == pd.Int64Dtype()
    # generation.json holds generation 3 again, and the history's line for it is the one read.
    assert generations["parent"].iloc[2] == "5b1c0de"
    assert list(generations["tree"]) == ["3c8e7f0", "e5d31c8", "a41f9c2"]


def test_load_generations_reads_generation_zero_off_generation_json_when_no_history_holds_it(tmp_path):
    (tmp_path / "crates" / "ai").mkdir(parents=True)
    zero = {
        "generation": 0,
        "lane": "port",
        "parent": None,
        "vsRandom": "94/100",
        "vsParent": None,
        "shadowBan": 11,
        "date": "2026-10-07",
    }
    (tmp_path / "crates" / "ai" / "generation.json").write_text(json.dumps(zero), encoding="utf-8")
    generations = load_generations(tmp_path)  # no training/history at all: no promotions yet
    assert len(generations) == 1
    row = generations.iloc[0]
    assert (row["generation"], row["lane"], row["vs_random_wins"], row["vs_random_games"]) == (0, "port", 94, 100)
    assert pd.isna(row["vs_parent_wins"]) and pd.isna(row["vs_parent_games"]) and pd.isna(row["parent_shadow_ban"])
    assert pd.isna(row["tree"])  # a line from before the field reads as missing
    assert row["shadow_ban"] == 11

    # Promotions append to the lanes' files, and the newest is in generation.json too: one row, not two.
    history = tmp_path / "training" / "history"
    history.mkdir(parents=True)
    promotion = {
        **zero,
        "generation": 1,
        "lane": "improve",
        "parent": "abc",
        "vsParent": "87/100",
        "parentShadowBan": 11,
    }
    (tmp_path / "crates" / "ai" / "generation.json").write_text(json.dumps(promotion), encoding="utf-8")
    write_records(history / "improve.jsonl", [promotion])
    write_records(history / "unban.jsonl", [])
    assert list(load_generations(tmp_path)["generation"]) == [1]


def test_load_generations_names_the_file_and_line_it_cannot_read(tmp_path):
    (tmp_path / "crates" / "ai").mkdir(parents=True)
    history = tmp_path / "training" / "history"
    history.mkdir(parents=True)
    zero = {"generation": 0, "lane": "port", "parent": None, "vsRandom": "94/100", "vsParent": None, "date": "d"}
    generation_json = tmp_path / "crates" / "ai" / "generation.json"
    generation_json.write_text(json.dumps(zero), encoding="utf-8")
    one = {**zero, "generation": 1, "lane": "improve", "parent": "abc", "vsParent": "87/100"}

    write_records(history / "improve.jsonl", [one, {**one, "lane": "unban"}])
    with pytest.raises(ValueError, match=r"improve\.jsonl: line 2: generation 1 is also at .*improve\.jsonl: line 1"):
        load_generations(tmp_path)
    write_records(history / "improve.jsonl", [one, {**one, "generation": 2, "vsRandom": "lots"}])
    with pytest.raises(ValueError, match=r"improve\.jsonl: line 2: not a generation"):
        load_generations(tmp_path)
    (history / "improve.jsonl").write_text("[]\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"improve\.jsonl: line 1: not a generation"):
        load_generations(tmp_path)
    (history / "improve.jsonl").unlink()
    generation_json.write_text('{"generation": 0}', encoding="utf-8")
    with pytest.raises(ValueError, match=r"generation\.json: not a generation"):
        load_generations(tmp_path)


def _wins_of(wins, games):
    """A pass as generation.json writes it, "wins/games", or None for games not played: since
    generation 9 a candidate plays no games against random (R732001)."""
    return None if pd.isna(wins) else f"{wins}/{games}"


def test_load_generations_reads_this_repository_and_finds_the_generation_main_holds():
    main = json.loads((REPO_ROOT / "crates" / "ai" / "generation.json").read_text(encoding="utf-8"))
    generations = load_generations(REPO_ROOT)
    row = generations[generations["generation"] == main["generation"]].iloc[0]
    assert row["lane"] == main["lane"]
    assert _wins_of(row["vs_random_wins"], row["vs_random_games"]) == main["vsRandom"]
    assert _wins_of(row["vs_parent_wins"], row["vs_parent_games"]) == main.get("vsParent")
    assert row["tree"] == main["tree"] if main.get("tree") is not None else pd.isna(row["tree"])
    assert generations["generation"].is_monotonic_increasing and generations["generation"].is_unique
