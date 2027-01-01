"""The notebooks run, on the committed fixtures, and are committed without their outputs.

A notebook is never the source of a number (R377's arithmetic is the Rust's, and `test_card_stats.py` holds the
loader to it), so what is held here is that each one still runs to the end when the data changes shape: it reads
the fixtures its first cell defaults to, draws its figures, and raises nothing. Each runs again with the minimum
sample lowered, because the fixtures are 80 games and the server's minimum is 20 games per card, which leaves the
comparisons nothing to compare; and the sweep's with a sweep that has flags, which the committed one does not. The
numbers notebook 02 computes that the Rust computes too, a group's first-seat wins and endings and its counted
games, position switches and Radiant upgrades, are held to `cargo jackioh stats report --games` over the same
files (`fixtures/games.report.json`, `fixtures/counts.report.json`).
"""

import json
import math
import re
import shutil
from pathlib import Path

import nbformat
import pytest
from helpers import record, seat, write_records
from jackioh_records import ai_sweep, gate_needed, load_1v1_gate
from nbconvert.preprocessors import ExecutePreprocessor
from test_1v1_gate import game as gate_game
from test_1v1_gate import row as gate_row
from test_1v1_gate import write as gate_write
from test_duos_gate import game, report, row, write
from test_jlards import jlards_buy, jlards_decision, jlards_report, jlards_row, write_report

ANALYSIS = Path(__file__).resolve().parents[1]
NOTEBOOKS = sorted((ANALYSIS / "notebooks").glob("*.ipynb"))
TIMEOUT_SECONDS = 300
LOW_MINIMUM = {"JACKIOH_MIN_SAMPLE": "3"}
INPUTS = ("JACKIOH_RECORDS", "JACKIOH_CATALOG", "JACKIOH_SWEEP", "JACKIOH_DUOS", "JACKIOH_GATE", "JACKIOH_JLARDS", "JACKIOH_REPO", "JACKIOH_PATCH", "JACKIOH_MIN_SAMPLE", "JACKIOH_SOURCE")


def sweep_line(
    card,
    tier,
    flags=(),
    games=8,
    drawn=4,
    affordable=6,
    playable=None,
    plays=3,
    errors=0,
    timeouts=0,
    delta=10.0,
    losing=None,
    unswept=False,
    face="base",
    raw_timeouts=None,
    first_failure=None,
    draw_cast=None,
    uses=None,
    landed_uses=None,
):
    """A pass-1 line; a Radiant one names its face (#4466), a base one writes none, as the sweep does. One with no
    `raw_timeouts` writes no `rawTimeouts`, as a line that predates the field (R977000); one with no `playable`
    or `losing` writes no `playableTurns` or `losingPlays`, as a line from a slice before R2425000; one with no
    `draw_cast`, `uses` or `landed_uses` writes no `drawCastGames`, `uses` or `landedUses`, as a line from a
    slice before R6622000 and R6496000; one with no `first_failure` writes no `firstFailure`, as a line from
    an older slice."""
    line = {
        "defId": card,
        "games": games,
        "drawnGames": drawn,
        "affordableTurns": affordable,
        "plays": plays,
        "errors": errors,
        "timeouts": timeouts,
        "evalDeltaSum": delta * plays,
        "evalDeltaCount": plays,
        "tier": tier,
        "flags": list(flags),
        "unswept": unswept,
    }
    if face != "base":
        line["face"] = face
    if raw_timeouts is not None:
        line["rawTimeouts"] = raw_timeouts
    if playable is not None:
        line["playableTurns"] = playable
    if losing is not None:
        line["losingPlays"] = losing
    if draw_cast is not None:
        line["drawCastGames"] = draw_cast
    if uses is not None:
        line["uses"] = uses
    if landed_uses is not None:
        line["landedUses"] = landed_uses
    if first_failure is not None:
        line["firstFailure"] = first_failure
    return line


def pass2_entry(
    card,
    face="base",
    games=24,
    drawn=18,
    affordable=30,
    playable=30,
    plays=12,
    errors=0,
    timeouts=0,
    delta=2.0,
    losing=0,
    raw_timeouts=None,
    uses=None,
    landed_uses=None,
):
    """One card of a pass-2 line: the forced one first, then the at-risk cards dealt as filler. One with no
    `uses` or `landed_uses` writes neither, as an entry from a slice before R6496000."""
    entry = {
        "defId": card,
        "games": games,
        "drawnGames": drawn,
        "affordableTurns": affordable,
        "playableTurns": playable,
        "plays": plays,
        "errors": errors,
        "timeouts": timeouts,
        "evalDeltaSum": delta * plays,
        "evalDeltaCount": plays,
        "losingPlays": losing,
    }
    if face != "base":
        entry["face"] = face
    if raw_timeouts is not None:
        entry["rawTimeouts"] = raw_timeouts
    if uses is not None:
        entry["uses"] = uses
    if landed_uses is not None:
        entry["landedUses"] = landed_uses
    return entry


def pass2_line(forced, tier, *entries, suspects=(), **fields):
    """A pass-2 line (`sweep --pass2`'s): the card forced, every at-risk card the AI was dealt, and the
    suspect games (`suspects`, one dict per suspect with `defId`, `seed`, `forced`, `errors`, `timeouts`)."""
    line = {"forced": forced, "tier": tier, "games": 24, "cards": list(entries), "suspects": list(suspects)}
    line.update(fields)
    return line


@pytest.fixture
def flagged_sweep(tmp_path):
    """Pass-1 lines with each flag, a card never affordable, a card the catalog lacks, two Radiant lines (one
    flagged where its base line is not, one clean where its base line is flagged) and pass-2 lines: three bans
    (one on the Radiant face, one of a card the AI was also dealt as filler), a card cleared of its ban but still
    watched, a card cleared, a card never affordable and a filler-only card."""
    ban_turns = int(ai_sweep()["ban_affordable_turns"])
    harm_plays = int(ai_sweep()["ban_harm_plays"])
    lines = [
        sweep_line(
            "core-002",
            "easy",
            ["error"],
            errors=1,
            draw_cast=1,
            uses=5,
            landed_uses=2,
            first_failure={"seed": "sweep:easy:core-002:3", "error": {"seat": "p2", "message": "controller ai threw: replay me"}},
        ),
        sweep_line("core-002", "hard", ["timeout"], timeouts=2, raw_timeouts=9),
        sweep_line("core-011", "easy", ["neverPlayed"], affordable=5, plays=0),
        # Twelve slow decisions the re-timer cleared: counted 0, raw 12, and no flag.
        sweep_line("core-011", "hard", raw_timeouts=12),
        sweep_line("classic-020", "easy", ["selfHarm"], plays=5, delta=-60.0),
        sweep_line("classic-020", "hard", ["selfHarm", "timeout"], plays=4, delta=-45.5, timeouts=1),
        sweep_line("classicplus-005", "easy", drawn=0, affordable=0, plays=0, unswept=True),
        sweep_line("classicplus-005", "hard", drawn=0, affordable=0, plays=0, unswept=True),
        sweep_line("gone-001", "easy"),
        sweep_line("core-011", "hard", ["timeout"], timeouts=1, face="radiant"),
        sweep_line("core-002", "easy", face="radiant"),
        pass2_line("core-011", "easy", pass2_entry("core-011", playable=ban_turns, plays=0), pass2_entry("gone-001", games=6)),
        pass2_line(
            "core-011",
            "hard",
            pass2_entry("core-011", face="radiant", errors=1),
            pass2_entry("gone-001", games=6),
            suspects=[
                {
                    "defId": "gone-001",
                    "seed": "sweep2:hard:core-011:radiant:7",
                    "forced": "core-011",
                    "errors": 1,
                    "timeouts": 0,
                }
            ],
            firstFailure={
                "seed": "sweep2:hard:core-011:radiant:7",
                "error": {"seat": "p1", "message": "controller ai threw: canned boom"},
            },
        ),
        pass2_line(
            "classic-020", "hard", pass2_entry("classic-020", plays=harm_plays, delta=-60.0, uses=7, landed_uses=5)
        ),
        pass2_line("core-002", "easy", pass2_entry("core-002", playable=ban_turns, plays=1)),
        pass2_line("core-002", "hard", pass2_entry("core-002", raw_timeouts=5)),
        pass2_line("classicplus-005", "easy", pass2_entry("classicplus-005", affordable=0, playable=0, plays=0)),
    ]
    path = tmp_path / "flagged.jsonl"
    path.write_text("".join(json.dumps(line) + "\n" for line in lines), encoding="utf-8")
    return path


def outputs_of(notebook):
    return [output for cell in notebook.cells if cell.cell_type == "code" for output in cell.outputs]


def run(path, monkeypatch, env=None, then=None):
    """Execute a notebook where it lives, with `env` in the kernel's environment, and `then` as one more cell after
    its last; returns the executed notebook."""
    for name in INPUTS:  # whatever the developer has set for a real run is not what a test reads
        monkeypatch.delenv(name, raising=False)
    for name, value in (env or {}).items():
        monkeypatch.setenv(name, str(value))
    notebook = nbformat.read(path, as_version=4)
    if then is not None:
        notebook.cells.append(nbformat.v4.new_code_cell(then))
    executor = ExecutePreprocessor(timeout=TIMEOUT_SECONDS, kernel_name="python3")
    executor.preprocess(notebook, {"metadata": {"path": str(path.parent)}})
    return notebook


def test_the_three_notebooks_are_there():
    assert [path.name for path in NOTEBOOKS] == [
        "01-card-win-rates.ipynb",
        "02-decks-and-play.ipynb",
        "03-ai-sweep-and-generations.ipynb",
    ]


@pytest.mark.parametrize("path", NOTEBOOKS, ids=lambda path: path.stem)
def test_a_committed_notebook_holds_no_outputs_and_no_execution_counts(path):
    notebook = nbformat.read(path, as_version=4)
    nbformat.validate(notebook)
    code_cells = [cell for cell in notebook.cells if cell.cell_type == "code"]
    assert code_cells, f"{path.name} has no code"
    for number, cell in enumerate(notebook.cells):
        if cell.cell_type != "code":
            continue
        assert not cell.outputs, (
            f"{path.name}: cell {number} holds outputs (jupyter nbconvert --clear-output --inplace)"
        )
        assert cell.execution_count is None, f"{path.name}: cell {number} holds an execution count"


@pytest.mark.parametrize("path", NOTEBOOKS, ids=lambda path: path.stem)
def test_runs_on_the_fixtures_and_draws_its_figures(path, monkeypatch):
    executed = run(path, monkeypatch)
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    assert any(output.output_type == "display_data" and "image/png" in output.data for output in outputs), (
        f"{path.name} drew no figure"
    )


@pytest.mark.parametrize("path", NOTEBOOKS[:2], ids=lambda path: path.stem)
def test_runs_with_the_minimum_sample_lowered_so_that_the_comparisons_have_cards(path, monkeypatch):
    executed = run(path, monkeypatch, LOW_MINIMUM)
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    figures = [output for output in outputs if output.output_type == "display_data" and "image/png" in output.data]
    # The card win rates draw its rankings and both comparisons; the decks and play, its curve, turns and games.
    assert len(figures) >= (5 if path.name.startswith("01") else 4), f"{path.name} drew {len(figures)} figures"


# After the sweep notebook's last cell: the new counters as the notebook's own frames hold them, so a
# loader that dropped them fails here and not only in `test_card_stats.py`.
SWEEP_COUNTERS = """
import json
print("SWEEP_COUNTERS " + json.dumps({
    "flagged": {column: [int(value) for value in flagged[column]] for column in ("draw_cast_games", "uses", "landed_uses")},
    "judged": {column: [int(value) for value in judged[column]] for column in ("uses", "landed_uses")},
}))
"""


def test_the_sweep_notebook_runs_on_a_sweep_with_flags(monkeypatch, flagged_sweep):
    path = NOTEBOOKS[2]
    executed = run(path, monkeypatch, {"JACKIOH_SWEEP": flagged_sweep}, then=SWEEP_COUNTERS)
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    text = "".join(output.text for output in outputs if output.output_type == "stream")
    assert "11 lines: 5 cards at 2 tiers" in text
    assert "6 flagged, 2 unswept" in text
    # Raw timeouts stand beside the counted ones in each table (R977000): the flagged table's and pass 2's headers
    # read `timeouts raw_timeouts`, and the pass-1 table, the cell's value, holds the column. Pass 1's capped games
    # follow them and its winning plays follow the losing ones (R5248000, R390), in both pass-1 tables. The flagged
    # table names the play count beside the mean, so a mean over 1 play reads differently from a mean over 30.
    # Draw-cast games sit beside affordable turns (R6622000) in both pass-1 tables, and the Activate counts sit
    # beside plays (R6496000) in the flagged and judged tables.
    assert re.search(
        r"draw_cast_games\s+playable_turns\s+plays\s+uses\s+landed_uses\s+errors\s+timeouts\s+raw_timeouts\s+capped_games\s+eval_delta_mean\s+eval_delta_count\s+losing_plays\s+winning_plays",
        text,
    )
    # Pass 2's verdict table shows the counts its verdicts rest on, in the loader's frame order: draw-cast games
    # beside affordable turns (R6622000), the Activate counts beside plays (R6496000), errors before the timeouts,
    # capped games beside the raw timeouts (R5248000) and winning plays beside the losing ones.
    assert re.search(
        r"draw_cast_games\s+playable_turns\s+plays\s+uses\s+landed_uses\s+errors\s+timeouts\s+raw_timeouts\s+capped_games\s+eval_delta_mean\s+eval_delta_count\s+losing_plays\s+winning_plays",
        text,
    )
    line = next(line for line in streams(executed).splitlines() if line.startswith("SWEEP_COUNTERS "))
    counters = json.loads(line.removeprefix("SWEEP_COUNTERS "))
    # The flagged table carries the nonzero counters the fixture lines wrote: the first flagged line drew and
    # cast once and fired 5 Activates, 2 on plays made that turn.
    assert counters["flagged"]["draw_cast_games"][0] == 1
    assert counters["flagged"]["uses"][0] == 5
    assert counters["flagged"]["landed_uses"][0] == 2
    # The judged table carries the nonzero Activate counts of its forced entry.
    assert 7 in counters["judged"]["uses"] and 5 in counters["judged"]["landed_uses"]
    assert any(
        "raw_timeouts" in output.data["text/plain"] for output in outputs if output.output_type == "execute_result"
    )
    assert any(
        "capped_games" in output.data["text/plain"] and "winning_plays" in output.data["text/plain"]
        for output in outputs
        if output.output_type == "execute_result"
    )
    assert (
        "Never affordable and never drawn-and-cast as a cast-on-draw card at any swept tier "
        "(R6622000; no evidence either way): Guy Att" in text
    )
    assert "faces: base 9, radiant 2" in text
    assert "Tempo Timmy (hard): flagged on the Radiant face only" in text
    assert "Speciesist (easy): flagged on the base face only" in text
    # The first failing game's seed and message are shown beside pass 2's rows, as display only.
    assert "first_failure_seed" in text
    assert "sweep2:hard:core-011:radiant:7" in text
    assert "controller ai threw: canned boom" in text
    # The pass-1 flagged table names the first failing game of a flagged row too, display only.
    assert "sweep:easy:core-002:3" in text
    assert "controller ai threw: replay me" in text

    # Pass 2, the pass that bans: each state under its own heading, a ban apart from a cleared-but-watched card.
    assert "6 pass-2 rows: 4 at-risk cards at 2 tiers, 144 games dealt, 3 banned, 1 watched, 1 cleared, 1 unswept" in text
    assert "2 more row(s) hold cards dealt only as at-risk filler" in text
    headings = [
        "Banned (pass 2's own numbers raise a ban flag): 3",
        "Cleared of a ban but still watched (pass 2 raises only half-strength flags): 1",
        "Cleared (nothing raised at any strength): 1",
        "Unswept (never affordable and never drawn-and-cast as a cast-on-draw card in pass 2's games, R6622000: no evidence either way): 1",
    ]
    places = [text.index(heading) for heading in headings]
    assert places == sorted(places)
    banned, watched, cleared = (text[places[i] : places[i + 1]] for i in range(3))
    assert "  Tempo Timmy (easy): neverPlayed;" in banned
    assert "  Tempo Timmy (hard, Radiant): error;" in banned
    assert "  Speciesist (easy): neverPlayed;" in watched and "  Speciesist (easy)" not in banned
    assert "  Speciesist (hard):" in cleared
    # Five slow decisions the re-timer cleared: shown beside the 0 counted, and the card stays cleared.
    assert "0 timeouts (5 raw, 0 capped)" in cleared

    # The suspects: one printed line per suspect game, naming the seed the report's suspect line names.
    assert "1 suspect game(s)" in text
    assert (
        "  gone-001 (hard, Radiant): 1 error(s), 0 timeout(s) in sweep2:hard:core-011:radiant:7 "
        "(forced Tempo Timmy)" in text
    )


def test_the_win_rates_notebook_says_what_it_cannot_compare_with_one_patch_and_no_live_games(monkeypatch):
    only_dev = ANALYSIS / "fixtures" / "dev-40.jsonl"
    executed = run(NOTEBOOKS[0], monkeypatch, {"JACKIOH_RECORDS": only_dev, "JACKIOH_SOURCE": "dev"})
    text = "".join(output.text for output in outputs_of(executed) if output.output_type == "stream")
    assert "The records hold no patch before v0.2.5f" in text
    assert "0 live games" in text


@pytest.mark.parametrize("path", NOTEBOOKS[:2], ids=lambda path: path.stem)
def test_the_record_notebooks_run_on_records_with_no_turns_and_cards_the_catalog_lacks(path, monkeypatch, tmp_path):
    games = [
        record(
            "g1", seat(["a", "b"], ["a"], ["b"], ["a"]), seat(["a", "c"], ["c"], ["a"], []), mode="random", source="dev"
        ),
        record("g2", seat(["a", "c"], ["c"], [], ["c"]), seat(["b"], [], ["b"], []), winner="draw", source="dev"),
    ]
    bare = write_records(tmp_path / "bare.jsonl", games)
    executed = run(path, monkeypatch, {"JACKIOH_RECORDS": bare, "JACKIOH_SOURCE": "dev"})
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    text = "".join(output.text for output in outputs if output.output_type == "stream")
    if path.name.startswith("02"):
        assert "No record in these files says which turn a card was played on" in text
    else:
        assert "The records hold no patch before v0.1.1" in text


def test_the_sweep_notebook_runs_on_an_empty_sweep_and_a_repository_with_no_promotions(monkeypatch, tmp_path):
    empty = tmp_path / "empty.jsonl"
    empty.write_text("", encoding="utf-8")
    (tmp_path / "crates" / "ai").mkdir(parents=True)
    zero = {
        "generation": 0,
        "lane": "port",
        "parent": None,
        "vsRandom": "94/100",
        "vsParent": None,
        "date": "2026-10-07",
    }
    (tmp_path / "crates" / "ai" / "generation.json").write_text(json.dumps(zero), encoding="utf-8")
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": empty, "JACKIOH_REPO": tmp_path})
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    text = "".join(output.text for output in outputs if output.output_type == "stream")
    assert "0 lines: 0 cards" in text and "1 generations, 0 to 0" in text
    assert "No pass-2 line in these sweep files" in text
    assert "No suspect game in these sweep files" in text


GENERATION_GATES = """
import json
shown = generations_shown.set_index("generation")
print("GENERATION GATES " + json.dumps({str(g): [str(row["vs_random"]), str(row["vs_parent"])] for g, row in shown.iterrows()}))
"""


def test_the_generations_table_reads_a_dash_for_both_gates_of_a_generation_with_none(monkeypatch, tmp_path):
    """A generation recorded by hand carries neither gate (generation 14 of training/history/hand.jsonl): both
    cells read a dash, not the frame's `<NA>/<NA>`."""
    repo = tmp_path / "repo"
    shutil.copytree(ANALYSIS / "fixtures" / "repo", repo)
    hand = {
        "generation": 14,
        "lane": "hand",
        "parent": "7d2cf69",
        "tree": "420e4a1",
        "vsRandom": None,
        "vsParent": None,
        "shadowBan": 0,
        "parentShadowBan": 0,
        "date": "2026-11-25",
    }
    (repo / "training" / "history" / "hand.jsonl").write_text(json.dumps(hand) + "\n", encoding="utf-8")
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_REPO": repo}, then=GENERATION_GATES)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    line = next(line for line in streams(executed).splitlines() if line.startswith("GENERATION GATES "))
    cells = json.loads(line.removeprefix("GENERATION GATES "))
    assert cells["14"] == ["-", "-"]
    # The other generations keep their scores, so a dash everywhere would not pass.
    assert cells["2"] == ["93/100", "88/100"]
    assert not [cell for pair in cells.values() for cell in pair if "NA" in cell]


# Run after notebook 03's last cell: the pass-2 frame's verdict counts on the committed fixture.
PASS2_ZERO_COLUMNS = """
import json
print("PASS2_ZERO " + json.dumps({
    column: [int(value) for value in pass2[column]]
    for column in ("draw_cast_games", "uses", "landed_uses", "errors", "capped_games", "winning_plays")
}))
"""


def test_the_sweep_notebook_shows_the_pass_2_table_on_the_committed_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch, then=PASS2_ZERO_COLUMNS)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    # Two tiers, each on both faces, for the one at-risk card the fixture replays.
    assert "4 pass-2 rows: 1 at-risk cards at 2 tiers" in streams(executed)
    # The fixture's Radiant core-001 at hard was slow eight times and cleared by the re-timer every time.
    assert "0 timeouts (8 raw, 0 capped)" in streams(executed)
    # The fixture's pass-2 lines carry no suspects, so the notebook says so.
    assert "No suspect game in these sweep files" in streams(executed)
    # The verdict table shows the counts its verdicts rest on, and on the committed fixtures, which predate the
    # draw-cast field (R6622000) and the Activate pair (R6496000), they read 0, as the loader specifies.
    assert "draw_cast_games" in streams(executed)
    assert "landed_uses" in streams(executed)
    line = next(line for line in streams(executed).splitlines() if line.startswith("PASS2_ZERO "))
    frame = json.loads(line.removeprefix("PASS2_ZERO "))
    assert set(frame) == {"draw_cast_games", "uses", "landed_uses", "errors", "capped_games", "winning_plays"}
    assert frame and all(value == 0 for values in frame.values() for value in values)


PLAYS_PER_TURN = """
import json
print("PLAYS_PER_TURN " + json.dumps({card: float(value) for card, value in zip(sweep["card"], sweep["plays_per_turn"])}))
"""


def test_the_sweep_notebooks_pass_1_ranks_by_plays_over_playable_turns(monkeypatch, tmp_path):
    """R2425000: the pass-1 frame's `plays_per_turn` is plays over playable turns, not affordable ones: the
    first line below reads above the second, which it would not over affordable turns (1/30 < 2/30)."""
    path = write_records(
        tmp_path / "playable.jsonl",
        [
            sweep_line("core-002", "easy", affordable=30, playable=6, plays=1),
            sweep_line("core-011", "easy", affordable=30, playable=30, plays=2),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path}, then=PLAYS_PER_TURN)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    line = next(line for line in streams(executed).splitlines() if line.startswith("PLAYS_PER_TURN "))
    ranked = json.loads(line.removeprefix("PLAYS_PER_TURN "))
    assert ranked == {"core-002": pytest.approx(1 / 6), "core-011": pytest.approx(2 / 30)}
    assert ranked["core-002"] > ranked["core-011"]


def test_the_sweep_notebook_names_playable_turns_and_selfKill_not_affordable_turns_or_a_hand_filled_table():
    """R2425000, R186: no cell says `neverPlayed` reads affordable turns or `shadow_ban.rs` is filled by hand;
    the intro names `selfKill`; generations count across every lane."""
    notebook = nbformat.read(NOTEBOOKS[2], as_version=4)
    text = "\n".join("".join(cell["source"]) for cell in notebook.cells)
    lowered = text.lower()
    assert "per affordable turn" not in lowered
    assert "affordable for enough turns" not in lowered
    assert "filled from the cli's report by hand" not in lowered
    assert "both lanes" not in lowered
    intro = "".join(notebook.cells[0]["source"])
    assert "selfKill" in intro
    assert "--write" in intro
    assert "neither" in intro and "tuned by hand" in intro


def test_the_sweep_notebook_says_so_when_a_sweep_has_no_pass_2_line(monkeypatch, tmp_path):
    pass1 = write_records(tmp_path / "pass1.jsonl", [sweep_line("core-002", "easy"), sweep_line("core-002", "hard")])
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": pass1})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "2 lines: 1 cards" in text and "No pass-2 line in these sweep files" in text
    assert "Banned (" not in text


def test_the_sweep_notebook_lists_affordable_but_never_playable_lines(monkeypatch, tmp_path):
    """Zero plays, not unswept, never drawn-and-cast and under the sweep's own `min_affordable_turns` playable
    turns: listed with its counts. A line at the cutoff (flagged `neverPlayed`), one with plays, an unswept one
    and a cast-on-draw line (R6622000: never in hand by design) are not."""
    cutoff = int(ai_sweep()["min_affordable_turns"])
    path = write_records(
        tmp_path / "sweep.jsonl",
        [
            sweep_line("core-002", "easy", games=7, affordable=5, playable=cutoff - 1, plays=0, draw_cast=0),
            sweep_line("core-002", "hard", games=7, affordable=5, playable=cutoff - 1, plays=0, draw_cast=2),
            sweep_line("core-011", "easy", ["neverPlayed"], affordable=5, playable=cutoff, plays=0),
            sweep_line("classic-020", "easy", affordable=5, playable=cutoff - 2, plays=2),
            sweep_line("classicplus-005", "easy", drawn=0, affordable=0, playable=0, plays=0, unswept=True),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    heading = f"Zero plays, not unswept, under {cutoff} playable turns"
    assert heading in text
    header, *after = [line.split() for line in text.split(heading, 1)[1].splitlines()[1:]]
    assert header == ["name", "tier", "face", "games", "affordable_turns", "playable_turns", "draw_cast_games"]
    rows = []
    for fields in after:  # the table ends where the next cell's output begins, with a line that is no row
        if not (fields and all(field.isdigit() for field in fields[-4:]) and fields[-5] in {"base", "radiant"}):
            break
        rows.append(fields)
    assert len(rows) == 1
    assert rows[0][-6:] == ["easy", "base", "7", "5", str(cutoff - 1), "0"]
    assert "none is affordable but never playable" not in text


def test_the_sweep_notebook_says_none_found_for_affordable_but_never_playable(monkeypatch, tmp_path):
    cutoff = int(ai_sweep()["min_affordable_turns"])
    path = write_records(
        tmp_path / "sweep.jsonl",
        [
            sweep_line("core-011", "easy", ["neverPlayed"], affordable=5, playable=cutoff, plays=0),
            sweep_line("core-002", "easy", playable=cutoff - 1, plays=1),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert f"No swept line with zero plays stayed under {cutoff} playable turns" in text
    assert "Zero plays, not unswept" not in text


HELD_LABELS = """
import json
print("HELD_LABELS " + json.dumps({row.card: row.label for row in sweep.itertuples()}))
"""


def test_the_sweep_notebook_marks_held_on_purpose_cards_in_pass_1_triage(monkeypatch, tmp_path):
    """R10405000: a held card at 0 plays is tagged as held on purpose in the pass-1 triage views that rank
    it: the affordable-but-never-playable list marks its row, the figure labels mark it, and the neverPlayed
    prose carries the exception."""
    cutoff = int(ai_sweep()["min_affordable_turns"])
    path = write_records(
        tmp_path / "held.jsonl",
        [
            sweep_line("classic-037", "easy", affordable=5, playable=cutoff - 1, plays=0),
            sweep_line("core-002", "easy", affordable=5, playable=cutoff - 1, plays=0),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path}, then=HELD_LABELS)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    # The affordable-but-never-playable list marks the held row and leaves the unheld one bare.
    heading = f"Zero plays, not unswept, under {cutoff} playable turns"
    assert heading in text
    section = text.split(heading, 1)[1]
    held_row = next(line for line in section.splitlines() if "Last Hurrah" in line)
    assert "(held on purpose)" in held_row
    plain_row = next(line for line in section.splitlines() if "Speciesist" in line)
    assert "(held on purpose)" not in plain_row
    # The plays-per-turn figure labels the held card the same way, and only it.
    line = next(line for line in streams(executed).splitlines() if line.startswith("HELD_LABELS "))
    assert json.loads(line.removeprefix("HELD_LABELS ")) == {
        "classic-037": "Last Hurrah (easy) [held on purpose]",
        "core-002": "Speciesist (easy)",
    }
    # The neverPlayed prose carries the R10405000 exception in each triage view.
    markdown = ["".join(cell.source) for cell in executed.cells if cell.cell_type == "markdown"]
    assert sum(source.count("R10405000") for source in markdown) >= 4
    # The intro lists every flag before it states the exception, which is `neverPlayed`'s alone.
    intro = markdown[0]
    flags = intro[intro.index("A card is flagged") : intro.index("A card the AI holds back on purpose")]
    assert re.findall(r"`(\w+)` \(", flags) == ["error", "timeout", "neverPlayed", "selfHarm", "selfKill"]
    affordable = next(source for source in markdown if source.startswith("### Affordable but never playable"))
    assert "(held on purpose)" in affordable and "R10405000" in affordable


def test_the_sweep_notebook_lists_played_but_never_activated_lines(monkeypatch, tmp_path):
    """R6496000: plays with no landed Activate, and not unswept, are listed with their uses, landed uses and
    evaluation mean, most-played first. A line that landed one, a zero-play line and an unswept line are not."""
    path = write_records(
        tmp_path / "sweep.jsonl",
        [
            sweep_line("core-002", "easy", plays=5, uses=0, landed_uses=0),
            sweep_line("core-011", "easy", plays=4, uses=2, landed_uses=0),
            sweep_line("classic-020", "easy", plays=3, uses=2, landed_uses=2),
            sweep_line("classicplus-005", "easy", affordable=5, playable=1, plays=0, uses=0, landed_uses=0),
            sweep_line("gone-001", "easy", drawn=0, affordable=0, plays=0, unswept=True),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    heading = "Played but never Activated that turn (plays > 0, landed_uses == 0):"
    assert heading in text
    header, *after = [line.split() for line in text.split(heading, 1)[1].splitlines()[1:]]
    assert header == ["name", "tier", "face", "flags", "games", "plays", "uses", "landed_uses", "eval_delta_mean"]
    table, rows = [], []
    for fields in after:  # the table ends where the next cell's output begins, with a line that is no row
        if not (
            fields
            and fields[-6] in {"base", "radiant"}
            and fields[-5].isdigit()
            and all(field.isdigit() for field in fields[-4:-1])
            and fields[-1].replace(".", "", 1).isdigit()
        ):
            break
        table.append(" ".join(fields))
        rows.append(fields)
    assert len(rows) == 2
    # The most-played line comes first, with its zero uses, zero landed uses and evaluation mean beside it; the
    # second fired twice on later turns but landed none.
    assert rows[0][0] == "Speciesist" and rows[0][-4:-1] == ["5", "0", "0"]
    assert float(rows[0][-1]) == pytest.approx(10.0)
    assert "Timmy" in rows[1] and rows[1][-4:-1] == ["4", "2", "0"]
    assert "Punish" not in " ".join(table) and "Guy Att" not in " ".join(table)
    assert "no line is played but never Activated" not in text


def test_the_sweep_notebook_says_none_found_for_played_but_never_activated(monkeypatch, tmp_path):
    """Every played line landed an Activate that turn: the none message prints and no table heading does."""
    path = write_records(
        tmp_path / "sweep.jsonl",
        [
            sweep_line("core-002", "easy", plays=3, uses=2, landed_uses=1),
            sweep_line("core-011", "easy", plays=2, uses=4, landed_uses=2),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_SWEEP": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "no line is played but never Activated" in text
    assert "Played but never Activated" not in text


def streams(executed):
    return "".join(output.text for output in outputs_of(executed) if output.output_type == "stream")


GATE_1V1_FIXTURE = ANALYSIS / "fixtures" / "1v1-gate-small.jsonl"


def test_the_sweep_notebook_triages_the_1v1_gate_on_the_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "1v1 gate:" in text
    gate = load_1v1_gate(GATE_1V1_FIXTURE)
    assert len(gate.games) == 3
    for matchup, rows in gate.games.groupby("matchup"):
        needed = gate_needed(matchup, len(rows))
        needed = "none" if needed is None else needed
        assert f"{matchup}: {int(rows['won'].sum())}/{len(rows)} won (needed {needed})" in text
    assert "matchup" in text and "needed" in text
    timed = gate.games["slowest_decision_ms"].notna().sum()
    assert f"{timed} of {len(gate.games)} games carry a decision time" in text


def failing_1v1_gate(path):
    """One lost 1v1 game with a fallback and replay errors, one clean win, one refused/panicked/thrown loss."""
    fell_back = gate_row(2, reason="fallback", fallback=True)
    slow = gate_row(9)
    lines = [
        "[gate ai-vs-random game] "
        + json.dumps(
            gate_game(
                "gate:v3:ai-vs-random:1",
                [fell_back],
                slow,
                won=False,
                replayErrors=2,
                actions=40,
                slowestDecisionOrdinal=0,
            )
        ),
        "[gate ai-vs-random game] "
        + json.dumps(gate_game("gate:v3:ai-vs-random:2", [], gate_row(4), actions=37, slowestDecisionOrdinal=1)),
        json.dumps(
            gate_game(
                "gate:v3:ai-vs-greedy:1",
                [gate_row(5, sim_panics=1)],
                gate_row(6),
                won=False,
                rejected=1,
                firstRejected={"seat": "p2", "action": {"type": "play"}, "error": "illegal play: no mana"},
                firstSimPanic={"seat": "p1", "message": "index out of bounds: the len is 3"},
                firstThrown={"seat": "p2", "message": "controller ai threw: canned boom"},
                drawn=True,
                reason="turn-cap",
                actions=42,
                slowestDecisionOrdinal=1,
            )
        ),
    ]
    return gate_write(path, lines)


def test_the_sweep_notebook_shows_a_failing_1v1_gate(monkeypatch, tmp_path):
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": failing_1v1_gate(tmp_path / "gate.jsonl")})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "ai-vs-random: 1/2 won (needed none), FAILS: 1 fallbacks; 2 replay errors" in text
    assert "ai-vs-greedy: 0/1 won (needed 0), FAILS: 1 rejected; 1 sim panics; 1 thrown" in text
    assert (
        "gate:v3:ai-vs-random:1 (ai-vs-random, subject p1): not won after 40 actions; 1 fallbacks, 2 replay errors"
        in text
    )
    assert "    action 2 by p1: decided endTurn, 0 panic(s)" in text
    assert (
        "gate:v3:ai-vs-greedy:1 (ai-vs-greedy, subject p1): drawn after 42 actions, reason turn-cap; "
        "1 rejected, 1 sim panics, 1 thrown" in text
    )
    assert "3 of 3 games carry a decision time; the slowest 3:" in text
    assert "gate:v3:ai-vs-random:1" in text and "slowest_decision_ms" in text


def test_the_sweep_notebook_counts_wins_for_greedy_alone(monkeypatch, tmp_path):
    """R10153000: four lost games miss greedy's count, and miss none where no win counts."""
    lines = [
        f"[gate {matchup} game] " + json.dumps(gate_game(f"gate:v3:{matchup}:{n}", [], gate_row(4), won=False))
        for matchup in ("ai-vs-greedy", "hard-vs-easy")
        for n in range(1, 5)
    ]
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": gate_write(tmp_path / "gate.jsonl", lines)})
    text = streams(executed)
    assert "ai-vs-greedy: 0/4 won (needed 2), FAILS: won 0, short of the 2 needed" in text
    assert "hard-vs-easy: 0/4 won (needed none), passes" in text


def test_the_sweep_notebook_names_a_refusal_panic_and_thrown_error_for_a_bad_1v1_game(monkeypatch, tmp_path):
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": failing_1v1_gate(tmp_path / "gate.jsonl")})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "ai-vs-greedy: 0/1 won (needed 0), FAILS: 1 rejected; 1 sim panics; 1 thrown" in text
    assert (
        "gate:v3:ai-vs-greedy:1 (ai-vs-greedy, subject p1): drawn after 42 actions, reason turn-cap; "
        "1 rejected, 1 sim panics, 1 thrown" in text
    )
    assert "    refused (p2): play: illegal play: no mana" in text
    assert "    first panic (p1): index out of bounds: the len is 3" in text
    assert "    thrown (p2): controller ai threw: canned boom" in text
    table = text[text.index("3 of 3 games carry a decision time") :].splitlines()
    assert "slowest_decision_ordinal" in table[1]
    greedy = next(line for line in table[2:] if "gate:v3:ai-vs-greedy:1" in line)
    assert greedy.split()[-2:] == ["1", "False"]


def test_the_sweep_notebook_fails_a_won_1v1_game_with_only_a_thrown_error(monkeypatch, tmp_path):
    """A won game carrying only `firstThrown` fails its matchup, naming the thrown count."""
    path = gate_write(
        tmp_path / "gate.jsonl",
        [
            "[gate ai-vs-random game] "
            + json.dumps(
                gate_game(
                    "gate:v3:ai-vs-random:1",
                    [],
                    gate_row(4),
                    firstThrown={"seat": "p1", "message": "controller ai threw: canned boom"},
                )
            ),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "ai-vs-random: 1/1 won (needed none), FAILS: 1 thrown" in text
    assert "gate:v3:ai-vs-random:1 (ai-vs-random, subject p1): won after 0 actions; 1 thrown" in text
    assert "    thrown (p1): controller ai threw: canned boom" in text
    assert not any("ai-vs-random" in line and "passes" in line for line in text.splitlines())


@pytest.mark.parametrize("path", NOTEBOOKS[:2], ids=lambda path: path.stem)
def test_the_record_notebooks_read_live_games_unless_asked_for_more(path, monkeypatch):
    """R378: live data is the default and development data is never mixed in unless asked for."""
    assert "live games of patch v0.2.5f" in streams(run(path, monkeypatch))
    assert "all games of patch v0.2.5f" in streams(run(path, monkeypatch, {"JACKIOH_SOURCE": "all"}))
    assert "dev games of patch v0.2.5f" in streams(run(path, monkeypatch, {"JACKIOH_SOURCE": "dev"}))


@pytest.mark.parametrize("path", NOTEBOOKS[:2], ids=lambda path: path.stem)
def test_the_record_notebooks_say_when_there_is_no_live_game_to_read(path, monkeypatch):
    with pytest.raises(Exception, match="No live game in the records"):
        run(path, monkeypatch, {"JACKIOH_RECORDS": ANALYSIS / "fixtures" / "dev-40.jsonl"})


def test_the_newest_patch_follows_the_revision_letters(monkeypatch, tmp_path):
    """v0.2.5 < v0.2.5b < v0.2.5d, whatever order the records name them in."""
    games = [
        record("g1", seat(["a"], ["a"], [], ["a"]), seat(["b"], ["b"], [], ["b"]), patch=patch)
        for patch in ("v0.2.5d", "v0.2.5", "v0.2.4", "v0.2.5b")
    ]
    games = [{**game, "id": f"live:{n}"} for n, game in enumerate(games)]
    path = write_records(tmp_path / "patches.jsonl", games)
    text = streams(run(NOTEBOOKS[0], monkeypatch, {"JACKIOH_RECORDS": path}))
    assert "reading live games of patch v0.2.5d (the one before it: v0.2.5b)" in text


def test_the_decks_notebook_reports_fatigue_traps_switches_and_upgrades(monkeypatch, tmp_path):
    """R1256000: notebook 02 reads the per-seat counts on records that carry them, and only on those."""
    zeros = {"fatigue_draws": 0, "fatigue_damage": 0, "traps_set": 0, "traps_fired": 0, "position_switches": 0, "radiant_upgrades": 0}
    games = [
        record(
            "g1",
            seat(["a"], **{**zeros, "fatigue_draws": 8, "fatigue_damage": 36}),
            seat(["b"], **{**zeros, "fatigue_draws": 7, "fatigue_damage": 28}),
            winner="p2",
        ),
        record("g2", seat(["a"], **{**zeros, "traps_set": 1, "traps_fired": 1}), seat(["b"], **zeros)),
        record("g3", seat(["a"], **{**zeros, "position_switches": 1}), seat(["b"], **zeros)),
        record("g4", seat(["a"], **{**zeros, "radiant_upgrades": 1}), seat(["b"], **zeros)),
        # A record written before the counts, of the same patch and mode: not one of the games counted.
        record("g5", seat(["a"]), seat(["b"])),
        # A mode whose one game took no fatigue hit and set no trap.
        record("g6", seat(["a"], **zeros), seat(["b"], **zeros), mode="bo3"),
    ]
    path = write_records(tmp_path / "counts.jsonl", games)
    executed = run(NOTEBOOKS[1], monkeypatch, {"JACKIOH_RECORDS": path})
    outputs = outputs_of(executed)
    assert not [output for output in outputs if output.output_type == "error"]
    text = "".join(output.text for output in outputs if output.output_type == "stream")
    assert "No record in these files carries per-seat counts" not in text
    # The section's table, a row per mode: games, fatigue hit and kill shares, traps fired per set, switches and
    # upgrades per game. One of four games took a fatigue hit and ended in a fatigue kill; the one set trap fired.
    table = "".join(output.text for output in executed.cells[-1].outputs if output.output_type == "stream")
    assert table.splitlines()[0].split() == [
        "games",
        "fatigue_hit_share",
        "fatigue_kill_share",
        "traps_fired_per_set",
        "position_switches",
        "switches_per_game",
        "radiant_upgrades",
        "upgrades_per_game",
    ]
    rows = {
        line.split()[-9]: [math.nan if value == "<NA>" else float(value) for value in line.split()[-8:]]
        for line in table.splitlines()[2:]
    }
    assert rows["bo1"] == [4, 0.25, 0.25, 1.0, 1, 0.25, 1, 0.25]
    assert rows["bo3"][:3] == [1, 0.0, 0.0]
    assert math.isnan(rows["bo3"][3])
    assert rows["bo3"][4:] == [0, 0.0, 0, 0.0]
    # The earlier sections still ran, and the new section drew its figure.
    assert "live games of patch v0.1.1" in text
    assert any(output.output_type == "display_data" and "image/png" in output.data for output in outputs)


@pytest.mark.parametrize("path", NOTEBOOKS, ids=lambda path: path.stem)
def test_a_relative_path_is_read_from_the_repository_root(path, monkeypatch):
    """The README's commands name files relative to the repository root, though the kernel runs in notebooks/."""
    root = ANALYSIS.parent
    env = {
        "JACKIOH_RECORDS": "analysis/fixtures/dev-40.jsonl,analysis/fixtures/live-40.jsonl",
        "JACKIOH_SWEEP": "analysis/fixtures/sweep-small.jsonl",
        "JACKIOH_REPO": "analysis/fixtures/repo",
        "JACKIOH_CATALOG": "crates/cards/catalog.json",
    }
    assert all((root / value).is_file() or (root / value).is_dir() for value in env.values() if "," not in value)
    executed = run(path, monkeypatch, env)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]


GAMES_REPORT = ANALYSIS / "fixtures" / "games.report.json"
SHARE_TOLERANCE = 5e-4  # the report rounds a share to three places

# Run after notebook 02's last cell: its per-group first-seat and ending figures, as one line of JSON.
GROUP_FIGURES = """
import json
print("GROUP FIGURES " + json.dumps([
    {
        "patch": patch, "mode": mode, "source": source,
        "games": int(row["games"]), "draws": int(row["drawn"]), "firstWins": int(row["first_won"]),
        "firstShare": float(row["first_win_rate"]),
        "reasons": {reason: int(count) for reason, count in endings.loc[(patch, mode, source)].items() if count},
    }
    for (patch, mode, source), row in by_group.iterrows()
]))
"""


def test_the_decks_notebooks_first_seat_and_ending_figures_equal_stats_report_games(monkeypatch):
    """The Rust's `stats report --games --source=all --json` over the fixtures' files is what notebook 02 computes."""
    report = json.loads(GAMES_REPORT.read_text(encoding="utf-8"))
    assert report["filter"]["source"] == "all"
    assert len(report["groups"]) == 5
    rust = {(group["patch"], group["mode"], group["source"]): group for group in report["groups"]}
    dev = rust[("v0.2.5f", "random", "dev")]
    assert (dev["games"], dev["draws"], dev["firstWins"], dev["reasons"]["hero-death"]) == (40, 0, 13, 40)

    line = next(line for line in streams(run(NOTEBOOKS[1], monkeypatch, then=GROUP_FIGURES)).splitlines() if line.startswith("GROUP FIGURES "))
    notebook = {(group["patch"], group["mode"], group["source"]): group for group in json.loads(line.removeprefix("GROUP FIGURES "))}
    assert notebook.keys() == rust.keys()
    for key, figures in notebook.items():
        group = rust[key]
        assert (figures["games"], figures["draws"], figures["firstWins"]) == (group["games"], group["draws"], group["firstWins"]), key
        assert figures["firstShare"] == pytest.approx(group["firstShare"], abs=SHARE_TOLERANCE), key
        assert figures["reasons"] == {reason: count for reason, count in group["reasons"].items() if count}, key


COUNTS = ANALYSIS / "fixtures" / "counts.jsonl"
COUNTS_REPORT = ANALYSIS / "fixtures" / "counts.report.json"

# Run after notebook 02's last cell: its per-group switch and upgrade figures, as one line of JSON.
COUNT_FIGURES = """
import json
print("COUNT FIGURES " + json.dumps([
    {
        "patch": patch, "mode": mode, "counted": int(row["games"]),
        "positionSwitches": int(row["position_switches"]), "positionSwitchesMean": float(row["switches_per_game"]),
        "radiantUpgrades": int(row["radiant_upgrades"]), "radiantUpgradesMean": float(row["upgrades_per_game"]),
    }
    for (patch, mode), row in table.iterrows()
]))
"""


def test_the_decks_notebooks_switch_and_upgrade_figures_equal_stats_report_games(monkeypatch):
    """R1256000: over live games of which some records carry the counts and some do not, notebook 02 counts the
    games, switches and upgrades `cargo jackioh stats report --games --source=all --json` does."""
    report = json.loads(COUNTS_REPORT.read_text(encoding="utf-8"))
    assert {group["source"] for group in report["groups"]} == {"live"}
    rust = {(group["patch"], group["mode"]): group for group in report["groups"]}
    # Two of three bo1 games and one of two bo3 games carry the counts.
    assert {key: (group["games"], group["counted"]) for key, group in rust.items()} == {
        ("v0.2.5f", "bo1"): (3, 2),
        ("v0.2.5f", "bo3"): (2, 1),
    }

    executed = run(NOTEBOOKS[1], monkeypatch, {"JACKIOH_RECORDS": COUNTS}, then=COUNT_FIGURES)
    line = next(line for line in streams(executed).splitlines() if line.startswith("COUNT FIGURES "))
    notebook = {(group["patch"], group["mode"]): group for group in json.loads(line.removeprefix("COUNT FIGURES "))}
    assert notebook.keys() == rust.keys()
    for key, figures in notebook.items():
        group = rust[key]
        assert (figures["counted"], figures["positionSwitches"], figures["radiantUpgrades"]) == (
            group["counted"],
            group["positionSwitches"],
            group["radiantUpgrades"],
        ), key
        for mean in ("positionSwitchesMean", "radiantUpgradesMean"):
            assert figures[mean] == pytest.approx(group[mean], abs=SHARE_TOLERANCE), key


def text_of(executed):
    return "".join(output.text for output in outputs_of(executed) if output.output_type == "stream")


def test_the_sweep_notebook_triages_the_duos_gate_on_the_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = text_of(executed)
    assert "random: 1/1 won (100%; floor 80%), 0 drawn, passes" in text
    assert "greedy: 1/1 won (100%; floor 70%), 0 drawn, passes" in text
    assert "Every game was won, and none was refused, fell back, panicked or failed its replay" in text
    assert "No game line carries a decision time" in text
    assert any(line.split()[:6] == ["opponent", "games", "wins", "draws", "win_rate", "floor"] and "ai_rejected" in line.split() for line in text.splitlines())
    assert not any("by the AI team" in line for line in text.splitlines())


def failing_gate(tmp_path):
    """Two games the gate would fail: a fallback in a won game, caught panics in a lost one, each timed."""
    fell_back = game(
        "duos-gate:v1:7",
        [row(0), row(3, seat="A2", reason=None, fallback=True, with_stats=False)],
        slowestDecisionMs=40.25,
        slowestDecisionAt=0,
        slowestDecisionOrdinal=0,
    )
    panicked = game(
        "duos-gate:v1:greedy:8",
        [
            row(1, seat="B1", sim_panics=1),
            row(2, seat="B2", poolPanic=True),
            row(4, seat="B1", passPanic=True),
        ],
        opponent="greedy",
        subject="B",
        won=False,
        firstSimPanic={"seat": "b1", "message": "index out of bounds: the len is 3"},
        poolPanics=1,
        firstPoolPanic={"seat": "b2", "message": "pool loss counted twice"},
        passPanics=1,
        firstPassPanic={"seat": "b1", "message": "no teammate hand slot 9"},
        slowestDecisionMs=1812.5,
        slowestDecisionAt=1,
        slowestDecisionOrdinal=0,
    )
    return write(
        tmp_path / "failing.jsonl",
        [
            "[gate duos] " + json.dumps(fell_back),
            "[gate duos] " + json.dumps(report()),
            "[gate duos] " + json.dumps(panicked),
            "[gate duos] " + json.dumps(report("greedy")),
        ],
    )


def test_the_sweep_notebook_shows_a_failing_duos_gate_a_fallback_and_a_panic_row(monkeypatch, tmp_path):
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_DUOS": failing_gate(tmp_path)})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = text_of(executed)

    assert "random: 1/1 won (100%; floor 80%), 0 drawn, FAILS: 1 fallbacks" in text
    assert "greedy: 0/1 won (0%; floor 70%), 0 drawn, FAILS: won 0%, short of the 70% floor; 1 sim panics; 1 pool panics; 1 pass panics" in text
    # Both rows, each naming its seed, the fallback decision and the panic's seat and message.
    assert "duos-gate:v1:7 (random, team A): won after 40 actions; 1 fallbacks" in text
    assert "action 3 by A2: sent endTurn, decided nothing, 0 panic(s)" in text
    assert "duos-gate:v1:greedy:8 (greedy, team B): lost after 40 actions; 1 sim panics, 1 pool panics, 1 pass panics" in text
    assert "first panic (b1): index out of bounds: the len is 3" in text
    assert "first pool panic (b2): pool loss counted twice" in text
    assert "first pass panic (b1): no teammate hand slot 9" in text
    # The pool-panicked decision the game kept, by its action and seat, after the fallback ones.
    assert "action 2 by B2: pool-loss count panicked, sent endTurn" in text
    # Then the pass-panicked one.
    assert "action 4 by B1: pass computation panicked, sent endTurn" in text
    assert text.index("pool-loss count panicked") < text.index("pass computation panicked")
    # The slowest decision by seed: the panicked game's 1812.5 ms ahead of the other's 40.2.
    assert "2 of 2 games carry a decision time" in text
    slowest = text[text.index("2 of 2 games carry a decision time") :].splitlines()
    assert "duos-gate:v1:greedy:8" in slowest[2] and "1812.5" in slowest[2]
    assert "duos-gate:v1:7" in slowest[3]
    # The sweep and the generations cells still read their own fixtures, whatever the gate file is.
    assert re.search(r"\d+ lines: \d+ cards", text) and "11 lines: 5 cards" not in text


def test_the_sweep_notebook_names_a_thrown_error_for_a_bad_duos_game(monkeypatch, tmp_path):
    """#7853: a won Duos game carrying only `firstThrown` fails its matchup and names the seat and message."""
    message = "the AI decider threw (round 3): canned boom"
    path = write(
        tmp_path / "duos.jsonl",
        [
            "[gate duos] " + json.dumps(game("duos-gate:v1:7", [row(0)], firstThrown={"seat": "a1", "message": message})),
            "[gate duos] " + json.dumps(report()),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_DUOS": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = text_of(executed)
    assert "random: 1/1 won (100%; floor 80%), 0 drawn, FAILS: 1 thrown" in text
    assert "duos-gate:v1:7 (random, team A): won after 40 actions; 1 thrown" in text
    assert f"    thrown (a1): {message}" in text
    assert not any(line.startswith("random:") and "passes" in line for line in text.splitlines())


def test_the_sweep_notebook_splits_a_duos_refusal_between_the_ai_team_and_the_baseline(monkeypatch, tmp_path):
    """#7952: a refused Duos game prints the AI team's share of its refusals; `clean` still reads `rejected` alone."""
    path = write(
        tmp_path / "duos.jsonl",
        [
            "[gate duos] " + json.dumps(game("duos-gate:v1:7", [row(0)], rejected=2, aiRejected=1)),
            "[gate duos] " + json.dumps(game("duos-gate:v1:8", [row(0)], rejected=1, aiRejected=0)),
            "[gate duos] " + json.dumps(report()),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_DUOS": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = text_of(executed)
    lines = text.splitlines()
    assert "random: 2/2 won (100%; floor 80%), 0 drawn, FAILS: 3 rejected" in text
    assert "duos-gate:v1:7 (random, team A): won after 40 actions; 2 rejected (1 by the AI team)" in text
    assert "duos-gate:v1:8 (random, team A): won after 40 actions; 1 rejected (0 by the AI team)" in text
    header = next(line.split() for line in lines if line.split()[:2] == ["opponent", "games"])
    assert header.index("ai_rejected") == header.index("rejected") + 1
    row_of_random = next(line.split() for line in lines if line.split()[:2] == ["random", "2"])
    assert row_of_random[header.index("rejected")] == "3"
    assert row_of_random[header.index("ai_rejected")] == "1"
    assert not any(line.startswith("random:") and "passes" in line for line in lines)


def test_the_sweep_notebook_runs_on_an_empty_duos_gate(monkeypatch, tmp_path):
    empty = tmp_path / "empty.jsonl"
    empty.write_text("", encoding="utf-8")
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_DUOS": empty})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = text_of(executed)
    assert "No game in these Duos gate files: the gate wrote none" in text
    assert text.count("No game in these Duos gate files") == 3


def reply_stats(determinizations, lines, replied, worlds_scored, **extra):
    """A searched row's stats, built from the gate helpers' own (`stats` is theirs, the numbers here are the test's)."""
    from test_1v1_gate import stats as gate_stats

    return {
        **gate_stats(),
        "determinizations": determinizations,
        "lines": lines,
        "replied": replied,
        "worldsScored": worlds_scored,
        **extra,
    }


def reply_health_lines(text):
    return [line for line in text.splitlines() if "fell short (" in line or "no searched row" in line]


def test_the_sweep_notebook_reports_1v1_reply_health(monkeypatch, tmp_path):
    # ai-vs-random: a fallback (no stats), a searched row that fell short, and a slowest row that did not.
    short = gate_row(3, reason="search", sim_panics=1)
    short["stats"] = reply_stats(4, 4, 1, 2)
    whole = gate_row(9)
    whole["stats"] = reply_stats(2, 5, 5, 2)
    fell_back = gate_row(2, reason="fallback", fallback=True, with_stats=False)
    first = gate_game("gate:v3:ai-vs-random:1", [fell_back, short], whole, decisionRowsCut=7)
    # ai-vs-greedy: only a fallback row is kept, so no searched row.
    second = gate_game("gate:v3:ai-vs-greedy:1", [gate_row(4, reason="fallback", fallback=True, with_stats=False)], None)
    path = gate_write(
        tmp_path / "gate.jsonl",
        ["[gate ai-vs-random game] " + json.dumps(first), "[gate ai-vs-greedy game] " + json.dumps(second)],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    health = reply_health_lines(streams(executed))
    assert (
        "ai-vs-random: 3 kept rows, 7 cut past the cap; 2 searched, 1 fell short (50%); "
        "mean replied/lines 0.62 over 2 rows; worlds_scored min 2, median 2.0, max 2"
    ) in health
    assert "ai-vs-greedy: 1 kept rows, 0 cut past the cap; no searched row" in health
    markdown = " ".join("".join(cell.source) for cell in executed.cells if cell.cell_type == "markdown")
    assert markdown.count("triage subset") >= 2 and "R7024000" in markdown and "R6382000" in markdown


def test_the_sweep_notebook_reports_duos_reply_health(monkeypatch, tmp_path):
    short = row(1, reason="search")
    short["stats"] = reply_stats(3, 2, 1, 1)
    whole = row(2, reason="prompt")
    whole["stats"] = reply_stats(3, 4, 4, 3)
    forced = row(3, reason="forced", with_stats=False)
    greedy = row(0, reason="fallback", fallback=True, with_stats=False)
    path = write(
        tmp_path / "duos.jsonl",
        [
            "[gate duos] " + json.dumps(game("duos-gate:v1:7", [short, whole, forced], decisionsCut=5)),
            "[gate duos] " + json.dumps(game("duos-gate:v1:greedy:8", [greedy], opponent="greedy")),
        ],
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_DUOS": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    health = reply_health_lines(text_of(executed))
    assert (
        "random: 3 kept rows, 5 cut past the cap; 2 searched, 1 fell short (50%); "
        "mean replied/lines 0.75 over 2 rows; worlds_scored min 1, median 2.0, max 3"
    ) in health
    assert "greedy: 1 kept rows, 0 cut past the cap; no searched row" in health


def test_the_sweep_notebook_says_so_when_no_kept_row_carries_reply_stats(monkeypatch, tmp_path):
    old = gate_row(3, with_stats=False)
    path = gate_write(
        tmp_path / "gate.jsonl", ["[gate ai-vs-random game] " + json.dumps(gate_game("gate:v3:ai-vs-random:1", [], old))]
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": path})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    assert "No kept row is a searched decision with its reply stats" in streams(executed)


def test_the_reply_health_cells_run_on_an_empty_1v1_gate(monkeypatch, tmp_path):
    empty = tmp_path / "empty.jsonl"
    empty.write_text("", encoding="utf-8")
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_GATE": empty})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    assert "No game in these gate files" in streams(executed)


# Run after notebook 03's last cell: the color each training lane renders in.
LANE_COLORS = """
import json
print("LANE_COLORS " + json.dumps({lane: lane_color(lane) for lane in ("port", "improve", "unban", "meditative", "learn", "hand")}))
"""


def test_each_training_lane_has_its_own_color(monkeypatch, tmp_path):
    """#8155: every lane `load_generations` can emit keeps its own color in all three charts, with
    `improve` still blue and `unban` still orange."""
    repo = tmp_path / "repo"
    (repo / "crates" / "ai").mkdir(parents=True)
    (repo / "crates" / "ai" / "generation.json").write_text(
        json.dumps(
            {
                "generation": 0,
                "lane": "port",
                "parent": None,
                "vsRandom": "94/100",
                "vsParent": None,
                "date": "2026-10-07",
            }
        ),
        encoding="utf-8",
    )
    history = repo / "training" / "history"
    history.mkdir(parents=True)
    for number, lane in enumerate(("improve", "unban", "meditative", "learn", "hand"), start=1):
        (history / f"{lane}.jsonl").write_text(
            json.dumps(
                {
                    "generation": number,
                    "lane": lane,
                    "parent": "0d6e2a1",
                    "tree": "3c8e7f0",
                    "vsRandom": "91/100",
                    "vsParent": "86/100",
                    "shadowBan": 11,
                    "parentShadowBan": 11,
                    "date": "2026-10-21",
                }
            )
            + "\n",
            encoding="utf-8",
        )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_REPO": repo}, then=LANE_COLORS)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    line = next(line for line in streams(executed).splitlines() if line.startswith("LANE_COLORS "))
    colors = json.loads(line.removeprefix("LANE_COLORS "))
    assert set(colors) == {"port", "improve", "unban", "meditative", "learn", "hand"}
    assert len(set(colors.values())) == 6
    assert colors["improve"] == "#2a78d6"
    assert colors["unban"] == "#eb6834"


def test_the_sweep_notebook_renders_the_jlards_section_off_the_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "No game in these Jlards files" not in text
    fixture = json.loads((ANALYSIS / "fixtures" / "jlards-small.json").read_text(encoding="utf-8"))
    won, games = fixture["a"]["won"], fixture["gameRows"]
    rate = won / len(games)
    margin = 1.96 * math.sqrt(rate * (1.0 - rate) / len(games))
    assert f"jlards-small.json: policy a wins {100.0 * rate:.1f}% ±{100.0 * margin:.1f} over {len(games)} games" in text
    decided = [row for row in games if row["winner"] not in ("draw", "unfinished")]
    a_wins = sum(row["winner"] == row["aSeat"] for row in decided)
    drawn = sum(row["winner"] == "draw" for row in games)
    assert f"{len(decided)} decided ({a_wins} policy-a wins, {len(decided) - a_wins} other-side wins), {drawn} drawn" in text
    purchases = fixture["purchases"]
    assert (
        f"a side buys: draft {purchases['draft']:.1f}, prophet {purchases['prophet']:.1f}, "
        f"resource {purchases['resource']:.1f}, valor {purchases['valor']:.1f}; "
        f"it ends on {fixture['finalValor']:.1f} Valor"
    ) in text
    assert f"{fixture['faults']} fault(s)" in text
    assert "bought_by" in text and "in_winners" in text and "alone" in text
    # One file: policy a's buys against policy b's, a game.
    moves = {}
    for row in games:
        for decision in row["decisions"]:
            if decision["action"]["type"] == "buy":
                sign = 1 if decision["seat"] == row["aSeat"] else -1
                pile = decision["action"]["pile"]
                moves[pile] = moves.get(pile, 0) + sign
    most = min((pile for pile in moves if moves[pile]), key=lambda pile: (-abs(moves[pile]), pile))
    table = moved_table(text, "most-moved buys of jlards-small.json, a game: policy a's against policy b's")
    assert len(table) == min(10, sum(move != 0 for move in moves.values()))
    assert (table[0][0], table[0][-1]) == (most, f"{moves[most] / len(games):+.2f}")


def moved_table(text, title):
    """The rows of the moved buys' table under `title`, each split on blanks."""
    lines = text.splitlines()
    start = lines.index(title) + 2
    return [line.split() for line in lines[start : lines.index("", start)]]


def test_the_sweep_notebook_shows_the_buys_two_jlards_files_moved(monkeypatch, tmp_path):
    gold, silver, tix, robux = (f"jlorejlards-00{n}" for n in (3, 2, 5, 6))

    def side(name, *games):
        rows = [
            {**jlards_row(at, f"jlards:{at}", seat, "p1"), "decisions": decisions}
            for at, (seat, decisions) in enumerate(games)
        ]
        return write_report(tmp_path / name, jlards_report(rows))

    # Policy a is p1 in game 0 and p2 in game 1. The other seat's buys, and game 2, which only `before` holds, count
    # for nothing.
    before = side(
        "before.json",
        ("p1", [jlards_buy(gold), jlards_buy(gold), jlards_buy(silver), jlards_buy(tix, "p2")]),
        ("p2", [jlards_buy(gold, "p2"), jlards_buy(robux, "p2")]),
        ("p1", [jlards_buy(tix)] * 9),
    )
    after = side(
        "after.json",
        ("p1", [jlards_buy(tix), jlards_buy(tix, radiant=True), jlards_buy(silver)]),
        ("p2", [jlards_buy(robux, "p2"), jlards_buy(gold, "p1")]),
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": f"{before},{after}"})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    table = moved_table(
        streams(executed), "most-moved buys of after.json over before.json, a game: policy a's on 2 shared seeds"
    )
    assert [(row[0], *row[-3:]) for row in table] == [
        (gold, "1.50", "0.00", "-1.50"),
        (tix, "0.00", "1.00", "+1.00"),
    ]


def test_the_sweep_notebook_says_so_when_a_jlards_file_has_no_decisions(monkeypatch, tmp_path):
    old = write_report(tmp_path / "old.json", jlards_report([jlards_row()]))
    new = write_report(
        tmp_path / "new.json", jlards_report([{**jlards_row(), "decisions": [jlards_buy("jlorejlards-003")]}])
    )
    for files in (f"{old}", f"{old},{new}"):
        executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": files})
        assert not [output for output in outputs_of(executed) if output.output_type == "error"]
        text = streams(executed)
        assert "old.json holds no decision rows: the jlards-sim that wrote it predates R10634000" in text
        assert "most-moved buys of" not in text
        assert jlards_triage(text, "old.json") == [
            "  no decision rows, so it cannot tell whether a decision fell back or panicked"
        ]
    assert "no buys to compare between old.json and new.json" in text


def jlards_triage(text, name):
    """The fallback and panic triage of the Jlards file `name`: the lines under its last fault count."""
    lines = text.splitlines()
    start = max(at for at, line in enumerate(lines) if re.fullmatch(rf"{re.escape(name)}: \d+ fault\(s\)", line)) + 1
    return lines[start : lines.index("", start)]


def test_the_sweep_notebook_says_no_jlards_decision_fell_back_on_the_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    assert jlards_triage(streams(executed), "jlards-small.json")[:3] == [
        "  policy a: 0 fallback(s), 0 search panic(s)",
        "  policy b: 0 fallback(s), 0 search panic(s)",
        "  no decision fell back or panicked",
    ]


def test_the_sweep_notebook_triages_jlards_fallbacks_and_panics_by_file_and_policy(monkeypatch, tmp_path):
    end = {"type": "endTurn"}

    def side(name, *games):
        rows = [
            {**jlards_row(at, f"jlards:{at}", seat, "p1"), "decisions": decisions}
            for at, (seat, decisions) in enumerate(games)
        ]
        return write_report(tmp_path / name, jlards_report(rows))

    # The two sides share their seeds. Policy a is p1 in game 0 and p2 in game 1.
    clean = side("before.json", ("p1", [jlards_buy("jlorejlards-003")]), ("p2", [jlards_decision(end, "p2")]))
    fell = side(
        "after.json",
        ("p1", [jlards_decision(None, "p2", turn=5, reason=None, fallback=True)]),
        (
            "p2",
            [
                jlards_decision({"type": "buy", "pile": "jlorejlards-003"}, "p2", turn=3, fallback=True),
                jlards_decision(end, "p2", turn=4, simPanics=2),
                jlards_decision(end, "p1", turn=4),
            ],
        ),
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": f"{clean},{fell}"})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert jlards_triage(text, "before.json") == [
        "  policy a: 0 fallback(s), 0 search panic(s)",
        "  policy b: 0 fallback(s), 0 search panic(s)",
        "  no decision fell back or panicked",
    ]
    assert jlards_triage(text, "after.json") == [
        "  policy a: 1 fallback(s), 2 search panic(s)",
        "  policy b: 1 fallback(s), 0 search panic(s)",
        "  games with a fallback or panic, by seed: jlards:0, jlards:1",
        "    game 0 (jlards:0), turn 5, p2, policy b: fell back, 0 panic(s); chose nothing, no reason",
        "    game 1 (jlards:1), turn 3, p2, policy a: fell back, 0 panic(s); chose buy jlorejlards-003, reason search",
        "    game 1 (jlards:1), turn 4, p2, policy a: did not fall back, 2 panic(s); chose endTurn, reason search",
    ]


def test_the_sweep_notebook_does_not_call_a_jlards_file_clean_on_faults_no_decision_marks(monkeypatch, tmp_path):
    rows = [{**jlards_row(), "decisions": [jlards_buy("jlorejlards-003")]}]
    faulted = write_report(tmp_path / "faulted.json", jlards_report(rows, faults=1))
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": faulted})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    assert jlards_triage(streams(executed), "faulted.json")[2:] == [
        "  no decision fell back or panicked",
        "  its 1 fault(s) are on no decision row: jlards-sim names them on stderr",
    ]


def test_the_sweep_notebook_triages_the_jlards_slowest_decisions_on_the_fixture(monkeypatch):
    executed = run(NOTEBOOKS[2], monkeypatch)
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    fixture = json.loads((ANALYSIS / "fixtures" / "jlards-small.json").read_text(encoding="utf-8"))
    games = fixture["gameRows"]
    timed = [row for row in games if row["slowestDecisionMs"] is not None]
    assert timed, "the fixture's jlards-sim timed an AI decision"
    assert f"jlards-small.json: {len(timed)} of {len(games)} games carry a decision time" in text
    slowest = max(timed, key=lambda row: row["slowestDecisionMs"])
    assert slowest["seed"] in text
    assert "The slowest decisions' rows (what each decided, why, and its search cost):" in text
    assert f"mean over every timed decision: {fixture['meanDecisionMs']:.1f} ms" in text


def test_the_sweep_notebook_says_so_when_a_jlards_file_timed_no_decision(monkeypatch, tmp_path):
    rows = [
        {
            **jlards_row(0, "jlards:0"),
            "slowestDecisionMs": None,
            "slowestDecisionSeat": None,
            "slowestDecisionAt": None,
            "decisions": [jlards_buy("jlorejlards-003")],
        }
    ]
    untimed = write_report(
        tmp_path / "untimed.json",
        jlards_report(
            rows, slowestDecisionMs=None, slowestDecisionSeed=None, meanDecisionMs=None
        ),
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": untimed})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    assert (
        "untimed.json: no game line carries a decision time: "
        "the jlards-sim that wrote it timed no AI decision" in streams(executed)
    )


def test_the_sweep_notebook_says_so_when_the_jlards_files_hold_no_game(monkeypatch, tmp_path):
    empty = tmp_path / "empty.json"
    empty.write_text("", encoding="utf-8")
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": empty})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    assert "No game in these Jlards files" in text
    assert "policy a wins" not in text


def test_the_sweep_notebook_pairs_two_jlards_files(monkeypatch, tmp_path):
    before = write_report(
        tmp_path / "before.json",
        jlards_report(
            [
                jlards_row(0, "jlards:0", "p1", "p1", "hero-death", 82),
                jlards_row(1, "jlards:1", "p2", "p2", "hero-death", 64),
                jlards_row(2, "jlards:2", "p1", "draw", "turn-cap", 60),
                jlards_row(3, "jlards:3", "p1", "p1", "valor", 120),
            ]
        ),
    )
    after = write_report(
        tmp_path / "after.json",
        jlards_report(
            [
                jlards_row(0, "jlards:0", "p1", "p1", "hero-death", 82),
                jlards_row(1, "jlards:1", "p2", "p1", "valor", 70),
                jlards_row(2, "jlards:2", "p1", "unfinished", "unfinished", 12),
            ]
        ),
    )
    executed = run(NOTEBOOKS[2], monkeypatch, {"JACKIOH_JLARDS": f"{before},{after}"})
    assert not [output for output in outputs_of(executed) if output.output_type == "error"]
    text = streams(executed)
    # Scores before 1, 1 and 0.5, after 1, 0 and 0: edges +0, -1 and -0.5, mean -0.500,
    # half-width 0.566, 2 decided (1 control-only), 2 diverged.
    assert (
        "edge of after.json over before.json on 3 shared seeds: -0.500 (-1.000 to +0.066), "
        "2 decided (0 candidate-only wins, 1 control-only wins), 2 diverged"
    ) in text
    assert "left out: 1 seed(s) only in before.json and 0 only in after.json" in text
    assert "inconclusive: only 2 of 20 decided (R4319000)" in text
