#!/usr/bin/env python3
"""The gather ledger's two readings for the filing (R6020000, gather-production.yml). The ledger is
`gather/<YYYY-MM>.jsonl` on the data branch (.github/ci/pipeline_data.py), a JSON object a line:

    {"kind": "part", "day", "run", "number", "attempt", "part", "version", "played", "kept",
     "discarded", "unrecorded", "files", "seconds"}
        what one part of a gather run played (gather.yml writes it as the run ends): `day` is the UTC
        day its run started on, `run` the run's id and `number` its number, `kept` the games in the
        part's record files, `discarded` the finished games the deadline left in no file (R6019000),
        `unrecorded` the games that ended with no record, `seconds` how long the part played.
    {"kind": "filing", "day", "version", "site", "batch", "read", "folded", "left_out", "filing_run"}
        one day's games of one version folded into one site's database: the batch's id and what the
        importer said it read, folded and left out as already imported. A day filed again folds
        nothing and gets no line.

    python3 .github/ci/gather_ledger.py missing <day> <dir> < ledger
        One line for each part the ledger says kept games on <day> whose artifact under
        <dir>/<run id>/gather-<number>-<part>/ holds fewer records: the day's version and part, and
        both counts. Nothing when every part is whole. A part played twice is read by its last attempt.
    python3 .github/ci/gather_ledger.py filed <filing run id> < file-day.sh's output
        The ledger's line for each batch the output says was folded (training/file-day.sh prints
        `gather day <day>, version <v> into <site>'s: ` before the importer's own line).

Python's standard library only; bot/tests/test_gather_ledger.py tests it.
"""

import json
import re
import sys
from pathlib import Path

# training/file-day.sh's words before each import, and the line `jackioh-server stats-import --totals-only`
# (crates/server/src/cli/import_dev_records.rs) or, into a site's statistics files, `stats-fold`
# (crates/server/src/cli/stats_files.rs, R8150002) prints for a batch it folded. A batch filed before
# prints another line, which matches neither.
FILED_INTO = re.compile(r"gather day (\S+), version (\S+) into (\w+)'s: ")
FOLDED = re.compile(
    r"stats:(?:import|fold): read (\d+) records, folded (\d+) into the totals,"
    r" left out (\d+) already (?:imported|folded) \(batch (\S+)\)"
)


def lines_of(text):
    """The ledger's objects, a line each; a line that is no JSON object is skipped."""
    found = []
    for line in text.splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if isinstance(entry, dict):
            found.append(entry)
    return found


def records_under(folder):
    """The records an artifact's folder holds: the lines of its `*.jsonl` files."""
    count = 0
    for path in sorted(Path(folder).rglob("*.jsonl")):
        with open(path, "rb") as handle:
            count += sum(1 for line in handle if line.strip())
    return count


def missing(ledger, day, folder):
    """Each part of `day` whose artifact holds fewer records than the ledger says it kept."""
    last = {}
    for entry in ledger:
        if entry.get("kind") != "part":
            continue
        key = (str(entry.get("run")), entry.get("part"))
        if key not in last or entry.get("attempt", 0) >= last[key].get("attempt", 0):
            last[key] = entry
    found = []
    for (run, part), entry in sorted(last.items(), key=lambda item: (item[1].get("number", 0), item[0][1])):
        kept = entry.get("kept", 0)
        if entry.get("day") != day or not kept:
            continue
        held = records_under(Path(folder) / run / f"gather-{entry.get('number')}-{part}")
        if held < kept:
            found.append(
                f"version {entry.get('version')}, run {entry.get('number')} part {part}: "
                f"the ledger has {kept} games kept and its artifact holds {held}"
            )
    return found


def filed(output, filing_run):
    """The ledger's line for each batch `output` says was folded, in the order it was filed."""
    found = []
    into = None
    position = 0
    while True:
        prefix = FILED_INTO.search(output, position)
        folded = FOLDED.search(output, position)
        if folded is None:
            break
        if prefix is not None and prefix.start() < folded.start():
            into = prefix
            position = prefix.end()
            continue
        position = folded.end()
        if into is None:
            continue
        day, version, site = into.groups()
        read, taken, left_out, batch = folded.groups()
        found.append({
            "kind": "filing", "day": day, "version": version, "site": site, "batch": batch,
            "read": int(read), "folded": int(taken), "left_out": int(left_out), "filing_run": str(filing_run),
        })
        # One import follows each prefix: a second line with no prefix of its own is not a batch.
        into = None
    return found


def main(argv):
    if len(argv) == 3 and argv[0] == "missing":
        for line in missing(lines_of(sys.stdin.read()), argv[1], argv[2]):
            print(line)
        return 0
    if len(argv) == 2 and argv[0] == "filed":
        for entry in filed(sys.stdin.read(), argv[1]):
            print(json.dumps(entry, separators=(",", ":")))
        return 0
    sys.stderr.write("usage: gather_ledger.py missing <day> <dir> | filed <filing run id>\n")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
