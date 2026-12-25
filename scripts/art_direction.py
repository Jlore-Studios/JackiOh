#!/usr/bin/env python3
"""The card art direction tracker (docs/art-direction/README.md): one brief and one status per catalog entry.

    python3 scripts/art_direction.py check                   # every card tracked once, names and statuses right
    python3 scripts/art_direction.py status                  # how far each group is
    python3 scripts/art_direction.py list <group> [--status todo]
    python3 scripts/art_direction.py show <id>...            # all there is to paint a card from, in one block
    python3 scripts/art_direction.py set <status> <id>... [--note "<why>"]
    python3 scripts/art_direction.py accept <id>...          # the brief still fits the card as it reads now

`check` exits 1 on an error. A card whose name, type, tags or text changed since its brief was accepted is
listed as drift and is no error: re-read the brief, fix it if it no longer fits, then `accept` it.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TRACKER = ROOT / "docs/art-direction"
SEEN = TRACKER / "seen.json"
STATUSES = ("todo", "review", "redo", "done")
MEDIUMS = (None, "webp", "scene")
#: The rarities whose faces show depth, so whose pictures are delivered in layers (ART.md, R8876000).
LAYERED = ("Epic", "Legendary", "Mythic")


def read(path: pathlib.Path):
    return json.loads(path.read_text(encoding="utf-8"))


def fingerprint(card: dict) -> str:
    """What a picture could depend on; numbers are left out, since a balance change repaints nothing."""
    text = "|".join([card["name"], card["type"], ",".join(sorted(card["tags"])), re.sub(r"\d+", "", card["base"]["text"])])
    return hashlib.sha256(text.encode()).hexdigest()[:8]


def rarity_of(card: dict) -> str:
    """The rarity its frame shows: a token's is the one it is printed at, when it is printed at one."""
    return card.get("printedRarity") or card["rarity"]


class Tracker:
    def __init__(self) -> None:
        self.catalog: dict[str, dict] = read(ROOT / "crates/cards/catalog.json")
        self.direction: dict = read(TRACKER / "direction.json")
        self.characters: list[dict] = read(TRACKER / "characters.json")
        self.seen: dict[str, str] = read(SEEN) if SEEN.exists() else {}
        self.groups: dict[str, dict] = {}
        self.cards: dict[str, dict] = {}
        self.group_of: dict[str, str] = {}
        self.errors: list[str] = []
        for path in sorted((TRACKER / "groups").glob("*.json")):
            group = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=self._no_repeats)
            self.groups[path.stem] = group
            for card_id, card in group["cards"].items():
                if card_id in self.cards:
                    self.errors.append(f"{card_id} is in both {self.group_of[card_id]} and {path.stem}")
                self.cards[card_id], self.group_of[card_id] = card, path.stem

    def _no_repeats(self, pairs: list[tuple[str, object]]) -> dict:
        """json.loads keeps the last of two equal keys without a word, which would lose a card's line."""
        found = dict(pairs)
        if len(found) != len(pairs):
            keys = [key for key, _ in pairs]
            self.errors.append(f"written twice in one group: {sorted({key for key in keys if keys.count(key) > 1})}")
        return found

    def ids(self, wanted: list[str]) -> list[str]:
        unknown = [card_id for card_id in wanted if card_id not in self.cards]
        if unknown:
            sys.exit(f"not in the tracker: {', '.join(unknown)}")
        return wanted

    def cast(self, card_id: str) -> list[dict]:
        card = self.cards[card_id]
        found = []
        for person in self.characters:
            if card["name"] in person.get("exclude", []):
                continue
            names = "|".join(re.escape(name) for name in person["match"])
            if re.search(rf"(?<!\w)(?:{names})(?!\w)", f"{card['name']}\n{card['brief']}"):
                found.append(person)
        return found

    def family(self, card_id: str) -> list[str]:
        """The card, its tokens and its other forms, which share a number: core-095 and core-095-1."""
        numbered = re.match(r"([a-z]+-\d+)(?:-|$)", card_id)
        root = numbered.group(1) if numbered else card_id
        based = self.cards[card_id].get("basedOn")
        kin = [other for other in self.cards if other == root or other.startswith(f"{root}-")]
        return [other for other in dict.fromkeys([*([based] if based else []), *kin]) if other != card_id]

    def manifest(self) -> dict[str, bool]:
        """Each id ART_MANIFEST lists, one entry a line as ART.md shows, and whether it comes in layers."""
        text = (ROOT / "apps/web/src/cards/art/manifest.ts").read_text(encoding="utf-8")
        body = re.search(r"ART_MANIFEST[^=]*= \{(.*?)\};", text, re.DOTALL)
        if body is None:
            sys.exit("ART_MANIFEST is not where apps/web/src/cards/art/manifest.ts had it")
        return {found[1]: "planes" in found[2] for found in re.finditer(r'"([a-z0-9-]+)":\s*\{([^}]*)\}', body.group(1))}


def check(tracker: Tracker) -> int:
    errors, catalog, direction = list(tracker.errors), tracker.catalog, tracker.direction
    errors += [f"{i} ({c['name']}, {c['set']}) has no brief" for i, c in catalog.items() if i not in tracker.cards and "lookOf" not in c]
    errors += [f"{i} wears {c['lookOf']}'s picture (R9249053), so it takes no brief" for i, c in catalog.items() if i in tracker.cards and "lookOf" in c]
    for card_id, card in tracker.cards.items():
        where = f"{tracker.group_of[card_id]}: {card_id}"
        if card_id not in catalog:
            errors.append(f"{where} is not in the catalog")
            continue
        if card["name"] != catalog[card_id]["name"]:
            errors.append(f"{where} is now named {catalog[card_id]['name']!r}, not {card['name']!r}")
        if card["status"] not in STATUSES:
            errors.append(f"{where} has status {card['status']!r}, not one of {', '.join(STATUSES)}")
        if card["status"] == "redo" and not card.get("note"):
            errors.append(f"{where} is redo with no note saying why")
        if not card["brief"].strip():
            errors.append(f"{where} has an empty brief")
        if card.get("basedOn", card_id) not in catalog:
            errors.append(f"{where} is basedOn {card['basedOn']}, which is not in the catalog")
    for name, group in tracker.groups.items():
        if group["group"] != name:
            errors.append(f"{name}.json calls itself {group['group']!r}")
    if direction["medium"] not in MEDIUMS:
        errors.append(f"direction.json's medium is {direction['medium']!r}, not one of {MEDIUMS}")
    errors += [f"direction.json has no look for the set {s}" for s in {c["set"] for c in catalog.values()} - set(direction["looks"])]
    if direction["medium"] == "webp":
        done = {card_id for card_id, card in tracker.cards.items() if card["status"] == "done"}
        listed = tracker.manifest()
        errors += [f"{i} is done but ART_MANIFEST does not list it" for i in sorted(done - set(listed))]
        errors += [f"{i} is done without its layers, which {rarity_of(catalog[i])} cards need" for i in sorted(done & set(listed) & set(catalog))
                   if rarity_of(catalog[i]) in LAYERED and not listed[i]]
        errors += [f"{i} is in ART_MANIFEST but still todo" for i in sorted(listed) if tracker.cards.get(i, {}).get("status") == "todo"]
    drift = [i for i in tracker.cards if i in catalog and tracker.seen.get(i) != fingerprint(catalog[i])]
    for error in errors:
        print(f"error: {error}")
    for card_id in drift:
        print(f"drift: {card_id} ({catalog[card_id]['name']}) changed since its brief was accepted")
    print(f"{len(tracker.cards)} cards in {len(tracker.groups)} groups, {len(errors)} errors, {len(drift)} drifted")
    return 1 if errors else 0


def status(tracker: Tracker) -> None:
    total = dict.fromkeys(STATUSES, 0)
    print(f"{'group':28}" + "".join(f"{s:>8}" for s in STATUSES))
    for name, group in tracker.groups.items():
        counts = {s: sum(card["status"] == s for card in group["cards"].values()) for s in STATUSES}
        for s in STATUSES:
            total[s] += counts[s]
        print(f"{name:28}" + "".join(f"{counts[s]:>8}" for s in STATUSES))
    print(f"{'all':28}" + "".join(f"{total[s]:>8}" for s in STATUSES))


def show(tracker: Tracker, card_id: str) -> None:
    entry, card, direction = tracker.cards[card_id], tracker.catalog[card_id], tracker.direction
    group = tracker.groups[tracker.group_of[card_id]]
    rarity = rarity_of(card)
    print(f"# {card['name']} ({card_id})")
    print(f"{card['set']}, {rarity} {card['type']}{' token' if card['token'] else ''}. Tags: {', '.join(card['tags']) or 'none'}. Status: {entry['status']}.")
    print(f"Card text: {card['base']['text'] or 'none'}")
    if tracker.seen.get(card_id) != fingerprint(card):
        print("DRIFT: the card changed since this brief was accepted; check that it still fits.")
    print(f"\nBrief: {entry['brief']}")
    if entry.get("note"):
        print(f"Note: {entry['note']}")
    print(f"\nGroup, {group['title']}: {group['shared']}\nAvoid here: {group['avoid']}")
    for person in tracker.cast(card_id):
        print(f"Character, {person['name']}: {person['sheet']}")
    # A Plagiarized card is a photocopy of its original's picture, so it is set in the original's world.
    world = tracker.catalog[entry["basedOn"]]["set"] if "Plagiarized" in card["tags"] else card["set"]
    print(f"\nWorld, {world}: {direction['looks'][world]}")
    print(f"Detail, {rarity}: {direction['rarity'][rarity]}")
    print(f"Style: {direction['style']}\nComposition: {direction['composition']}\nRadiant: {direction['radiant']}")
    print("Never: " + " ".join(direction["forbidden"]))
    need = "needed" if rarity in LAYERED else "optional at this rarity"
    print(f"Layers, {need}: {direction['layers']}")
    kin = tracker.family(card_id)
    if kin:
        print("\nMust match:")
        for other in kin:
            print(f"- {tracker.cards[other]['name']} ({other}, {tracker.cards[other]['status']}): {tracker.cards[other]['brief']}")


def change(tracker: Tracker, card_ids: list[str], new: str, note: str | None) -> None:
    """Rewrite each card's one line in place, so a diff shows only the cards that moved."""
    if new == "redo" and not note:
        sys.exit("redo needs a --note saying what is wrong with the picture")
    for card_id in card_ids:
        path = TRACKER / "groups" / f"{tracker.group_of[card_id]}.json"
        card = {**tracker.cards[card_id], "status": new}
        card.pop("note", None)
        if note:
            card["note"] = note
        lines = path.read_text(encoding="utf-8").splitlines()
        at = next(n for n, line in enumerate(lines) if line.lstrip().startswith(f'"{card_id}":'))
        comma = "," if lines[at].endswith(",") else ""
        lines[at] = f'    "{card_id}": {json.dumps(card, ensure_ascii=False)}{comma}'
        path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def accept(tracker: Tracker, card_ids: list[str]) -> None:
    seen = {i: tracker.seen[i] for i in tracker.seen if i in tracker.cards}
    seen.update({i: fingerprint(tracker.catalog[i]) for i in card_ids if i in tracker.catalog})
    ordered = {i: seen[i] for i in tracker.catalog if i in seen}
    SEEN.write_text(json.dumps(ordered, indent=0) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="The card art direction tracker: see docs/art-direction/README.md.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    commands.add_parser("status")
    listing = commands.add_parser("list")
    listing.add_argument("group")
    listing.add_argument("--status", choices=STATUSES)
    commands.add_parser("show").add_argument("ids", nargs="+")
    setting = commands.add_parser("set")
    setting.add_argument("status", choices=STATUSES)
    setting.add_argument("ids", nargs="+")
    setting.add_argument("--note")
    commands.add_parser("accept").add_argument("ids", nargs="+")
    args = parser.parse_args()

    tracker = Tracker()
    if args.command == "check":
        return check(tracker)
    if args.command == "status":
        status(tracker)
    elif args.command == "list":
        if args.group not in tracker.groups:
            sys.exit(f"no group {args.group}; the groups are {', '.join(tracker.groups)}")
        for card_id, card in tracker.groups[args.group]["cards"].items():
            if args.status in (None, card["status"]):
                print(f"{card_id}  {card['status']:6}  {card['name']}")
    elif args.command == "show":
        for card_id in tracker.ids(args.ids):
            show(tracker, card_id)
            print()
    elif args.command == "set":
        change(tracker, tracker.ids(args.ids), args.status, args.note)
    elif args.command == "accept":
        accept(tracker, tracker.ids(args.ids))
    return 0


if __name__ == "__main__":
    sys.exit(main())
