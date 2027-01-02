"""JackiOh's game records as pandas tables (SPEC §9.11, R376-R378).

A record file holds one GameRecord per line, as `jackioh-server stats-export`, `cargo jackioh stats --out`
and the training lanes write it. `load` turns files into three tables, and `card_stats` computes R377's
card win rates over them the way `jackioh_engine::card_stats` does (`cargo jackioh stats report` prints
the Rust's figures for the same files).

    records = load(["live.jsonl", "dev.jsonl"])
    records.games       one row per record
    records.seats       one row per game and seat
    records.seat_cards  one row per game, seat and distinct card in that seat's deck
    card_stats(records, source="all", mode="random")

`load_sweep` reads a shadow-ban sweep's pass-1 lines (`cargo jackioh sweep --json`), `load_sweep_pass2` its
pass-2 lines (`--pass2`, the pass that bans), `load_sweep_suspects` the suspect games those pass-2 lines
name, `load_generations` the AI's generations (`crates/ai/generation.json` and `training/history/*.jsonl`),
`load_duos_gate` the Duos gate's games and their AI team's decisions (`cargo jackioh gate --duos`,
R6382000), with the floors it is held to in `duos_win_floors`, and `load_1v1_gate` the 1v1 gate's games
and their kept subject decisions (`cargo jackioh gate`, R7024000), with the wins each matchup needs in
`gate_needed`, and `load_jlards` a Jlards screen side's games, its shop cards and its decisions
(`cargo jackioh jlards-sim --json`, training/improve.md's Jlards screen, R4319000), with the decided
floor it is held to in `jlards_screen_min_decided`; none is a record file.

Only the fields named below are read, `build` among them; a field a record grows later is ignored. A record
id is unique among records (R376), so `load` refuses a second record with an id it has read: files that overlap are the caller's
to trim, where `stats report` would count the game twice.
"""

from __future__ import annotations

import functools
import json
import math
import re
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path

import pandas as pd

__all__ = [
    "BREAKDOWNS",
    "CATALOG_PATH",
    "DuosGate",
    "JlardsScreen",
    "OneVOneGate",
    "Records",
    "ai_held_cards",
    "ai_sweep",
    "card_stats",
    "duos_opponents",
    "duos_win_floors",
    "game_modes",
    "game_seats",
    "game_sources",
    "gate_counted_matchup",
    "gate_matchups",
    "gate_needed",
    "gate_uncounted_matchups",
    "jlards_purchase_kinds",
    "jlards_screen_min_decided",
    "load",
    "load_1v1_gate",
    "load_catalog",
    "load_duos_gate",
    "load_generations",
    "load_jlards",
    "load_sweep",
    "load_sweep_pass2",
    "load_sweep_suspects",
    "paired_interval",
    "server_min_sample",
    "share_text",
    "signed",
    "source_filters",
    "sweep_faces",
]

# The game words the Rust owns, read off it so none is restated: the seats (`PlayerId` in
# `catalog_types.rs`), the record sources and filters and the modes (`GameSource`, `SourceFilter` and
# `GameMode` in `wire/stats.rs`), the gate matchups (`Matchup::as_str` and `gate_needed` in `gate.rs`)
# and the Duos opponents (`DuosOpponent`'s `Display` in `duos.rs`). Each reader below parses its Rust
# file at first use, so deleting or renaming a word there fails loudly here with the file and line.
STATS_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "engine" / "src" / "wire" / "stats.rs"
SEATS_SOURCE_PATH = (
    Path(__file__).resolve().parents[2] / "crates" / "engine" / "src" / "wire" / "catalog_types.rs"
)
DUOS_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "ai" / "src" / "duos.rs"

# Deliberately literal, not read off the Rust: `PILOT_FILTERS` is a loader-only filter set kept by task
# exclusion (issue #10794), `BREAKDOWNS` is held to the Rust report by `test_card_stats.py`, and `WILSON_Z`
# is a math constant (the engine's `STATS_INTERVAL_Z`), not a game list.
PILOT_FILTERS = ("human", "ai", "unified")

# R377's breakdowns, in column order.
BREAKDOWNS = ("in_deck", "opening_hand", "going_first", "going_second", "played", "drawn_not_played", "not_drawn")


def _string_union_words(text: str, enum: str, path: str | Path) -> tuple[str, ...]:
    """The literals of a `string_union!` enum, in the Rust's order."""
    block = re.search(rf"pub enum {enum} \{{(.*?)\n\}}", text, re.DOTALL)
    if block is None:
        raise ValueError(f"{path}: no {enum} words")
    words = tuple(re.findall(r'"([^"]+)"', block[1]))
    if not words:
        raise ValueError(f"{path}: no {enum} words")
    return words


@functools.cache
def game_seats(path: str | Path = SEATS_SOURCE_PATH) -> tuple[str, ...]:
    """The seats (`PlayerId`'s literals), read off `catalog_types.rs`."""
    return _string_union_words(Path(path).read_text(encoding="utf-8"), "PlayerId", path)


@functools.cache
def game_sources(path: str | Path = STATS_SOURCE_PATH) -> tuple[str, ...]:
    """Every record source (`GameSource`'s literals), read off `wire/stats.rs`."""
    return _string_union_words(Path(path).read_text(encoding="utf-8"), "GameSource", path)


@functools.cache
def source_filters(path: str | Path = STATS_SOURCE_PATH) -> tuple[str, ...]:
    """Every source filter (`SourceFilter`'s literals, with its `all`), read off `wire/stats.rs`."""
    return _string_union_words(Path(path).read_text(encoding="utf-8"), "SourceFilter", path)


@functools.cache
def game_modes(path: str | Path = STATS_SOURCE_PATH) -> tuple[str, ...]:
    """Every game mode (`GameMode`'s literals), read off `wire/stats.rs`."""
    return _string_union_words(Path(path).read_text(encoding="utf-8"), "GameMode", path)


@functools.cache
def duos_opponents(path: str | Path = DUOS_SOURCE_PATH) -> tuple[str, ...]:
    """The Duos gate's opponents, read off `DuosOpponent`'s `Display` in `duos.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    impl = re.search(r"impl std::fmt::Display for DuosOpponent \{(.*?)\n\}", text, re.DOTALL)
    if impl is None:
        raise ValueError(f"{path}: no DuosOpponent opponents")
    opponents = tuple(re.findall(r'DuosOpponent::\w+ => "([^"]+)"', impl[1]))
    if not opponents:
        raise ValueError(f"{path}: no DuosOpponent opponents")
    return opponents


CATALOG_PATH = Path(__file__).resolve().parents[2] / "crates" / "cards" / "catalog.json"

# What a played delta and a rate are measured in: R377's "percentage points".
POINTS = 100.0

GAMES_COLUMNS = {
    "id": "str",
    "source": "str",
    "mode": "str",
    "patch": "str",
    "first": "str",
    "winner": "str",
    "reason": "str",
    "turns": "int64",
    # R1367000: the build that played it, for splitting a patch's figures by AI build (notebook 01); NA without one.
    "commit": "str",
    "ai_generation": "Int64",
}
SEATS_COLUMNS = {
    "game": "str",
    "seat": "str",
    "pilot": "str",
    "went_first": "bool",
    "result": "str",
    # R1256000: per-seat counts, NA on records written before the change.
    "fatigue_draws": "Int64",
    "fatigue_damage": "Int64",
    "traps_set": "Int64",
    "traps_fired": "Int64",
    "position_switches": "Int64",
    "radiant_upgrades": "Int64",
}
SEAT_CARDS_COLUMNS = {
    "game": "str",
    "seat": "str",
    "card": "str",
    "in_opening": "bool",
    "drawn": "bool",
    "played": "bool",
    "first_played_turn": "Int64",
}


@dataclass(frozen=True)
class Records:
    """The three tables a set of record files makes. `game` joins `seats` and `seat_cards` to `games.id`."""

    games: pd.DataFrame
    seats: pd.DataFrame
    seat_cards: pd.DataFrame


def _table(rows: list[dict], columns: dict[str, str]) -> pd.DataFrame:
    return pd.DataFrame(rows, columns=list(columns)).astype(columns)


def _result(winner: str, seat: str, reason: str, loser_draws: tuple[str, ...]) -> str:
    """A seat's outcome: a draw is a game not won (R377), and the loser of a game that ended by a reason in
    `loser_draws` (R1843004) drew, as `game_over::seat_outcome` scores it."""
    if winner == "draw":
        return "draw"
    if winner == seat:
        return "win"
    return "draw" if reason in loser_draws else "loss"


def _first_turns(played: list[str], turns: list[int] | None) -> dict[str, int]:
    """The turn each card was first played on; `playedTurns` runs beside `played`, and older files lack it."""
    first: dict[str, int] = {}
    if turns is None:
        return first
    for card, turn in zip(played, turns, strict=True):
        if card not in first or turn < first[card]:
            first[card] = turn
    return first


def _count(summary: dict, name: str) -> int | None:
    """R1256000: one per-seat count: absent is None, anything but a non-negative int is refused."""
    if name not in summary:
        return None
    value = summary[name]
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError(f"{name} is not a non-negative whole number (got {value!r})")
    return value


def _build(record: dict) -> tuple[str | None, int | None]:
    """R1367000: a record's build as `record_build` reads it: absent or null is no build, a present one names a
    non-empty commit, and its `aiGeneration`, absent on a game no AI played, is a non-negative whole number."""
    build = record.get("build")
    if build is None:
        return None, None
    if not isinstance(build, dict):
        raise ValueError("build is not an object")
    commit = build.get("commit")
    if not isinstance(commit, str) or not commit:
        raise ValueError(f"build.commit is not a non-empty string (got {commit!r})")
    generation = build.get("aiGeneration")
    if generation is not None and (isinstance(generation, bool) or not isinstance(generation, int) or generation < 0):
        raise ValueError(f"build.aiGeneration is not a non-negative whole number (got {generation!r})")
    return commit, generation


def _read_record(record: dict, games: list[dict], seats: list[dict], seat_cards: list[dict]) -> None:
    game = record["game"]
    game_id = record["id"]
    winner = game["winner"]
    loser_draws = loser_draws_reasons()
    commit, ai_generation = _build(record)
    games.append(
        {
            "id": game_id,
            "source": record["source"],
            "mode": record["mode"],
            "patch": record["patch"],
            "first": game["first"],
            "winner": winner,
            "reason": game["reason"],
            "turns": game["turns"],
            "commit": commit,
            "ai_generation": ai_generation,
        }
    )
    for seat in game_seats():
        summary = game["seats"][seat]
        seats.append(
            {
                "game": game_id,
                "seat": seat,
                "pilot": record["pilots"][seat],
                "went_first": game["first"] == seat,
                "result": _result(winner, seat, game["reason"], loser_draws),
                "fatigue_draws": _count(summary, "fatigueDraws"),
                "fatigue_damage": _count(summary, "fatigueDamage"),
                "traps_set": _count(summary, "trapsSet"),
                "traps_fired": _count(summary, "trapsFired"),
                "position_switches": _count(summary, "positionSwitches"),
                "radiant_upgrades": _count(summary, "radiantUpgrades"),
            }
        )
        opening = set(summary["opening"])
        drawn = set(summary["drawn"])
        # R4279000: a card an effect cast or summoned from the deck or the hand went into play, so it is played.
        cast = summary.get("castOrSummoned") or []
        played = set(summary["played"]) | {use["card"] for use in cast}
        first_played = _first_turns(summary["played"], summary.get("playedTurns"))
        for use in cast:
            if use["card"] not in first_played or use["turn"] < first_played[use["card"]]:
                first_played[use["card"]] = use["turn"]
        # Each deck once per game, in the order the deck first names a card (R377).
        for card in dict.fromkeys(summary["deck"]):
            seat_cards.append(
                {
                    "game": game_id,
                    "seat": seat,
                    "card": card,
                    "in_opening": card in opening,
                    "drawn": card in drawn,
                    "played": card in played,
                    "first_played_turn": first_played.get(card),
                }
            )


def load(paths: str | Path | Iterable[str | Path]) -> Records:
    """Every record of every file, in the order the files are named and the lines written.

    A blank line is skipped. A line that is not a record, or whose id an earlier line holds, raises a
    ValueError naming its file and line.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    games: list[dict] = []
    seats: list[dict] = []
    seat_cards: list[dict] = []
    where: dict[str, str] = {}
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                if not line.strip():
                    continue
                here = f"{path}: line {number}"
                try:
                    record = json.loads(line)
                    game_id = record["id"]
                    _read_record(record, games, seats, seat_cards)
                except (KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a game record ({error!r})") from error
                if game_id in where:
                    raise ValueError(f"{here}: record {game_id!r} is also at {where[game_id]}")
                where[game_id] = here
    return Records(
        games=_table(games, GAMES_COLUMNS),
        seats=_table(seats, SEATS_COLUMNS),
        seat_cards=_table(seat_cards, SEAT_CARDS_COLUMNS),
    )


def load_catalog(path: str | Path = CATALOG_PATH) -> pd.DataFrame:
    """The catalog (`crates/cards/catalog.json`) as one row per card, indexed by id.

    Columns: name, set, rarity, cost, type, tags (a tuple of strings). Tokens are in it, with rarity "Token".
    """
    with open(path, encoding="utf-8") as file:
        catalog = json.load(file)
    rows = [
        {
            "id": card["id"],
            "name": card["name"],
            "set": card["set"],
            "rarity": card["rarity"],
            "cost": card["cost"],
            "type": card["type"],
            "tags": tuple(card["tags"]),
        }
        for card in catalog.values()
    ]
    return pd.DataFrame(rows, columns=["id", "name", "set", "rarity", "cost", "type", "tags"]).set_index("id")


# The faces a sweep deals its forced card on (#4466), read off the Rust so none is restated:
# SWEEP_SOURCE_PATH is defined with `ai_sweep` below; `sweep_faces` reads `SweepFace::as_str`
# in `sweep.rs`, and a line with no `face` reads as `base`.
SWEEP_COLUMNS = {
    "card": "str",
    "tier": "str",
    "face": "str",
    "games": "int64",
    "drawn_games": "int64",
    "affordable_turns": "int64",
    "draw_cast_games": "int64",
    "playable_turns": "int64",
    "plays": "int64",
    "uses": "int64",
    "landed_uses": "int64",
    "errors": "int64",
    "timeouts": "int64",
    "raw_timeouts": "int64",
    "capped_games": "int64",
    "eval_delta_sum": "float64",
    "eval_delta_count": "int64",
    "eval_delta_mean": "float64",
    "losing_plays": "int64",
    "winning_plays": "int64",
    "flags": "object",
    "unswept": "bool",
    "first_failure_seed": "str",
    "first_failure_seat": "str",
    "first_failure_message": "str",
}


def _sweep_row(line: dict) -> dict:
    count = line["evalDeltaCount"]
    face = line.get("face", "base")
    if face not in sweep_faces():
        raise ValueError(f"face {face!r}")
    seed, seat, message = _pass2_failure(line.get("firstFailure"))
    return {
        "card": line["defId"],
        "tier": line["tier"],
        "face": face,
        "games": line["games"],
        "drawn_games": line["drawnGames"],
        "affordable_turns": line["affordableTurns"],
        # R6622000: the games the card's cast resolved on as a cast-on-draw draw; 0 before the field.
        "draw_cast_games": line.get("drawCastGames", 0),
        # R2425000: the turns the card could be played, beside the turns it could be paid for. A line
        # that predates the field reads 0, as the Rust's `#[serde(default)]` does.
        "playable_turns": line.get("playableTurns", 0),
        "plays": line["plays"],
        # R6496000: the AI's Activate actions on the card, and the plays it then Activated that turn.
        # Report only, read by no flag; 0 for a line that predates either field.
        "uses": line.get("uses", 0),
        "landed_uses": line.get("landedUses", 0),
        "errors": line["errors"],
        "timeouts": line["timeouts"],
        # R977000: the timeouts before the re-timer. A line that predates the field reads 0, as the Rust's
        # `#[serde(default)]` does.
        "raw_timeouts": line.get("rawTimeouts", 0),
        # R5248000: the games still running at the move cap, also counted in both timeouts; 0 before it.
        "capped_games": line.get("cappedGames", 0),
        "eval_delta_sum": line["evalDeltaSum"],
        "eval_delta_count": count,
        # The mean change of the AI's evaluation per play; no plays, no mean (not a mean of zero).
        "eval_delta_mean": line["evalDeltaSum"] / count if count > 0 else float("nan"),
        # R390: the plays on which the AI lost the game, out of the mean (`selfKill`'s count). A line
        # that predates the field reads 0, as the Rust's `#[serde(default)]` does.
        "losing_plays": line.get("losingPlays", 0),
        # R390: the plays on which the AI won the game, beside the losing ones; 0 before the field.
        "winning_plays": line.get("winningPlays", 0),
        "flags": list(line["flags"]),
        "unswept": line["unswept"],
        "first_failure_seed": seed,
        "first_failure_seat": seat,
        "first_failure_message": message,
    }


def load_sweep(paths: str | Path | Iterable[str | Path]) -> pd.DataFrame:
    """A sweep's pass-1 lines (`cargo jackioh sweep --json`) as one row per card, tier and face.

    Columns: card, tier, face (`base` or `radiant`, the face the card was dealt on, #4466; `base` for a line
    with none), games, drawn_games, affordable_turns, draw_cast_games (the games the card drew and cast
    as a cast-on-draw card, R6622000; 0 for a line that predates it), playable_turns (the turns the card
    could be played, R2425000; 0 for a line that predates it), plays, uses (the AI's `Activate` actions on
    the card, R6496000; 0 for a line that predates it) and landed_uses (plays it then Activated that turn;
    0 for a line that predates it, and, like uses, read by no flag), errors, timeouts, raw_timeouts,
    capped_games (the games still running at the move cap, R5248000, counted inside both timeouts),
    eval_delta_sum, eval_delta_count,
    eval_delta_mean (NaN with no plays), losing_plays (the plays on which the AI lost the game, `selfKill`'s
    count), winning_plays (the plays on which it won; both 0 for a line that predates them, as is
    capped_games, and read by no flag), flags (a list of `error`, `timeout`, `neverPlayed`, `selfHarm` and
    `selfKill`, as the sweep wrote them), unswept (never once affordable in hand: no evidence either way) and,
    for display only, first_failure_seed, first_failure_seat and first_failure_message (the line's first game
    that erred, else its first that timed out, and its first error's seat and message; "" where it has none,
    and in an older slice: no flag reads them). `timeouts` is what flags a card (after the sweep re-timed each slow
    decision, R977000); `raw_timeouts` is the slow decisions before that re-timing, shown beside it and read
    by no flag (0 for a line that predates the field). A pass-2 line (`--pass2`'s, which names a `forced`
    card) is skipped, so the files of a whole sweep may be named together. A blank line is skipped; a line
    that is not a result, or a card, tier and face an earlier line holds, raises a ValueError naming its file
    and line.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    rows: list[dict] = []
    where: dict[tuple[str, str, str], str] = {}
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                if not line.strip():
                    continue
                here = f"{path}: line {number}"
                try:
                    parsed = json.loads(line)
                    if "forced" in parsed and "defId" not in parsed:
                        continue
                    row = _sweep_row(parsed)
                except (KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a sweep result ({error!r})") from error
                card, tier, face = key = (row["card"], row["tier"], row["face"])
                if key in where:
                    named = tier if face == "base" else f"{tier} ({face})"
                    raise ValueError(f"{here}: {card} at {named} is also at {where[key]}")
                where[key] = here
                rows.append(row)
    return pd.DataFrame(rows, columns=list(SWEEP_COLUMNS)).astype(SWEEP_COLUMNS)


# The sweep's own thresholds (`AI_SWEEP` in `crates/ai/src/sweep.rs`), read off the Rust so none is restated.
SWEEP_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "ai" / "src" / "sweep.rs"
AI_SWEEP_FIELDS = (
    "min_affordable_turns",
    "self_harm_delta",
    "ban_affordable_turns",
    "never_played_odds",
    "ban_harm_plays",
    "min_losing_plays",
    "ban_losing_plays",
)


@functools.cache
def ai_sweep(path: str | Path = SWEEP_SOURCE_PATH) -> dict[str, float]:
    """The sweep's judgement thresholds (`AI_SWEEP`) as `AI_SWEEP_FIELDS` to numbers, read off `sweep.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    block = re.search(r"pub const AI_SWEEP: AiSweep = AiSweep \{(.*?)\n\};", text, re.DOTALL)
    if block is None:
        raise ValueError(f"{path}: no AI_SWEEP")
    rules = {}
    for name in AI_SWEEP_FIELDS:
        found = re.search(rf"^\s*{name}: (-?\d+(?:\.\d+)?),", block[1], re.MULTILINE)
        if found is None:
            raise ValueError(f"{path}: AI_SWEEP has no {name}")
        rules[name] = float(found[1])
    return rules


@functools.cache
def sweep_faces(path: str | Path = SWEEP_SOURCE_PATH) -> tuple[str, ...]:
    """The faces a sweep deals its forced card on (#4466), read off `SweepFace::as_str` in `sweep.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    impl = re.search(r"impl SweepFace \{(.*?)\n\}", text, re.DOTALL)
    if impl is None:
        raise ValueError(f"{path}: no SweepFace face")
    block = re.search(r"pub fn as_str\(self\)[^{]*\{.*?match self \{(.*?)\n    \}", impl[1], re.DOTALL)
    if block is None:
        raise ValueError(f"{path}: no SweepFace face")
    faces = tuple(re.findall(r'SweepFace::\w+ => "([^"]+)"', block[1]))
    if not faces:
        raise ValueError(f"{path}: no SweepFace face")
    return faces


# The cards the AI keeps in hand on purpose, which the sweep never flags `neverPlayed` (R10405000), read off the Rust
# so none is restated.
AI_CONFIG_PATH = Path(__file__).resolve().parents[2] / "crates" / "ai" / "src" / "config.rs"
AI_HOLD_LISTS = ("AI_LAST_RESORT", "AI_HELD_WHILE_DOOMED", "AI_HELD_UNSUPPORTED")


@functools.cache
def ai_held_cards(path: str | Path = AI_CONFIG_PATH) -> frozenset[str]:
    """The ids on the AI's hold lists (`AI_HOLD_LISTS`), read off `config.rs` (`held_on_purpose` in `sweep.rs`)."""
    text = Path(path).read_text(encoding="utf-8")
    held = set()
    for name in AI_HOLD_LISTS:
        found = re.search(rf"^pub const {name}: &\[&str\] = &\[([^\]]*)\];", text, re.MULTILINE)
        if found is None:
            raise ValueError(f"{path}: no {name}")
        held.update(re.findall(r'"([^"]+)"', found[1]))
    return frozenset(held)


# The reasons whose loser draws (`LOSER_DRAWS_REASONS`, R1843004), read off the generated `engineConfig.ts` so none
# is restated. Read when a record is read, not at import, so the module loads without the generated file.
ENGINE_CONFIG_PATH = Path(__file__).resolve().parents[2] / "apps" / "web" / "src" / "wire" / "engineConfig.ts"


@functools.cache
def loser_draws_reasons(path: str | Path = ENGINE_CONFIG_PATH) -> tuple[str, ...]:
    """The game-over reasons that score the loser a draw (`LOSER_DRAWS_REASONS`), read off `engineConfig.ts`."""
    text = Path(path).read_text(encoding="utf-8")
    found = re.search(r"^export const LOSER_DRAWS_REASONS\b[^=\n]*=\s*\[([^\]]*)\]", text, re.MULTILINE)
    if found is None:
        raise ValueError(f"{path}: no LOSER_DRAWS_REASONS")
    reasons = tuple(re.findall(r'"([^"]+)"', found[1]))
    if not reasons:
        raise ValueError(f"{path}: LOSER_DRAWS_REASONS names no reason")
    return reasons


PASS2_COLUMNS = {
    "card": "str",
    "tier": "str",
    "face": "str",
    "forced": "bool",
    "games": "int64",
    "drawn_games": "int64",
    "affordable_turns": "int64",
    "draw_cast_games": "int64",
    "playable_turns": "int64",
    "plays": "int64",
    "uses": "int64",
    "landed_uses": "int64",
    "errors": "int64",
    "timeouts": "int64",
    "raw_timeouts": "int64",
    "capped_games": "int64",
    "eval_delta_sum": "float64",
    "eval_delta_count": "int64",
    "eval_delta_mean": "float64",
    "losing_plays": "int64",
    "winning_plays": "int64",
    "flags": "object",
    "half_flags": "object",
    "status": "str",
    "first_failure_seed": "str",
    "first_failure_seat": "str",
    "first_failure_message": "str",
}

# The numbers a pass-2 entry carries, as the column they sum into and the key the sweep writes them under.
PASS2_NUMBERS = {
    "games": "games",
    "drawn_games": "drawnGames",
    "affordable_turns": "affordableTurns",
    "draw_cast_games": "drawCastGames",
    "playable_turns": "playableTurns",
    "plays": "plays",
    "uses": "uses",
    "landed_uses": "landedUses",
    "errors": "errors",
    "timeouts": "timeouts",
    "raw_timeouts": "rawTimeouts",
    "capped_games": "cappedGames",
    "eval_delta_sum": "evalDeltaSum",
    "eval_delta_count": "evalDeltaCount",
    "losing_plays": "losingPlays",
    "winning_plays": "winningPlays",
}

# An older slice has no playableTurns, losingPlays, rawTimeouts, cappedGames or winningPlays, and the sweep
# leaves drawCastGames, uses and landedUses out at 0 (R6622000, R6496000): read as 0, as the Rust's serde
# default does.
PASS2_OPTIONAL = (
    "draw_cast_games",
    "playable_turns",
    "uses",
    "landed_uses",
    "losing_plays",
    "raw_timeouts",
    "capped_games",
    "winning_plays",
)


def _pass2_entry(tier: str, entry: dict) -> tuple[tuple[str, str, str], dict]:
    face = entry.get("face", "base")
    if face not in sweep_faces():
        raise ValueError(f"face {face!r}")
    numbers = {
        column: entry.get(name, 0) if column in PASS2_OPTIONAL else entry[name]
        for column, name in PASS2_NUMBERS.items()
    }
    return (entry["defId"], tier, face), numbers


def _pass2_failure(failure) -> tuple[str, str, str]:
    """A sweep line's `firstFailure` as (seed, seat, message), each "" when there is none or it has no error."""
    if failure is None:
        return ("", "", "")
    if not isinstance(failure, dict):
        raise ValueError("firstFailure is not an object")
    error = failure.get("error")
    if error is None:
        error = {}
    if not isinstance(error, dict):
        raise ValueError("firstFailure's error is not an object")
    return (failure["seed"], error.get("seat", ""), error.get("message", ""))


def _suspect_first_error(error) -> tuple[str, str]:
    """A suspect entry's `firstError` as (seat, message), each "" when it has none (an older slice, or a game that only timed out)."""
    if error is None:
        return ("", "")
    if not isinstance(error, dict):
        raise ValueError("firstError is not an object")
    return (error.get("seat", ""), error.get("message", ""))


def _pass2_mean(totals: dict) -> float:
    return totals["eval_delta_sum"] / max(totals["eval_delta_count"], 1)


def _no_play_odds(totals: dict, other: dict | None, rules: dict[str, float]) -> float | None:
    """The chance of no play on this face's playable turns at the rate its other face was played on its own, when
    that face gives one (`ban_affordable_turns` playable turns and a play), else None (`no_play_odds`, R8416000)."""
    if other is None or other["playable_turns"] < rules["ban_affordable_turns"] or other["plays"] == 0:
        return None
    rate = min(other["plays"] / other["playable_turns"], 1.0)
    return (1.0 - rate) ** float(totals["playable_turns"])


def _pass2_flags(card: str, totals: dict, other: dict | None, rules: dict[str, float]) -> list[str]:
    """The flags pass 2's own numbers raise at ban strength, in `judge_card`'s order (R390, R2425000, R601).

    `other` is the card's other face at the same tier (None when pass 2 never dealt it): a face never played is
    banned only when no play is unlikely at that face's rate, and with no rate as before (R8416000).
    A card the AI holds on purpose is never flagged `neverPlayed` (R10405000)."""
    flags = []
    if totals["errors"] > 0:
        flags.append("error")
    if totals["timeouts"] > 0:
        flags.append("timeout")
    never_played = totals["playable_turns"] >= rules["ban_affordable_turns"] and totals["plays"] == 0
    if never_played and card not in ai_held_cards():
        odds = _no_play_odds(totals, other, rules)
        if odds is None or odds <= rules["never_played_odds"]:
            flags.append("neverPlayed")
    if totals["eval_delta_count"] >= rules["ban_harm_plays"] and _pass2_mean(totals) < rules["self_harm_delta"]:
        flags.append("selfHarm")
    if totals["losing_plays"] >= rules["ban_losing_plays"]:
        flags.append("selfKill")
    return flags


def _pass2_half_flags(card: str, totals: dict, rules: dict[str, float]) -> list[str]:
    """The same flags at half strength, which keep a card on the watch list (`half_flags` in the Rust)."""
    flags = []
    hardly_played = totals["playable_turns"] >= rules["min_affordable_turns"] and totals["plays"] <= 1
    if hardly_played and card not in ai_held_cards():
        flags.append("neverPlayed")
    if totals["eval_delta_count"] > 0 and _pass2_mean(totals) < rules["self_harm_delta"] / 2:
        flags.append("selfHarm")
    if totals["losing_plays"] >= max(int(rules["min_losing_plays"]) // 2, 1):
        flags.append("selfKill")
    return flags


def load_sweep_pass2(paths: str | Path | Iterable[str | Path]) -> pd.DataFrame:
    """A sweep's pass-2 lines (`cargo jackioh sweep --pass2`, the pass that bans) as one row per card, tier and face.

    A pass-2 line forces one at-risk card and lists, in `cards`, that card first and every other at-risk
    card the AI was dealt as filler. A row sums a card's numbers over every pass-2 game it was dealt in,
    forced or filler, as `pass2_stats` does for the verdict, and `forced` is true when some line forced it
    (a filler-only row is in the frame and was judged by no line of its own). `raw_timeouts` sums the slow
    decisions before the re-timer (R977000) beside the re-timed `timeouts`; only `timeouts` raises the
    `timeout` flag, and, like `timeouts`, it counts only the games the card was forced in, so a filler-only
    row reads 0. `capped_games` is the games still running at the move cap (R5248000), which are also counted
    in `timeouts` and `raw_timeouts`, so it is a subset of them, not an addition: the Rust verdict prints
    `timeouts - capped_games` as slow decisions beside `capped_games` as capped games, and this frame lets a
    reader derive the same split. It too counts only the games the card was forced in (a filler-only row reads
    0), and no flag reads it. `winning_plays` sums, over every game the card was dealt in, the plays on which
    the AI went on to win the game, beside `losing_plays`; no flag reads it either. A slice that predates
    either field reads 0 for it. `uses` sums the AI's `Activate` actions on the card and `landed_uses` the
    plays it then Activated that turn (R6496000), over every game the card was dealt in; no flag and no
    status reads them, and a line without them reads 0. `draw_cast_games` counts the games in which the AI
    drew the card as a cast-on-draw card and its cast resolved (R6622000), once per game; a line without
    it reads 0.

    Columns: card, tier, face (`base` or `radiant`), forced, games, drawn_games, affordable_turns,
    draw_cast_games, playable_turns, plays, uses, landed_uses, errors, timeouts, raw_timeouts, capped_games, eval_delta_sum, eval_delta_count,
    eval_delta_mean (NaN with no plays), losing_plays, winning_plays, flags (what pass 2's numbers raise at ban strength: `error`, `timeout`,
    `neverPlayed`, `selfHarm`, `selfKill`, in the sweep's order; a face never played is flagged only when no play is
    unlikely at the rate the row of its other face at that tier gives, or that row gives none, R8416000,
    and a card on the AI's hold lists never is, R10405000), half_flags (the same at half strength,
    which keeps a card on the watch list), status and, for display only, first_failure_seed,
    first_failure_seat and first_failure_message. Status: `banned` (a flag), else `watched` (cleared of a ban,
    a half flag keeps it watched), else `unswept` (never affordable, never draw-cast and never played in these
    games, R186, R6622000 and R8153000: no evidence either way), else `cleared`. The status reads pass 2 alone; `cargo jackioh sweep --report` over the pass-1
    files too is the verdict of record (a pass-1 error or timeout also bans, pass-1 half flags also watch).

    The three `first_failure_*` columns belong to the line that forced the card and are "" for a filler-only
    row, a line with no failed game and an older slice: the seed of that line's first game that erred (else
    its first that timed out) and its first error's seat and message, if it has one, to trace that game.
    They are display only: no flag and no status reads them, and a message may vary with the clock.

    Pass-1 lines are skipped, so the files of a whole sweep may be named together. A blank line is
    skipped; a line that is neither, or a second line forcing a card, tier and face an earlier one forced,
    raises a ValueError naming its file and line.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    rules = ai_sweep()
    totals: dict[tuple[str, str, str], dict] = {}
    where: dict[tuple[str, str, str], str] = {}
    failures: dict[tuple[str, str, str], tuple[str, str, str]] = {}
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                if not line.strip():
                    continue
                here = f"{path}: line {number}"
                try:
                    parsed = json.loads(line)
                    if not isinstance(parsed, dict):
                        raise ValueError("not an object")
                    if "forced" not in parsed:
                        if "defId" in parsed:
                            continue
                        raise ValueError("neither a pass-1 nor a pass-2 line")
                    forced, tier = parsed["forced"], parsed["tier"]
                    entries = [_pass2_entry(tier, entry) for entry in parsed["cards"]]
                    failure = _pass2_failure(parsed.get("firstFailure"))
                except (KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a sweep result ({error!r})") from error
                face = next((key[2] for key, _ in entries if key[0] == forced), "base")
                key = (forced, tier, face)
                if key in where:
                    named = tier if face == "base" else f"{tier} ({face})"
                    raise ValueError(f"{here}: {forced} at {named} is also at {where[key]}")
                where[key] = here
                failures[key] = failure
                for entry_key, numbers in entries:
                    total = totals.setdefault(entry_key, dict.fromkeys(PASS2_NUMBERS, 0))
                    for column, value in numbers.items():
                        total[column] += value
    rows = []
    for (card, tier, face), total in totals.items():
        other_face = next(other for other in sweep_faces() if other != face)
        flags = _pass2_flags(card, total, totals.get((card, tier, other_face)), rules)
        half_flags = _pass2_half_flags(card, total, rules)
        if flags:
            status = "banned"
        elif half_flags:
            status = "watched"
        elif total["affordable_turns"] == 0 and total["draw_cast_games"] == 0 and total["plays"] == 0:
            status = "unswept"
        else:
            status = "cleared"
        count = total["eval_delta_count"]
        rows.append(
            {
                "card": card,
                "tier": tier,
                "face": face,
                "forced": (card, tier, face) in where,
                **total,
                "eval_delta_mean": total["eval_delta_sum"] / count if count > 0 else float("nan"),
                "flags": flags,
                "half_flags": half_flags,
                "status": status,
                **dict(
                    zip(
                        ("first_failure_seed", "first_failure_seat", "first_failure_message"),
                        failures.get((card, tier, face), ("", "", "")),
                        strict=True,
                    )
                ),
            }
        )
    return pd.DataFrame(rows, columns=list(PASS2_COLUMNS)).astype(PASS2_COLUMNS)


SUSPECT_COLUMNS = {
    "forced": "str",
    "tier": "str",
    "face": "str",
    "suspect": "str",
    "seed": "str",
    "errors": "int64",
    "timeouts": "int64",
    "first_error_seat": "str",
    "first_error_message": "str",
}


def _suspect_row(forced: str, tier: str, face: str, suspect: dict) -> dict:
    """One pass-2 suspect entry as a row: the entry's suspect card, seed and counts, under the
    enclosing line's forced card, tier and face."""
    if not isinstance(suspect, dict):
        raise ValueError("suspect is not an object")
    for name in ("defId", "seed"):
        if not isinstance(suspect[name], str):
            raise ValueError(f"{name} is not a string (got {suspect[name]!r})")
    for name in ("errors", "timeouts"):
        value = suspect[name]
        if isinstance(value, bool) or not isinstance(value, int) or value < 0:
            raise ValueError(f"{name} is not a non-negative whole number (got {value!r})")
    seat, message = _suspect_first_error(suspect.get("firstError"))
    return {
        "forced": forced,
        "tier": tier,
        "face": face,
        "suspect": suspect["defId"],
        "seed": suspect["seed"],
        "errors": suspect["errors"],
        "timeouts": suspect["timeouts"],
        "first_error_seat": seat,
        "first_error_message": message,
    }


def load_sweep_suspects(paths: str | Path | Iterable[str | Path]) -> pd.DataFrame:
    """A sweep's pass-2 suspect games (`cargo jackioh sweep --pass2`'s `suspects`) as one row per suspect.

    An `error` or `timeout` bans only its game's forced card and is listed against every other at-risk
    card dealt in that game as a suspect (R390): triage only, banning nothing by itself.

    Columns: forced (the card whose line names the suspect), tier, face (the forced card's face in that
    line, `base` or `radiant`, `base` for a line with none, as in `load_sweep_pass2`; the filler counts as
    its ordinary face since only the forced card is ever dealt Radiant), suspect (the at-risk filler card),
    seed (the game it was dealt in), errors and timeouts (that game's counts), first_error_seat and
    first_error_message (that game's first error, "" for an older slice or a game that only timed out; to
    tell whether suspects share one failure, and read by no flag or status, as error text may vary, R5679005). Pass-1 lines are skipped,
    so the files of a whole sweep may be named together; a line with no `suspects` key reads as no
    suspects, as an older slice. A blank line is skipped; a line that is neither a pass-1 nor a pass-2
    line, or a suspect entry that is not an object, names no suspect card, seed or counts, or has a
    `firstError` that is not an object, raises a
    ValueError naming its file and line. No input line at all is the empty table with its columns.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    rows: list[dict] = []
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                if not line.strip():
                    continue
                here = f"{path}: line {number}"
                try:
                    parsed = json.loads(line)
                    if not isinstance(parsed, dict):
                        raise ValueError("not an object")
                    if "forced" not in parsed:
                        if "defId" in parsed:
                            continue
                        raise ValueError("neither a pass-1 nor a pass-2 line")
                    forced, tier = parsed["forced"], parsed["tier"]
                    entries = [_pass2_entry(tier, entry) for entry in parsed["cards"]]
                    face = next((key[2] for key, _ in entries if key[0] == forced), "base")
                    for suspect in parsed.get("suspects", []):
                        rows.append(_suspect_row(forced, tier, face, suspect))
                except (KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a sweep result ({error!r})") from error
    return pd.DataFrame(rows, columns=list(SUSPECT_COLUMNS)).astype(SUSPECT_COLUMNS)


GENERATION_COLUMNS = {
    "generation": "int64",
    "lane": "str",
    "date": "str",
    "parent": "str",
    "tree": "str",
    "vs_random_wins": "Int64",
    "vs_random_games": "Int64",
    "vs_parent_wins": "Int64",
    "vs_parent_games": "Int64",
    "shadow_ban": "Int64",
    "parent_shadow_ban": "Int64",
}

_OUT_OF = re.compile(r"(\d+)/(\d+)")


def _wins_of_games(value: str | None) -> tuple[int | None, int | None]:
    """A gate's "93/100" as (93, 100); null as (None, None)."""
    if value is None:
        return None, None
    found = _OUT_OF.fullmatch(value)
    if found is None:
        raise ValueError(f"{value!r} is not wins/games")
    return int(found[1]), int(found[2])


def _generation_row(line: dict) -> dict:
    vs_random = _wins_of_games(line["vsRandom"])
    vs_parent = _wins_of_games(line.get("vsParent"))
    return {
        "generation": line["generation"],
        "lane": line["lane"],
        "date": line["date"],
        "parent": line["parent"],
        "tree": line.get("tree"),
        "vs_random_wins": vs_random[0],
        "vs_random_games": vs_random[1],
        "vs_parent_wins": vs_parent[0],
        "vs_parent_games": vs_parent[1],
        "shadow_ban": line.get("shadowBan"),
        "parent_shadow_ban": line.get("parentShadowBan"),
    }


def load_generations(repo_root: str | Path) -> pd.DataFrame:
    """The AI's generations, oldest first: `crates/ai/generation.json` and `training/history/*.jsonl` under `repo_root`.

    One row per generation: generation, lane, date, parent (the commit it was built from, None for the
    first), tree (the source tree's hash as the line stores it, NA where it has none), vs_random_wins and vs_random_games, vs_parent_wins and vs_parent_games (NA for a generation with
    no parent) and shadow_ban and parent_shadow_ban (cards kept out of the AI's decks at promotion time,
    R186; NA where the line does not say; the live count is `crates/ai/generation.json`'s, rewritten by
    each sweep of record). Generations count across every lane, so a number is one line: the history's line
    for a generation wins over `generation.json`'s, which holds the newest line again (and generation 0,
    which no history holds). A history directory that does not exist is no history; two history lines for
    one generation, or a line that cannot be read, raise a ValueError naming its file and line.
    """
    root = Path(repo_root)
    current_path = root / "crates" / "ai" / "generation.json"
    try:
        with open(current_path, encoding="utf-8") as file:
            current = _generation_row(json.load(file))
    except (KeyError, TypeError, ValueError) as error:
        raise ValueError(f"{current_path}: not a generation ({error!r})") from error
    rows: dict[int, dict] = {}
    where: dict[int, str] = {}
    for path in sorted((root / "training" / "history").glob("*.jsonl")):
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                if not line.strip():
                    continue
                here = f"{path}: line {number}"
                try:
                    row = _generation_row(json.loads(line))
                except (KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a generation ({error!r})") from error
                number_of = row["generation"]
                if number_of in where:
                    raise ValueError(f"{here}: generation {number_of} is also at {where[number_of]}")
                where[number_of] = here
                rows[number_of] = row
    rows.setdefault(current["generation"], current)
    ordered = [rows[number] for number in sorted(rows)]
    return pd.DataFrame(ordered, columns=list(GENERATION_COLUMNS)).astype(GENERATION_COLUMNS)


# What `cargo jackioh gate --duos` writes before each line.
DUOS_GATE_PREFIX = "[gate duos]"

DUOS_GAMES_COLUMNS = {
    "seed": "str",
    "opponent": "str",
    "subject": "str",
    "won": "bool",
    "drawn": "bool",
    "reason": "str",
    "actions": "int64",
    "rejected": "int64",
    "ai_rejected": "int64",
    "fallbacks": "int64",
    "sim_panics": "int64",
    "decisions_cut": "int64",
    "first_panic_seat": "str",
    "first_panic_message": "str",
    "first_pool_panic_seat": "str",
    "first_pool_panic_message": "str",
    "pool_panics": "int64",
    "first_pass_panic_seat": "str",
    "first_pass_panic_message": "str",
    "pass_panics": "int64",
    "replay_errors": "int64",
    "thrown": "int64",
    "first_thrown_seat": "str",
    "first_thrown_message": "str",
    "slowest_decision_ms": "float64",
    "slowest_decision_at": "Int64",
    "slowest_decision_ordinal": "Int64",
}
# The 1v1 search's stats (`SearchStats`), NA on a row whose decision the search never answered.
DUOS_STATS_COLUMNS = {
    "nodes": "nodes",
    "determinizations": "determinizations",
    "lines": "lines",
    "sim_errors": "simErrors",
    "replied": "replied",
    "worlds_scored": "worldsScored",
    "replays_cut": "replaysCut",
}
DUOS_DECISIONS_COLUMNS = {
    "seed": "str",
    "at": "int64",
    "seat": "str",
    "sent": "str",
    "pass_card": "str",
    "decided": "str",
    "reason": "str",
    "fallback": "bool",
    "sim_panics": "int64",
    "pool_panic": "bool",
    "pass_panic": "bool",
    **{column: "Int64" for column in DUOS_STATS_COLUMNS},
    "stopped_by": "str",
    "score": "float64",
    "body": "object",
    "action": "object",
}


@dataclass(frozen=True)
class DuosGate:
    """The Duos gate's games and its AI team's decisions (R6382000). `seed` joins `decisions` to `games`."""

    games: pd.DataFrame
    decisions: pd.DataFrame


def _duos_game_row(line: dict) -> dict:
    # `firstSimPanic` is null for a game with no caught search panic (and tolerated missing).
    panic = line.get("firstSimPanic") or {}
    # `firstPoolPanic` likewise for a game with no caught pool-loss panic (tolerated missing on old lines).
    pool_panic = line.get("firstPoolPanic") or {}
    # `firstPassPanic` likewise for a game with no caught pass panic (tolerated missing on old lines).
    pass_panic = line.get("firstPassPanic") or {}
    # `firstThrown` is absent or null for a game no thrown error stopped (#7853).
    thrown = line.get("firstThrown") or {}
    return {
        "seed": line["seed"],
        "opponent": line["opponent"],
        "subject": line["subject"],
        "won": line["won"],
        "drawn": line["drawn"],
        "reason": line["reason"] or "",
        "actions": line["actions"],
        "rejected": line["rejected"],
        "ai_rejected": line["aiRejected"],
        "fallbacks": line["fallbacks"],
        "sim_panics": line["simPanics"],
        "decisions_cut": line.get("decisionsCut", 0),
        "first_panic_seat": panic.get("seat") or "",
        "first_panic_message": panic.get("message") or "",
        "first_pool_panic_seat": pool_panic.get("seat") or "",
        "first_pool_panic_message": pool_panic.get("message") or "",
        "pool_panics": line.get("poolPanics", 0),
        "first_pass_panic_seat": pass_panic.get("seat") or "",
        "first_pass_panic_message": pass_panic.get("message") or "",
        "pass_panics": line.get("passPanics", 0),
        "replay_errors": line.get("replayErrors", 0),
        # A game a thrown error stopped reads 1, as the 1v1 loader's `thrown` does.
        "thrown": int(bool(thrown)),
        "first_thrown_seat": thrown.get("seat") or "",
        "first_thrown_message": thrown.get("message") or "",
        # R6654000's timing, null on a game with no timed decision and absent on a line that predates it.
        "slowest_decision_ms": line.get("slowestDecisionMs"),
        "slowest_decision_at": line.get("slowestDecisionAt"),
        "slowest_decision_ordinal": line.get("slowestDecisionOrdinal"),
    }


def _duos_decision_row(seed: str, row: dict) -> dict:
    body = row["body"]
    action = row["action"]
    stats = row["stats"] or {}
    score = stats.get("score")
    duel = body.get("body") if body["kind"] == "duel" else None
    return {
        "seed": seed,
        "at": row["at"],
        "seat": row["seat"],
        # A duel action by its `type`, else the Duos body's `kind` (`pass`, `concede`).
        "sent": duel["type"] if duel is not None else body["kind"],
        "pass_card": body.get("instanceId", "") if body["kind"] == "pass" else "",
        "decided": action["type"] if action is not None else "",
        "reason": row["reason"] or "",
        "fallback": row["fallback"],
        "sim_panics": row["simPanics"],
        # A line that predates either flag reads false.
        "pool_panic": row.get("poolPanic", False),
        "pass_panic": row.get("passPanic", False),
        **{column: stats.get(name) for column, name in DUOS_STATS_COLUMNS.items()},
        "stopped_by": stats.get("stoppedBy") or "",
        "score": float("nan") if score is None else score,
        "body": body,
        "action": action,
    }


def _with_slowest(rows: list[dict] | None, slowest: dict | None) -> list[dict]:
    """A gate line's kept `rows`, with its `slowest` row added unless its action number is kept (R7219000)."""
    kept = list(rows or [])
    if slowest is not None and all(row["at"] != slowest["at"] for row in kept):
        kept.append(slowest)
    return kept


def load_duos_gate(paths: str | Path | Iterable[str | Path]) -> DuosGate:
    """The Duos gate's game lines (`cargo jackioh gate --duos`'s output, R6382000) as two tables.

    `games` is one row per game: seed, opponent (one of `duos_opponents()`), subject (the AI team, `A` or `B`), won,
    drawn, reason ("" for a game that never ended), actions, rejected, ai_rejected, fallbacks, sim_panics and
    decisions_cut (the AI team's decisions past the cap its line leaves out; 0 for a line that predates it),
    first_panic_seat and first_panic_message (the game's first caught search panic as its `firstSimPanic` writes
    it, for triage only: "" and "" for a game with none), first_pool_panic_seat and first_pool_panic_message
    (the game's first caught pool-loss panic as its `firstPoolPanic` writes it, likewise: "" and "" for a game
    with none or a line that predates it), first_pass_panic_seat and first_pass_panic_message (the game's first
    panic caught in the pass computation, `duos_passes`, as its `firstPassPanic` writes it, likewise),
    pool_panics, pass_panics and replay_errors (0 for a line that predates them; the gate's verdict fails on
    any), thrown, first_thrown_seat and first_thrown_message (1 and the error's seat and message for a game a
    thrown error stopped, as its `firstThrown` writes it, which the verdict fails on; 0, "" and "" for a game
    with none or a line that predates it, #7853), and slowest_decision_ms, slowest_decision_at and slowest_decision_ordinal (R6654000's timing of the
    game's slowest AI-team decision, for triage only: NaN and NA for a game with no timed decision and for a line
    that predates it).
    `decisions` is one row per AI-team decision a line keeps: seed, at (the game's action number), seat, sent
    (the duel action's `type`, else the Duos body's `kind`), pass_card (the passed instance id, else ""),
    decided (the 1v1 decision's action `type`, "" when it answered nothing), reason ("" likewise), fallback,
    sim_panics, pool_panic (whether its pool-loss count panicked; false for a line that predates it), pass_panic
    (whether its pass computation panicked; likewise), the search's nodes, determinizations, lines, sim_errors,
    replied, worlds_scored and replays_cut (NA when the search answered nothing), stopped_by ("" likewise), score
    (NaN likewise), and body and action as the line wrote them. Each line keeps its `decisions` rows and its
    `slowestDecision` row (R7219000: the slowest AI-team decision's row, carried even past the row cap)
    unless its action number is already kept, so the decisions' `fallback`, `sim_panics`, `pool_panic` and
    `pass_panic` sums equal the games' counts. A line may hold the gate's `[gate duos] ` prefix or not; a blank
    line and a report line (`games`, no `seed`) are skipped. A line that is not a game, or a seed an earlier
    line holds, raises a ValueError naming its file and line.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    games: list[dict] = []
    decisions: list[dict] = []
    where: dict[str, str] = {}
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                text = line.strip()
                if text.startswith(DUOS_GATE_PREFIX):
                    text = text.removeprefix(DUOS_GATE_PREFIX).strip()
                if not text:
                    continue
                here = f"{path}: line {number}"
                try:
                    parsed = json.loads(text)
                    if "games" in parsed and "seed" not in parsed:
                        continue
                    game = _duos_game_row(parsed)
                    kept = _with_slowest(parsed.get("decisions"), parsed.get("slowestDecision"))
                    rows = [
                        _duos_decision_row(game["seed"], row) for row in sorted(kept, key=lambda row: row["at"])
                    ]
                except (AttributeError, KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a Duos gate game ({error!r})") from error
                seed = game["seed"]
                if seed in where:
                    raise ValueError(f"{here}: game {seed} is also at {where[seed]}")
                where[seed] = here
                games.append(game)
                decisions.extend(rows)
    return DuosGate(
        games=_table(games, DUOS_GAMES_COLUMNS),
        decisions=_table(decisions, DUOS_DECISIONS_COLUMNS),
    )


DUOS_FLOORS_SOURCE_PATH = AI_CONFIG_PATH


@functools.cache
def duos_win_floors(
    path: str | Path = DUOS_FLOORS_SOURCE_PATH, duos_path: str | Path = DUOS_SOURCE_PATH
) -> dict[str, float]:
    """The Duos gate's win floors by opponent, read off `config.rs` and keyed by `duos_opponents`.

    A matchup passes the floor when its wins (a draw counts for nothing) are at least the floor's share of its
    games (`DuosGateReport::passes`).
    """
    duos_text = Path(duos_path).read_text(encoding="utf-8")
    win_floor = re.search(r"pub fn win_floor\(self\).*?match self \{(.*?)\n    \}", duos_text, re.DOTALL)
    if win_floor is None:
        raise ValueError(f"{duos_path}: no DuosOpponent win floors")
    pairs = re.findall(r"DuosOpponent::(\w+) => (DUOS_GATE_\w+)", win_floor[1])
    if not pairs:
        raise ValueError(f"{duos_path}: no DuosOpponent win floors")
    display = re.search(r"impl std::fmt::Display for DuosOpponent \{(.*?)\n\}", duos_text, re.DOTALL)
    if display is None:
        raise ValueError(f"{duos_path}: no DuosOpponent opponents")
    literals = dict(re.findall(r'DuosOpponent::(\w+) => "([^"]+)"', display[1]))
    text = Path(path).read_text(encoding="utf-8")
    floors = {}
    for variant, name in pairs:
        opponent = literals.get(variant)
        if opponent is None:
            raise ValueError(f"{duos_path}: no DuosOpponent opponents")
        if opponent not in duos_opponents(duos_path):
            raise ValueError(f"{duos_path}: no DuosOpponent opponents")
        found = re.search(rf"^pub const {name}: f64 = (\d+(?:\.\d+)?);", text, re.MULTILINE)
        if found is None:
            raise ValueError(f"{path}: no {name}")
        floors[opponent] = float(found[1])
    return floors


# What `cargo jackioh gate` writes before each 1v1 game line; the matchup's slowest and report lines share
# the `[gate <matchup> ...]` shape with another word where `game` is.
_GATE_GAME_PREFIX = re.compile(r"^\[gate (?P<matchup>[^\]]+) game\]")

GATE_GAMES_COLUMNS = {
    "seed": "str",
    "matchup": "str",
    "subject_seat": "str",
    "won": "bool",
    "decisions": "int64",
    "fallbacks": "int64",
    "sim_panics": "int64",
    "decision_rows_cut": "int64",
    "replay_hash": "str",
    "replay_errors": "int64",
    "rejected": "int64",
    "thrown": "int64",
    "first_rejected_seat": "str",
    "first_rejected_action": "str",
    "first_rejected_error": "str",
    "first_panic_seat": "str",
    "first_panic_message": "str",
    "first_thrown_seat": "str",
    "first_thrown_message": "str",
    "drawn": "bool",
    "reason": "str",
    "actions": "int64",
    "slowest_decision_ms": "float64",
    "slowest_decision_at": "Int64",
    "slowest_decision_ordinal": "Int64",
}
# The 1v1 search's stats (`SearchStats`), NA on a row whose decision the search never answered.
GATE_STATS_COLUMNS = {
    "nodes": "nodes",
    "determinizations": "determinizations",
    "lines": "lines",
    "sim_errors": "simErrors",
    "replied": "replied",
    "worlds_scored": "worldsScored",
    "replays_cut": "replaysCut",
}
GATE_DECISIONS_COLUMNS = {
    "seed": "str",
    "at": "int64",
    "seat": "str",
    "decided": "str",
    "reason": "str",
    "fallback": "bool",
    "sim_panics": "int64",
    **{column: "Int64" for column in GATE_STATS_COLUMNS},
    "stopped_by": "str",
    "score": "float64",
    "action": "object",
}


@dataclass(frozen=True)
class OneVOneGate:
    """The 1v1 gate's games and their kept subject decisions (R7024000). `seed` joins `decisions` to `games`."""

    games: pd.DataFrame
    decisions: pd.DataFrame


def _gate_seed_matchup(seed: str) -> str:
    """The matchup a 1v1 gate seed names (`gate:v3:<matchup>:<n>`, `gate.rs`'s `gate_seed`)."""
    parts = seed.split(":")
    matchup = ":".join(parts[2:-1]) if len(parts) >= 3 else ""
    if not matchup:
        raise ValueError(f"seed {seed!r} names no matchup")
    return matchup


def _gate_game_row(matchup: str, line: dict) -> dict:
    # `firstRejected` is null for a game with no refused action (and tolerated missing).
    rejected = line.get("firstRejected") or {}
    rejected_action = rejected.get("action") or {}
    # `firstSimPanic` is null for a game with no caught search panic (and tolerated missing).
    panic = line.get("firstSimPanic") or {}
    # `firstThrown` is null for a game that threw nothing (and tolerated missing).
    thrown = line.get("firstThrown") or {}
    return {
        "seed": line["seed"],
        "matchup": matchup,
        "subject_seat": line["subjectSeat"],
        "won": line["won"],
        "decisions": line["decisions"],
        "fallbacks": line["fallbacks"],
        "sim_panics": line["simPanics"],
        "decision_rows_cut": line.get("decisionRowsCut", 0),
        "replay_hash": line.get("replayHash", ""),
        "replay_errors": line.get("replayErrors", 0),
        "rejected": line.get("rejected", 0),
        # A game the controller threw in reads 1: `firstThrown` is exactly what the gate fails on.
        "thrown": int(bool(thrown)),
        "first_rejected_seat": rejected.get("seat") or "",
        # The refused 1v1 action's `type`, "" when the line names none.
        "first_rejected_action": rejected_action.get("type") or "",
        "first_rejected_error": rejected.get("error") or "",
        "first_panic_seat": panic.get("seat") or "",
        "first_panic_message": panic.get("message") or "",
        "first_thrown_seat": thrown.get("seat") or "",
        "first_thrown_message": thrown.get("message") or "",
        "drawn": line.get("drawn", False),
        "reason": line.get("reason") or "",
        "actions": line.get("actions", 0),
        # R6654000's timing, null on a game with no timed decision and absent on a line that predates it.
        "slowest_decision_ms": line.get("slowestDecisionMs"),
        "slowest_decision_at": line.get("slowestDecisionAt"),
        "slowest_decision_ordinal": line.get("slowestDecisionOrdinal"),
    }


def _gate_decision_row(seed: str, row: dict) -> dict:
    action = row["action"]
    stats = row["stats"] or {}
    score = stats.get("score")
    return {
        "seed": seed,
        "at": row["at"],
        "seat": row["seat"],
        # The 1v1 action's `type`, "" when the controller answered nothing.
        "decided": action["type"] if action is not None else "",
        "reason": row["reason"] or "",
        "fallback": row["fallback"],
        "sim_panics": row["simPanics"],
        **{column: stats.get(name) for column, name in GATE_STATS_COLUMNS.items()},
        "stopped_by": stats.get("stoppedBy") or "",
        "score": float("nan") if score is None else score,
        "action": action,
    }


def load_1v1_gate(paths: str | Path | Iterable[str | Path]) -> OneVOneGate:
    """The 1v1 gate's game lines (`cargo jackioh gate`'s output, R7024000) as two tables.

    `games` is one row per game: seed, matchup (one of `gate_matchups()`),
    subject_seat (the seat the subject played, one of `game_seats()`), won (a draw counts for nothing, as the
    gate's `check_report_series` judges it), decisions, fallbacks, sim_panics and decision_rows_cut
    (the subject's decisions past the cap its line leaves out; 0 for a line that predates it),
    replay_hash and replay_errors (two of the counts the gate's verdict fails on; "" and 0 for a
    line that predates them), rejected and thrown (the refused actions and the thrown errors the
    gate's verdict fails on; 0 for a line that predates them), first_rejected_seat,
    first_rejected_action and first_rejected_error
    (the game's first refused action as its `firstRejected` writes it, for triage only: "" for a
    game with none or a line that predates it), first_panic_seat and first_panic_message (the
    game's first caught search panic as its `firstSimPanic` writes it, likewise), first_thrown_seat
    and first_thrown_message (the game's first thrown error as its `firstThrown` writes it,
    likewise), drawn, reason ("" for a game that never ended) and actions (False, "" and 0 for a
    line that predates them), and slowest_decision_ms, slowest_decision_at and
    slowest_decision_ordinal (R6654000's timing of the game's slowest subject decision, for triage
    only: NaN and NA for a game with no timed decision and for a line that predates it).
    `decisions` is one row per kept decision: seed (joining it to `games`), at (the game's action
    number), seat, decided (the action's `type`, "" when it answered nothing), reason ("" likewise),
    fallback, sim_panics, the search's nodes, determinizations, lines, sim_errors, replied,
    worlds_scored and replays_cut (NA when the search answered nothing), stopped_by ("" likewise),
    score (NaN likewise), and action as the line wrote it. Each line keeps its `flagged` rows and its
    `slowestDecision` row unless its action number is already kept, so the decisions' `fallback`s and
    `sim_panics` sum to the games' counts. A line may hold its `[gate <matchup> game] ` prefix or not
    (a prefix-less line reads its matchup off its seed); a blank line, a report line and a slowest
    line (keyed by `retimed`) are skipped. A line that is not a game, a seed an earlier line holds, or
    a line naming no matchup raises a ValueError naming its file and line.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    games: list[dict] = []
    decisions: list[dict] = []
    where: dict[str, str] = {}
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, start=1):
                text = line.strip()
                matched = _GATE_GAME_PREFIX.match(text)
                if matched is not None:
                    prefixed = matched.group("matchup")
                    text = text[matched.end():].strip()
                else:
                    prefixed = None
                if not text:
                    continue
                here = f"{path}: line {number}"
                try:
                    parsed = json.loads(text)
                except ValueError:
                    if matched is not None or not text.startswith("[gate "):
                        raise ValueError(f"{here}: not a 1v1 gate game ({text[:80]!r})") from None
                    continue
                try:
                    if not isinstance(parsed, dict):
                        raise ValueError("not an object")
                    if "retimed" in parsed:
                        continue
                    if prefixed is not None:
                        matchup = prefixed
                    else:
                        matchup = _gate_seed_matchup(parsed["seed"])
                    game = _gate_game_row(matchup, parsed)
                    kept = _with_slowest(parsed.get("flagged"), parsed.get("slowestDecision"))
                    rows = [_gate_decision_row(game["seed"], row) for row in kept]
                except (AttributeError, KeyError, TypeError, ValueError) as error:
                    raise ValueError(f"{here}: not a 1v1 gate game ({error!r})") from error
                seed = game["seed"]
                if seed in where:
                    raise ValueError(f"{here}: game {seed} is also at {where[seed]}")
                where[seed] = here
                games.append(game)
                decisions.extend(sorted(rows, key=lambda row: row["at"]))
    return OneVOneGate(
        games=_table(games, GATE_GAMES_COLUMNS),
        decisions=_table(decisions, GATE_DECISIONS_COLUMNS),
    )


# `AI_GATE`'s win-rate shape (`crates/ai/src/gate.rs`), read off the Rust so none is restated.
GATE_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "ai" / "src" / "gate.rs"


@functools.cache
def gate_matchups(path: str | Path = GATE_SOURCE_PATH) -> tuple[str, ...]:
    """Every 1v1 gate matchup (`Matchup::as_str`), read off `gate.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    impl = re.search(r"impl Matchup \{(.*?)\n\}", text, re.DOTALL)
    if impl is None:
        raise ValueError(f"{path}: no Matchup matchups")
    matchups = tuple(re.findall(r'Matchup::\w+ => "([^"]+)"', impl[1]))
    if not matchups:
        raise ValueError(f"{path}: no Matchup matchups")
    return matchups


@functools.cache
def gate_counted_matchup(path: str | Path = GATE_SOURCE_PATH) -> str:
    """The one matchup whose wins count, read off `gate_needed` in `gate.rs` (R10153000)."""
    text = Path(path).read_text(encoding="utf-8")
    needed = re.search(r"fn gate_needed\(.*?Matchup::(\w+)", text, re.DOTALL)
    if needed is None:
        raise ValueError(f"{path}: no gate counted matchup")
    found = re.search(rf'Matchup::{needed[1]} => "([^"]+)"', text)
    if found is None:
        raise ValueError(f"{path}: no gate counted matchup")
    return found[1]


@functools.cache
def gate_uncounted_matchups(path: str | Path = GATE_SOURCE_PATH) -> tuple[str, ...]:
    """Every matchup but the counted one, which counts no wins (R10153000)."""
    counted = gate_counted_matchup(path)
    return tuple(matchup for matchup in gate_matchups(path) if matchup != counted)


# Deliberately literal, not read off the Rust: the engine's `STATS_INTERVAL_Z`, which `wilson_interval`
# reads, is a math constant rather than a game list.
WILSON_Z = 1.96


@functools.cache
def _gate_thresholds(path: str | Path = GATE_SOURCE_PATH) -> tuple[tuple[int, int], float]:
    """`AI_GATE`'s `measured` (wins, games) against greedy and its `false_alarm`, read off `gate.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    measured = re.search(
        r"^\s*measured: MeasuredWins \{\s*wins: (\d+),\s*games: (\d+),?\s*\}", text, re.MULTILINE
    )
    if measured is None:
        raise ValueError(f"{path}: no measured")
    alarm = re.search(r"^\s*false_alarm: (\d+(?:\.\d+)?),", text, re.MULTILINE)
    if alarm is None:
        raise ValueError(f"{path}: no false_alarm")
    return (int(measured[1]), int(measured[2])), float(alarm[1])


def _wilson_low(wins: int, games: int) -> float:
    """The low end of the 95% Wilson interval of `wins` in `games` (the engine's `wilson_interval`)."""
    if games <= 0:
        return 0.0
    share, z2 = wins / games, WILSON_Z * WILSON_Z
    center = share + z2 / (2.0 * games)
    half = WILSON_Z * math.sqrt(share * (1.0 - share) / games + z2 / (4.0 * games * games))
    return max(0.0, (center - half) / (1.0 + z2 / games))


def _binomial_tail(games: int, rate: float, wins: int) -> float:
    """P(X >= `wins`) for X ~ Binomial(`games`, `rate`), summed exactly over the distribution.

    The `gate.rs` `binomial_tail` distribution loop, in Python floats: one trial at a time, so no
    `math.comb` overflows at screen sizes (a 2000-game tail answers instead of raising).
    """
    if wins <= 0:
        return 1.0
    if wins > games:
        return 0.0
    dist = [1.0]
    for _ in range(games):
        following = [0.0] * (len(dist) + 1)
        for made, chance in enumerate(dist):
            following[made] += chance * (1.0 - rate)
            following[made + 1] += chance * rate
        dist = following
    return math.fsum(dist[wins:])


def gate_needed(matchup: str, games: int, path: str | Path = GATE_SOURCE_PATH) -> int | None:
    """The wins the 1v1 gate needs of `games` games of `matchup` (`gate_needed` in `gate.rs`, SPEC §9.9).

    None for every matchup but the counted one (`gate_uncounted_matchups`), which counts no wins
    (R10153000).

    Read off the Rust's `measured` and `false_alarm`: the most wins an AI at the low end of its
    measurement's 95% Wilson interval reaches in 1 - `false_alarm` of runs of that size (R8719000).
    A draw counts for nothing, so a matchup passes when its wins reach this count.
    """
    measured, false_alarm = _gate_thresholds(path)
    counted = gate_counted_matchup(path)
    if matchup != counted:
        if matchup in gate_uncounted_matchups(path):
            return None
        raise ValueError(f"unknown matchup {matchup!r}: expected one of {sorted(gate_matchups(path))}")
    rate = _wilson_low(*measured)
    needed = 0
    while needed < games and _binomial_tail(games, rate, needed + 1) >= 1.0 - false_alarm:
        needed += 1
    return needed


# The pile kinds a Jlards report's `purchases` names (`kind_name` in `jlards_sim.rs`), read off the
# Rust so none is restated: a side's mean buys, by kind. A report naming another kind is refused,
# so `--json` shape drift fails loudly.
JLARDS_KINDS_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "tools" / "src" / "jlards_sim.rs"


@functools.cache
def jlards_purchase_kinds(path: str | Path = JLARDS_KINDS_SOURCE_PATH) -> tuple[str, ...]:
    """The pile kinds a Jlards report's `purchases` names, read off `kind_name` in `jlards_sim.rs`."""
    text = Path(path).read_text(encoding="utf-8")
    block = re.search(r"fn kind_name\(.*?match kind \{(.*?)\n\}", text, re.DOTALL)
    if block is None:
        raise ValueError(f"{path}: no kind_name")
    kinds = tuple(re.findall(r'PileKind::\w+ => "([^"]+)"', block[1]))
    if not kinds:
        raise ValueError(f"{path}: no kind_name")
    return kinds


JLARDS_GAMES_BASE_COLUMNS = {
    "file": "str",
    "game": "int64",
    "seed": "str",
    "a_seat": "str",
    "winner": "str",
    "reason": "str",
    "actions": "int64",
    "score": "float64",
    "a_won": "float64",
    "a_of": "float64",
    "draws": "int64",
    "turns_each": "float64",
    "final_valor": "float64",
    "nodes": "float64",
    "most_nodes": "int64",
    "decisions": "int64",
    "faults": "int64",
    # R10836000: the game's slowest AI decision (milliseconds, seat, action number; NaN/NA/""
    # when it timed none) and the report's slowest seed and mean over every timed decision.
    "slowest_decision_ms": "float64",
    "slowest_decision_seat": "str",
    "slowest_decision_at": "Int64",
    "slowest_decision_seed": "str",
    "mean_decision_ms": "float64",
}


def _jlards_games_columns() -> dict[str, str]:
    """The games table's columns: the base columns plus one `purchases_<kind>` per parsed kind, in order."""
    columns = dict(JLARDS_GAMES_BASE_COLUMNS)
    for kind in jlards_purchase_kinds():
        columns[f"purchases_{kind}"] = "float64"
    return columns
JLARDS_CARDS_COLUMNS = {
    "file": "str",
    "id": "str",
    "name": "str",
    "kind": "str",
    "offered": "int64",
    "bought": "int64",
    "radiant": "int64",
    "bought_by_won": "float64",
    "bought_by_of": "float64",
    "in_winners": "float64",
    "alone_won": "float64",
    "alone_of": "float64",
    "first_turn": "float64",
    "played": "float64",
}
JLARDS_DECISIONS_COLUMNS = {
    "file": "str",
    "game": "int64",
    "seed": "str",
    # R10836000: the decision's index within its game, which is the action number `at` its game
    # row names (`m{at}` is the nonce of the action it led to): the runner numbers each decision by
    # the actions accepted before it.
    "at": "int64",
    "policy": "str",
    "seat": "str",
    "turn": "int64",
    "type": "str",
    "pile": "str",
    "radiant": "bool",
    "reason": "str",
    "nodes": "int64",
    "determinizations": "int64",
    "fallback": "bool",
    "sim_panics": "int64",
    "action": "object",
}


@dataclass(frozen=True)
class JlardsScreen:
    """A Jlards screen side's games, shop cards and decisions (training/improve.md's Jlards screen, R4319000).

    `games` is one row per `gameRows` entry of the side's files, joined to its file's report figures;
    `cards` is one row per report card row. `file` joins a card row to its file's games.
    `decisions` is one row per decision of either policy (R10634000), joined to `games` on `seed`.
    """

    games: pd.DataFrame
    cards: pd.DataFrame
    decisions: pd.DataFrame


def _jlards_number(report: dict, shown: str, name: str) -> float:
    """A report-level number, refused when it is missing or not one (a bool is not a number)."""
    value = report.get(name)
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f"{shown} holds no `{name}`: rerun jlards-sim with --json")
    return float(value)


def _jlards_count(report: dict, shown: str, name: str) -> int:
    """A report-level whole count, refused when it is missing or not one."""
    value = report.get(name)
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError(f"{shown} holds no `{name}`: rerun jlards-sim with --json")
    return value


def _jlards_share(report: dict, shown: str, name: str) -> tuple[float, float]:
    """A report-level share (`a`, `boughtBy`, `alone`) as its won and of, refused when either is missing."""
    share = report.get(name)
    if not isinstance(share, dict):
        raise ValueError(f"{shown} holds no `{name}`: rerun jlards-sim with --json")
    return (_jlards_number(share, shown, "won"), _jlards_number(share, shown, "of"))


def _jlards_report_figures(report: dict, shown: str) -> dict:
    """The report-level figures each of the file's game rows carries, with buys pivoted by pile kind."""
    a_won, a_of = _jlards_share(report, shown, "a")
    purchases = report.get("purchases")
    if not isinstance(purchases, dict):
        raise ValueError(f"{shown} holds no `purchases`: rerun jlards-sim with --json")
    for kind in purchases:
        if kind not in jlards_purchase_kinds():
            raise ValueError(f"{shown} holds purchases of an unknown kind {kind!r}")
    # R10836000: the report's slowest and mean decision times. A missing field refuses with the
    # `--json` rerun, as the other report figures do; a null one is no timed decision (NaN/""), never 0.
    if "slowestDecisionMs" not in report:
        raise ValueError(f"{shown} holds no `slowestDecisionMs`: rerun jlards-sim with --json")
    slowest_ms = report["slowestDecisionMs"]
    if slowest_ms is not None and (
        isinstance(slowest_ms, bool) or not isinstance(slowest_ms, (int, float))
    ):
        raise ValueError(f"{shown} holds no `slowestDecisionMs`: rerun jlards-sim with --json")
    if "slowestDecisionSeed" not in report:
        raise ValueError(f"{shown} holds no `slowestDecisionSeed`: rerun jlards-sim with --json")
    slowest_seed = report["slowestDecisionSeed"]
    if slowest_seed is not None and not isinstance(slowest_seed, str):
        raise ValueError(f"{shown} holds no `slowestDecisionSeed`: rerun jlards-sim with --json")
    if "meanDecisionMs" not in report:
        raise ValueError(f"{shown} holds no `meanDecisionMs`: rerun jlards-sim with --json")
    mean_ms = report["meanDecisionMs"]
    if mean_ms is not None and (
        isinstance(mean_ms, bool) or not isinstance(mean_ms, (int, float))
    ):
        raise ValueError(f"{shown} holds no `meanDecisionMs`: rerun jlards-sim with --json")
    figures = {
        "a_won": a_won,
        "a_of": a_of,
        "draws": _jlards_count(report, shown, "draws"),
        "turns_each": _jlards_number(report, shown, "turnsEach"),
        "final_valor": _jlards_number(report, shown, "finalValor"),
        "nodes": _jlards_number(report, shown, "nodes"),
        "most_nodes": _jlards_count(report, shown, "mostNodes"),
        "decisions": _jlards_count(report, shown, "decisions"),
        "faults": _jlards_count(report, shown, "faults"),
        # The report's own slowest stays off the rows: the slowest game row is read as the slowest.
        "slowest_decision_seed": slowest_seed or "",
        "mean_decision_ms": float("nan") if mean_ms is None else float(mean_ms),
    }
    for kind in jlards_purchase_kinds():
        value = purchases.get(kind, 0.0)
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise ValueError(f"{shown} holds no `purchases.{kind}`: rerun jlards-sim with --json")
        figures[f"purchases_{kind}"] = float(value)
    return figures


def _jlards_game_row(row: dict, here: str) -> dict:
    """One `gameRows` entry as a row, scoring policy `a` as `jlards-compare` does: its win 1, a draw
    0.5, anything else 0 (`unfinished` scores 0, like a thrown Duos game)."""
    if not isinstance(row, dict):
        raise ValueError(f"{here}: not a Jlards game ({row!r})")
    game = row.get("game")
    if isinstance(game, bool) or not isinstance(game, int):
        raise ValueError(f"{here} has no `game`")
    seed = row.get("seed")
    if not isinstance(seed, str):
        raise ValueError(f"{here} has no `seed`")
    seat = row.get("aSeat", row.get("a_seat"))
    if not isinstance(seat, str):
        raise ValueError(f"{here} has no `aSeat`")
    winner = row.get("winner")
    if not isinstance(winner, str):
        raise ValueError(f"{here} has no `winner`")
    reason = row.get("reason")
    if not isinstance(reason, str):
        raise ValueError(f"{here} has no `reason`")
    actions = row.get("actions")
    if isinstance(actions, bool) or not isinstance(actions, int) or actions < 0:
        raise ValueError(f"{here} has no `actions`")
    # R10836000: the game's slowest AI decision. A missing field refuses, as the other game fields
    # do; a null one is no timed decision (NaN/NA/""), never 0.
    if "slowestDecisionMs" not in row:
        raise ValueError(f"{here} has no `slowestDecisionMs`")
    slowest_ms = row["slowestDecisionMs"]
    if slowest_ms is not None and (
        isinstance(slowest_ms, bool) or not isinstance(slowest_ms, (int, float))
    ):
        raise ValueError(f"{here} has no `slowestDecisionMs`")
    if "slowestDecisionSeat" not in row:
        raise ValueError(f"{here} has no `slowestDecisionSeat`")
    slowest_seat = row["slowestDecisionSeat"]
    if slowest_seat is not None and not isinstance(slowest_seat, str):
        raise ValueError(f"{here} has no `slowestDecisionSeat`")
    if "slowestDecisionAt" not in row:
        raise ValueError(f"{here} has no `slowestDecisionAt`")
    slowest_at = row["slowestDecisionAt"]
    if slowest_at is not None and (
        isinstance(slowest_at, bool) or not isinstance(slowest_at, int) or slowest_at < 0
    ):
        raise ValueError(f"{here} has no `slowestDecisionAt`")
    return {
        "game": game,
        "seed": seed,
        "a_seat": seat,
        "winner": winner,
        "reason": reason,
        "actions": actions,
        "score": 1.0 if winner == seat else (0.5 if winner == "draw" else 0.0),
        "slowest_decision_ms": float("nan") if slowest_ms is None else float(slowest_ms),
        "slowest_decision_seat": slowest_seat or "",
        "slowest_decision_at": slowest_at,
    }


def _jlards_decision_row(row: dict, a_seat: str, at: int, here: str) -> dict:
    """One entry of a game row's `decisions` (R10634000), under the policy that made it.

    `at` is the decision's index within its game: the action number the runner made it at, which the
    game row's slowest fields (R10836000) name.
    """
    if not isinstance(row, dict):
        raise ValueError(f"{here}: not a Jlards decision ({row!r})")
    if row.get("seat") not in game_seats():
        raise ValueError(f"{here} has no `seat`")
    for name in ("turn", "nodes", "determinizations", "simPanics"):
        value = row.get(name)
        if isinstance(value, bool) or not isinstance(value, int) or value < 0:
            raise ValueError(f"{here} has no `{name}`")
    if not isinstance(row.get("fallback"), bool):
        raise ValueError(f"{here} has no `fallback`")
    # Null is an answer (none given, no reason); a missing field is not.
    if "reason" not in row or not isinstance(row["reason"], (str, type(None))):
        raise ValueError(f"{here} has no `reason`")
    action = row.get("action")
    if "action" not in row or not (action is None or isinstance(action, dict) and isinstance(action.get("type"), str)):
        raise ValueError(f"{here} has no `action`")
    kind = action["type"] if action is not None else ""
    pile = action.get("pile") if kind == "buy" else ""
    if not isinstance(pile, str):
        raise ValueError(f"{here} buys from no `pile`")
    return {
        "at": at,
        "policy": "a" if row["seat"] == a_seat else "b",
        "seat": row["seat"],
        "turn": row["turn"],
        "type": kind,
        "pile": pile,
        "radiant": kind == "buy" and action.get("radiant") is True,
        "reason": row["reason"] or "",
        "nodes": row["nodes"],
        "determinizations": row["determinizations"],
        "fallback": row["fallback"],
        "sim_panics": row["simPanics"],
        "action": action,
    }


def _jlards_card_row(card: dict, here: str) -> dict:
    """One report `cards` entry as a row, with its buyer shares split into won and of."""
    if not isinstance(card, dict):
        raise ValueError(f"{here}: not a Jlards card ({card!r})")
    for name in ("id", "name", "kind"):
        if not isinstance(card.get(name), str):
            raise ValueError(f"{here} has no `{name}`")
    if card["kind"] not in jlards_purchase_kinds():
        raise ValueError(f"{here} holds an unknown kind {card['kind']!r}")
    for name in ("offered", "bought", "radiant"):
        value = card.get(name)
        if isinstance(value, bool) or not isinstance(value, int) or value < 0:
            raise ValueError(f"{here} has no `{name}`")
    bought_by = card.get("boughtBy", card.get("bought_by"))
    alone = card.get("alone")
    for name, share in (("boughtBy", bought_by), ("alone", alone)):
        if not isinstance(share, dict):
            raise ValueError(f"{here} has no `{name}`")
        for key in ("won", "of"):
            value = share.get(key)
            if isinstance(value, bool) or not isinstance(value, (int, float)):
                raise ValueError(f"{here} has no `{name}.{key}`")
    for name in ("inWinners", "firstTurn", "played"):
        value = card.get(name)
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise ValueError(f"{here} has no `{name}`")
    return {
        "id": card["id"],
        "name": card["name"],
        "kind": card["kind"],
        "offered": card["offered"],
        "bought": card["bought"],
        "radiant": card["radiant"],
        "bought_by_won": float(bought_by["won"]),
        "bought_by_of": float(bought_by["of"]),
        "in_winners": float(card["inWinners"]),
        "alone_won": float(alone["won"]),
        "alone_of": float(alone["of"]),
        "first_turn": float(card["firstTurn"]),
        "played": float(card["played"]),
    }


def load_jlards(paths: str | Path | Iterable[str | Path]) -> JlardsScreen:
    """A Jlards screen side's games, shop cards and decisions (`cargo jackioh jlards-sim --json`'s report,
    R4319000).

    `games` is one row per `gameRows` entry (game, seed, `aSeat`, winner, reason, actions), joined to
    its file's report-level figures: policy `a`'s share (`a_won` of `a_of`), draws, turns_each (the
    turns each player took), purchases (`purchases_<kind>`, a side's mean buys by pile kind), final_valor
    (the Valor a side ends on), nodes (a decision's mean nodes), most_nodes, decisions, faults,
    slowest_decision_seed (the report's slowest decision's game) and mean_decision_ms (the mean over
    every timed decision). Each game row also carries its own slowest AI decision (R10836000):
    slowest_decision_ms (milliseconds), slowest_decision_seat and slowest_decision_at (the action
    number it was made at); all three read NaN, NA and "" for a game that timed no AI decision, and a
    row or report missing any of them is refused.
    `score` is the game's score for policy `a`: its win 1, a draw 0.5, anything else 0 (`unfinished`
    scores 0, like a thrown Duos game), as `jlards-compare` scores it. `cards` is one row per report
    card row: id, name, kind, offered (the games its pile was on offer), bought, radiant (the Radiant
    copies among them), bought_by_won of bought_by_of (the sides that bought one, and how they did),
    in_winners (the winners' decks that held one, of the games it was on offer), alone_won of alone_of
    (its buyers' wins where the other side bought none), first_turn (a side's mean own turn of its
    first copy) and played (plays for each copy bought). `file` joins a card row to its file's games.

    `decisions` is one row per decision, in the order made (R10634000): game, seed, at (its index
    within the game, the action number the runner made it at, which the slowest fields name),
    policy (`a` or `b`), seat,
    turn (the game's, which counts both players'), type (the action chosen, refused or not; "" when the policy
    answered nothing), pile (the card id a `buy` names, else "") and radiant (its face), reason ("" for random
    play, an End turn the runner made and a policy that answered nothing), nodes, determinizations, fallback,
    sim_panics and the whole action. A game row from before the rows has none here.

    One call is one side: the screen's before/after runs share seeds by design (training/improve.md),
    so each file is loaded with its own call and paired on `seed`. A blank file reads as no games, as
    a gate file of blank lines does. A file that is not JSON, or holds no `gameRows`, names the
    `--json` rerun; a row or card that cannot be read names its file and its `gameRows` index or card
    index (`<file>: row N`), a decision its place in its row too; and a seed an earlier file holds raises a ValueError naming both.
    """
    if isinstance(paths, (str, Path)):
        paths = [paths]
    games: list[dict] = []
    cards: list[dict] = []
    decisions: list[dict] = []
    where: dict[str, str] = {}
    for path in paths:
        with open(path, encoding="utf-8") as file:
            text = file.read()
        if not text.strip():
            continue
        shown = str(path)
        try:
            report = json.loads(text)
        except ValueError:
            raise ValueError(f"{shown} is not JSON: rerun jlards-sim with --json") from None
        if not isinstance(report, dict):
            raise ValueError(f"{shown} holds no gameRows: rerun jlards-sim with --json")
        rows = report.get("gameRows", report.get("game_rows"))
        if not isinstance(rows, list):
            raise ValueError(f"{shown} holds no gameRows: rerun jlards-sim with --json")
        figures = _jlards_report_figures(report, shown)
        for index, row in enumerate(rows):
            here = f"{shown}: row {index + 1}"
            try:
                game = _jlards_game_row(row, here)
            except ValueError as error:
                if str(error).startswith(here):
                    raise
                raise ValueError(f"{here}: not a Jlards game ({error!r})") from error
            seed = game["seed"]
            if seed in where:
                raise ValueError(f"{here}: game {seed} is also at {where[seed]}")
            where[seed] = here
            games.append({"file": shown, **game, **figures})
            made = row.get("decisions", [])
            if not isinstance(made, list):
                raise ValueError(f"{here} has no `decisions` list")
            joined = {"file": shown, "game": game["game"], "seed": seed}
            for at, decision in enumerate(made):
                decided = _jlards_decision_row(
                    decision, game["a_seat"], at, f"{here}, decision {at + 1}"
                )
                decisions.append({**joined, **decided})
        for index, card in enumerate(report.get("cards", [])):
            here = f"{shown}: card {index + 1}"
            try:
                row = _jlards_card_row(card, here)
            except ValueError as error:
                if str(error).startswith(here):
                    raise
                raise ValueError(f"{here}: not a Jlards card ({error!r})") from error
            cards.append({"file": shown, **row})
    return JlardsScreen(
        games=_table(games, _jlards_games_columns()),
        cards=_table(cards, JLARDS_CARDS_COLUMNS),
        decisions=_table(decisions, JLARDS_DECISIONS_COLUMNS),
    )


# The Jlards screen's decided floor (`SCREEN_MIN_DECIDED` in `crates/tools/src/arena.rs`, R4319000),
# read off the Rust so none is restated.
JLARDS_SCREEN_SOURCE_PATH = Path(__file__).resolve().parents[2] / "crates" / "tools" / "src" / "arena.rs"


@functools.cache
def jlards_screen_min_decided(path: str | Path = JLARDS_SCREEN_SOURCE_PATH) -> int:
    """The decided games a screen needs before it keeps or drops a change (`SCREEN_MIN_DECIDED`)."""
    text = Path(path).read_text(encoding="utf-8")
    found = re.search(r"^pub\(crate\) const SCREEN_MIN_DECIDED: usize = (\d+);", text, re.MULTILINE)
    if found is None:
        raise ValueError(f"{path}: no SCREEN_MIN_DECIDED")
    return int(found[1])


# The server's card-statistics floor (`CARD_STATS_MIN_SAMPLE` in `crates/shared/src/config.rs`,
# where the server takes it from since #3171), read off the Rust so none is restated.
SHARED_CONFIG_SOURCE_PATH = (
    Path(__file__).resolve().parents[2] / "crates" / "shared" / "src" / "config.rs"
)


@functools.cache
def server_min_sample(path: str | Path = SHARED_CONFIG_SOURCE_PATH) -> int:
    """The games a card needs to be ranked (`CARD_STATS_MIN_SAMPLE`), read off `shared`'s config."""
    text = Path(path).read_text(encoding="utf-8")
    found = re.search(r"CARD_STATS_MIN_SAMPLE: i64 = (\d+);", text)
    if found is None:
        raise ValueError(f"{path}: no CARD_STATS_MIN_SAMPLE")
    return int(found[1])


def share_text(won: float, of: float) -> str:
    """Policy a's share with its 95% interval, as `jlards-sim`'s `Share::text` writes it.

    `WILSON_Z` stays a math constant rather than a reader (the engine's `STATS_INTERVAL_Z`), like
    `PILOT_FILTERS`, `BREAKDOWNS` and `WILSON_Z` per #10794/#10805.
    """
    rate = won / of if of else 0.0
    margin = WILSON_Z * math.sqrt(rate * (1.0 - rate) / of) if of else 0.0
    return f"{100.0 * rate:.1f}% ±{100.0 * margin:.1f}"


def paired_interval(edges: Iterable[float]) -> tuple[float, float, float]:
    """The paired games' mean edge with its 95% interval, as `arena::paired_interval` computes it.

    `WILSON_Z` stands in for the screen's `STATS_INTERVAL_Z`, a math constant rather than a game
    list. Fewer than two edges have no spread, so their interval is all of [-1, 1].
    """
    edges = list(edges)
    if not edges:
        return (0.0, -1.0, 1.0)
    mean = sum(edges) / len(edges)
    if len(edges) < 2:
        return (mean, -1.0, 1.0)
    variance = sum((edge - mean) ** 2 for edge in edges) / (len(edges) - 1.0)
    half = WILSON_Z * math.sqrt(variance / len(edges))
    return (mean, max(-1.0, mean - half), min(1.0, mean + half))


def signed(share: float) -> str:
    """An edge share with its sign, as `jlards-compare`'s `signed` writes it."""
    return f"{share:+.3f}"


def _one_of(name: str, value: str | None, allowed: tuple[str, ...]) -> None:
    if value is not None and value not in allowed:
        raise ValueError(f"{name} must be one of {', '.join(allowed)} (got {value!r})")


def card_stats(
    records: Records,
    source: str = "live",
    mode: str | None = None,
    patch: str | None = None,
    pilot: str | None = None,
) -> pd.DataFrame:
    """R377: every card's breakdowns over the records the arguments read, one row per card by catalog id.

    The arguments are `stats-cards`' flags and defaults (R378: live games unless `source` names `dev` or
    `all`; `mode` and `patch` None read every mode and patch; `pilot` None counts every
    seat, "unified", whatever the source, R807000, which amends R1451; `human` or `ai` counts one pilot's
    seats). A game is one deck in one game: a game in which both decks held a card counts once for each,
    and a draw is a game not won. For each breakdown in
    `BREAKDOWNS` the frame has `<breakdown>_games`, `_wins`, `_draws` and `_rate` (wins over games, NaN
    with no games); `played_delta` is the played win rate minus the drawn-but-not-played win rate in
    percentage points, NaN while either has no games; `drawn_delta` is the drawn win rate (played and
    drawn but not played together) minus the never-drawn win rate in percentage points, NaN while
    either has no games. The frame's `attrs` hold `games` (records read with at least one seat counted),
    `decks` (seats counted) and `filter` (the pilot it counted named).
    """
    _one_of("source", source, source_filters())
    _one_of("mode", mode, game_modes())
    if pilot is None:
        pilot = "unified"
    _one_of("pilot", pilot, PILOT_FILTERS)

    games = records.games
    read = games["source"].isin(game_sources() if source == "all" else (source,))
    if mode is not None:
        read &= games["mode"] == mode
    if patch is not None:
        read &= games["patch"] == patch

    seats = records.seats[records.seats["game"].isin(games.loc[read, "id"])]
    if pilot != "unified":
        seats = seats[seats["pilot"] == pilot]

    counted = seats.merge(records.seat_cards, on=["game", "seat"], how="inner")
    counted["win"] = (counted["result"] == "win").astype("int64")
    counted["draw"] = (counted["result"] == "draw").astype("int64")
    in_hand = counted["in_opening"] | counted["drawn"]
    masks = {
        "in_deck": pd.Series(True, index=counted.index),
        "opening_hand": counted["in_opening"],
        "going_first": counted["went_first"],
        "going_second": ~counted["went_first"],
        "played": counted["played"],
        "drawn_not_played": in_hand & ~counted["played"],
        "not_drawn": ~in_hand & ~counted["played"],
    }

    cards = pd.Index(sorted(counted["card"].unique()), name="card", dtype="str")
    stats = pd.DataFrame(index=cards)
    for breakdown in BREAKDOWNS:
        held = counted[masks[breakdown]].groupby("card")
        tally = pd.DataFrame(
            {
                f"{breakdown}_games": held["card"].size(),
                f"{breakdown}_wins": held["win"].sum(),
                f"{breakdown}_draws": held["draw"].sum(),
            }
        ).reindex(cards, fill_value=0)
        tally = tally.astype("int64")
        tally[f"{breakdown}_rate"] = tally[f"{breakdown}_wins"] / tally[f"{breakdown}_games"].where(
            tally[f"{breakdown}_games"] > 0
        )
        stats = stats.join(tally)
    stats["played_delta"] = POINTS * (stats["played_rate"] - stats["drawn_not_played_rate"])
    # R2427000: the drawn win rate (played and drawn but not played together) less the never-drawn one.
    drawn_games = stats["played_games"] + stats["drawn_not_played_games"]
    drawn_rate = (stats["played_wins"] + stats["drawn_not_played_wins"]) / drawn_games.where(drawn_games > 0)
    stats["drawn_delta"] = POINTS * (drawn_rate - stats["not_drawn_rate"])
    stats = stats.reset_index()
    stats.attrs["games"] = int(seats["game"].nunique())
    stats.attrs["decks"] = len(seats)
    stats.attrs["filter"] = {"source": source, "mode": mode, "patch": patch, "pilot": pilot}
    return stats
