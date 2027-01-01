"""The loader: record files into the `games`, `seats` and `seat_cards` tables."""

import json
import re
from pathlib import Path

import pandas as pd
import pytest

from helpers import record, seat, write_records
from jackioh_records import (
    SEATS_SOURCE_PATH,
    STATS_SOURCE_PATH,
    game_modes,
    game_seats,
    game_sources,
    load,
    source_filters,
)

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"


def two_games():
    return [
        record(
            "g1",
            seat(["a", "b", "b", "c"], ["a"], ["b"], ["a", "b", "a"], [2, 3, 5]),
            seat(["a", "z"], ["core-t-coin", "z"], [], []),
            pilots=("human", "ai"),
        ),
        record("g2", seat(["a"]), seat(["a"]), winner="draw", source="dev", mode="random", patch="v0.2.3"),
    ]


def test_one_row_per_game_seat_and_distinct_card_in_each_deck(tmp_path):
    records = load(write_records(tmp_path / "two.jsonl", two_games()))

    assert list(records.games["id"]) == ["g1", "g2"]
    g2 = records.games.set_index("id").loc["g2"].to_dict()
    assert pd.isna(g2.pop("commit")) and pd.isna(g2.pop("ai_generation"))
    assert g2 == {
        "source": "dev",
        "mode": "random",
        "patch": "v0.2.3",
        "first": "p1",
        "winner": "draw",
        "reason": "turn-cap",
        "turns": 9,
    }
    assert records.games["turns"].dtype == "int64"

    seats = records.seats
    assert [(row.game, row.seat) for row in seats.itertuples()] == [
        ("g1", "p1"),
        ("g1", "p2"),
        ("g2", "p1"),
        ("g2", "p2"),
    ]
    assert list(seats["pilot"]) == ["human", "ai", "human", "human"]
    assert list(seats["went_first"]) == [True, False, True, False]
    assert list(seats["result"]) == ["win", "loss", "draw", "draw"]

    cards = records.seat_cards
    # g1's p1 deck names b twice and is one row: a, b, c; g1's p2 holds a and z; g2 holds a twice over.
    assert [(row.game, row.seat, row.card) for row in cards.itertuples()] == [
        ("g1", "p1", "a"),
        ("g1", "p1", "b"),
        ("g1", "p1", "c"),
        ("g1", "p2", "a"),
        ("g1", "p2", "z"),
        ("g2", "p1", "a"),
        ("g2", "p2", "a"),
    ]
    g1_p1 = cards[(cards["game"] == "g1") & (cards["seat"] == "p1")].set_index("card")
    assert list(g1_p1["in_opening"]) == [True, False, False]
    assert list(g1_p1["drawn"]) == [False, True, False]
    assert list(g1_p1["played"]) == [True, True, False]
    # The turn a card was first played on; playedTurns runs beside played, and a card never played has none.
    assert g1_p1["first_played_turn"].dtype == pd.Int64Dtype()
    assert g1_p1["first_played_turn"].iloc[0] == 2
    assert g1_p1["first_played_turn"].iloc[1] == 3
    assert pd.isna(g1_p1["first_played_turn"].iloc[2])
    # The Coin is in an opening hand and in no deck, so it has no row.
    assert "core-t-coin" not in set(cards["card"])
    # A record with no playedTurns (a file older than the field) has no first turn, and is not an error.
    assert cards[cards["game"] == "g2"]["first_played_turn"].isna().all()


def test_r4279000_a_card_cast_or_summoned_from_the_deck_or_hand_is_played_on_the_turn_it_went_in(tmp_path):
    p1 = seat(["a", "b", "c"], [], [], ["c"], [4])
    p1["castOrSummoned"] = [
        {"card": "a", "turn": 3, "radiant": False},
        {"card": "c", "turn": 2, "radiant": True},
        {"card": "a", "turn": 1, "radiant": False},
    ]
    records = load(write_records(tmp_path / "cast.jsonl", [record("g1", p1, seat(["a"]))]))

    cards = records.seat_cards.set_index(["seat", "card"])
    assert cards.loc[("p1", "a"), "played"]
    assert not cards.loc[("p1", "a"), "drawn"]
    assert cards.loc[("p1", "a"), "first_played_turn"] == 1
    # A play from the hand and a cast of the same card: the earlier turn.
    assert cards.loc[("p1", "c"), "first_played_turn"] == 2
    assert not cards.loc[("p1", "b"), "played"]
    assert not cards.loc[("p2", "a"), "played"]


def test_reads_several_files_in_the_order_named_skips_blank_lines_and_ignores_fields_it_does_not_know(tmp_path):
    first, second = two_games()
    second["somethingNew"] = {"added": "later"}
    second["game"]["seats"]["p1"]["alsoNew"] = [1]
    a = tmp_path / "a.jsonl"
    b = tmp_path / "b.jsonl"
    a.write_text(json.dumps(first) + "\n\n", encoding="utf-8")
    b.write_text("\n" + json.dumps(second), encoding="utf-8")

    assert list(load([b, a]).games["id"]) == ["g2", "g1"]
    assert list(load([str(a), str(b)]).games["id"]) == ["g1", "g2"]
    assert list(load(a).games["id"]) == ["g1"]


def test_an_empty_input_is_three_empty_tables_with_their_columns(tmp_path):
    empty = tmp_path / "empty.jsonl"
    empty.write_text("", encoding="utf-8")
    records = load(empty)
    assert records.games.empty and records.seats.empty and records.seat_cards.empty
    assert "first_played_turn" in records.seat_cards.columns
    assert list(load([]).games.columns) == list(records.games.columns)


def test_names_the_file_and_line_it_cannot_read(tmp_path):
    good = json.dumps(two_games()[0])
    garbled = tmp_path / "garbled.jsonl"
    garbled.write_text(good + "\nnot json\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"garbled\.jsonl: line 2: not a game record"):
        load(garbled)
    partial = tmp_path / "partial.jsonl"
    partial.write_text(good + '\n{"id": "x"}\n', encoding="utf-8")
    with pytest.raises(ValueError, match=r"partial\.jsonl: line 2: not a game record"):
        load(partial)
    with pytest.raises(FileNotFoundError):
        load(tmp_path / "missing.jsonl")


def test_refuses_a_record_id_it_has_read_where_it_would_count_the_game_twice(tmp_path):
    line = json.dumps(two_games()[0])
    a = tmp_path / "a.jsonl"
    b = tmp_path / "b.jsonl"
    a.write_text(line + "\n", encoding="utf-8")
    b.write_text(line + "\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"b\.jsonl: line 1: record 'g1' is also at .*a\.jsonl: line 1"):
        load([a, b])
    with pytest.raises(ValueError, match="line 2: record 'g1' is also at .*line 1"):
        a.write_text(line + "\n" + line + "\n", encoding="utf-8")
        load(a)


def test_reads_the_per_seat_counts_and_leaves_them_missing_on_older_records(tmp_path):
    """R1256000: the six counts are columns; a record without them reads as NA."""
    records = load(
        write_records(
            tmp_path / "counts.jsonl",
            [
                record(
                    "g1",
                    seat(
                        ["a"],
                        fatigue_draws=8,
                        fatigue_damage=36,
                        traps_set=1,
                        traps_fired=1,
                        position_switches=2,
                        radiant_upgrades=3,
                    ),
                    seat(["b"]),
                ),
            ],
        )
    )
    assert list(records.seats.columns) == [
        "game",
        "seat",
        "pilot",
        "went_first",
        "result",
        "fatigue_draws",
        "fatigue_damage",
        "traps_set",
        "traps_fired",
        "position_switches",
        "radiant_upgrades",
    ]
    p1 = records.seats[records.seats["seat"] == "p1"].iloc[0]
    assert (p1["fatigue_draws"], p1["fatigue_damage"]) == (8, 36)
    assert (p1["traps_set"], p1["traps_fired"]) == (1, 1)
    assert (p1["position_switches"], p1["radiant_upgrades"]) == (2, 3)
    p2 = records.seats[records.seats["seat"] == "p2"].iloc[0]
    assert p2[["fatigue_draws", "fatigue_damage", "traps_set", "traps_fired", "position_switches", "radiant_upgrades"]].isna().all()


def test_refuses_a_count_that_is_not_a_non_negative_whole_number(tmp_path):
    good = two_games()[0]
    for key, bad in (
        ("fatigueDraws", -1),
        ("fatigueDamage", 1.5),
        ("trapsSet", True),
        ("trapsFired", "3"),
        ("positionSwitches", -1),
        ("radiantUpgrades", 1.5),
    ):
        lined = json.loads(json.dumps(good))
        lined["game"]["seats"]["p1"][key] = bad
        path = tmp_path / "bad.jsonl"
        path.write_text(json.dumps(lined) + "\n", encoding="utf-8")
        with pytest.raises(ValueError, match=r"bad\.jsonl: line 1: not a game record"):
            load(path)


def test_reads_the_build_and_leaves_it_missing_on_older_records(tmp_path):
    """R1367000: the build's commit and AI generation are columns; a record without a build reads as NA."""
    built = record("g1", seat(["a"]), seat(["b"]), pilots=("human", "ai"), build={"commit": "abc123", "aiGeneration": 12})
    human = record("g2", seat(["a"]), seat(["b"]), build={"commit": "def456"})
    older = record("g3", seat(["a"]), seat(["b"]))
    nulled = record("g4", seat(["a"]), seat(["b"]))
    nulled["build"] = None
    games = load(write_records(tmp_path / "builds.jsonl", [built, human, older, nulled])).games.set_index("id")
    assert list(games.reset_index().columns) == [
        "id", "source", "mode", "patch", "first", "winner", "reason", "turns", "commit", "ai_generation"
    ]
    assert games["ai_generation"].dtype == "Int64"
    assert (games.loc["g1", "commit"], games.loc["g1", "ai_generation"]) == ("abc123", 12)
    assert games.loc["g2", "commit"] == "def456" and pd.isna(games.loc["g2", "ai_generation"])
    for missing in ("g3", "g4"):
        assert pd.isna(games.loc[missing, "commit"]) and pd.isna(games.loc[missing, "ai_generation"])


@pytest.mark.parametrize(
    "build",
    [
        "abc123",
        {"aiGeneration": 3},
        {"commit": 7},
        {"commit": ""},
        {"commit": "abc123", "aiGeneration": "12"},
        {"commit": "abc123", "aiGeneration": 1.5},
        {"commit": "abc123", "aiGeneration": True},
        {"commit": "abc123", "aiGeneration": -1},
    ],
)
def test_refuses_a_build_that_is_not_a_commit_and_a_whole_generation(tmp_path, build):
    path = write_records(tmp_path / "bad.jsonl", [record("g1", seat(["a"]), seat(["b"]), build=build)])
    with pytest.raises(ValueError, match=r"bad\.jsonl: line 1: not a game record"):
        load(path)


def test_seats_modes_and_sources_are_read_off_the_rust(tmp_path):
    assert game_seats() == ("p1", "p2")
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
    seats_text = SEATS_SOURCE_PATH.read_text(encoding="utf-8")
    block = re.search(r"pub enum PlayerId \{(.*?)\n\}", seats_text, re.DOTALL)
    assert block is not None, "catalog_types.rs has no pub enum PlayerId"
    assert game_seats() == tuple(re.findall(r'"([^"]+)"', block[1]))

    bare_stats = tmp_path / "stats.rs"
    bare_stats.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    for reader in (game_sources, source_filters, game_modes):
        with pytest.raises(ValueError, match=re.escape(str(bare_stats))):
            reader(bare_stats)
    bare_seats = tmp_path / "catalog_types.rs"
    bare_seats.write_text("pub const OTHER: u32 = 1;\n", encoding="utf-8")
    with pytest.raises(ValueError, match=re.escape(str(bare_seats))):
        game_seats(bare_seats)


def test_loads_the_fixture_whole():
    records = load(FIXTURES / "dev-40.jsonl")
    assert len(records.games) == 40
    assert len(records.seats) == 80
    assert set(records.seat_cards["game"]) == set(records.games["id"])
    assert records.games["id"].is_unique
    assert records.games["id"].str.startswith("dev:").all()
