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

## Look at Hearthstone first

Before a session paints its first card, it looks at Hearthstone's card art in a browser, so that it paints from what it
saw and not from memory:

1. Open the official card library, `https://hearthstone.blizzard.com/en-us/cards`, with Playwright:
   `sh scripts/browse.sh open <url>`, then its `click` and `screenshot`. If Playwright cannot do it, use
   any browser the session can click through and see, such as Claude in Chrome or computer use on a person's machine.
   A cloud session also needs its environment's network to allow the site and the hosts its images load from.
2. Open about ten cards near the group's subjects, across rarities, large and then at board size. Look at how they are
   painted: shapes and proportions, how the subject fills the frame, light and rim light, color, brushwork, how much
   detail the backdrop keeps, and what still reads when small.
3. Paint toward that. Where `direction.json`'s `style` or `composition` misses something you saw, add it there in plain
   words, so that `show` gives it to every later picture.
4. Paint one Common, put it beside the screenshots, and correct the style before the rest of the group.

Emulate the style, never a picture: `forbidden` still holds, so no character, creature or composition of theirs, no
picture of theirs given to an image model, and no naming the game in a prompt. Keep the screenshots out of the repository.

If no browser reaches the site, say so in the handoff and paint from `style` as it stands.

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

## Decided

By the owner, in issue #8876:

1. **Image files.** `direction.json`'s `medium` is `"webp"`, so `check` holds `done` to `ART_MANIFEST`.
2. **They move.** A picture is delivered flat and in layers, and the client gives the layers their parallax and motion
   (`ART.md`, A delivery in layers). `check` refuses an Epic, Legendary or Mythic, or a token printed as one, that is
   `done` without its layers. They are optional for the rest.
3. **The style is close to Hearthstone's**, studied from the cards themselves (above). `style` says it in words of its own,
   because a prompt names no other game and no artist, and no picture copies one of theirs.
4. **No separate Radiant pictures.**

Two kinds of picture follow the game's state, and stay drawn whatever is delivered: a launched or Dormant Starship is
drawn from its pieces, and a Drone Battleship in play stacks its layers into one ship.

## Not here

Alternate art. Its briefs are the tables of issues #3398 (Core), #3388 (Classic), #3396 (Classic+), #3404
(Meditative), #3397 (Meditative+ and Training Grounds), and #3394 and #3406 (Stinkyscape).
