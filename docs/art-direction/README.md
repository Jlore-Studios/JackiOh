# Card art direction

What to paint for every catalog entry, tokens included, and how far each picture is. It exists for the full
regeneration of the card art. Agents read and write it; no person maintains it. The spec owns the rules and
`crates/cards/catalog.json` owns a card's text, so nothing here restates either.

## Files

- `groups/<group>.json`: the cards, grouped by what they depict rather than by set, so that one session paints
  similar pictures together. `shared` and `avoid` hold for the whole group. Each card is one line, so
  `grep '"core-031"' groups/*.json` finds it:
  - `brief`: the picture, and nothing about style.
  - `status`: `todo`, `review` (painted, nobody has looked at it), `redo` (rejected: `note` says why) or `done`.
  - `basedOn`: the card whose picture this one copies or remakes (Legacy and Plagiarized cards).
- `characters.json`: how each recurring character looks. One applies to every card whose name or brief names it.
- `direction.json`: what every picture shares: the style, the composition, each set's world, the detail each
  rarity gets, and what is never painted.
- `seen.json`: a fingerprint of each card as it read when its brief was accepted. The script writes it.

## Working a group

```
python3 scripts/art_direction.py status                          # what is left
python3 scripts/art_direction.py list drones --status todo
python3 scripts/art_direction.py show stinkyscape-027            # everything one picture needs
python3 scripts/art_direction.py set review stinkyscape-027
python3 scripts/art_direction.py set redo stinkyscape-027 --note "reads as a planet at board size"
python3 scripts/art_direction.py check                           # before you commit
```

1. Take a whole group. Paint its Commons first: they settle its shapes and colors.
2. Paint from `show`, which joins the brief, the group, the characters, the set's world and the style, and lists
   the cards this one must match. Paint a card named in `basedOn` before its copy.
3. Compare the group side by side at board size (about 90 pixels). Two cards that could be mistaken for each other
   are both a `redo`.
4. Deliver by `apps/web/src/cards/art/ART.md`, then set the status. If a brief paints badly, change the brief.

## When a card changes

- **New card:** `check` fails until it has a line in a group, in catalog order. Then `accept <id>`.
- **Renamed or removed card:** `check` fails until its line follows.
- **Changed type, tags or text:** `check` lists it as drift and still passes. Re-read the brief, fix it if it no
  longer fits, then `accept <id>`. Numbers do not count as a change.

No CI job runs `check`.

## Open decisions

The owner's to make, before the first group is painted:

1. **The medium.** `direction.json`'s `medium` is `null`. `"webp"` means delivered image files, and `check` then holds
   `done` to `ART_MANIFEST`. `"scene"` means the client's drawn scene recipes, redone from these briefs.
2. **Motion, if the medium is `webp`.** A delivered file is one flat image. Today's Legendary and Mythic pictures move,
   every Mythic has a layered diorama, and a board face's subject and backdrop move apart (`ART.md`). A file
   replaces all of that until someone builds its equal.
3. **The style.** `direction.json`'s `style` is a proposal. Briefs hold no style, so changing it is that one line.
4. **Radiant.** The default is no separate file: the frame tints the base picture.

Two kinds of picture follow the game's state, and one flat file cannot replace them: a launched or Dormant
Starship is drawn from its pieces, and the Drone Battleship's layers stack into one ship.

## Not here

Alternate art. Its briefs are the tables of issues #3398 (Core), #3388 (Classic), #3396 (Classic+), #3404
(Meditative), #3397 (Meditative+ and Training Grounds), and #3394 and #3406 (Stinkyscape).
