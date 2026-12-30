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

## What paints, and what comes first

Decided in issue #10195. An image model paints the pictures, and the files live outside the repository, in an R2 bucket
(`apps/web/src/cards/art/ART.md`, Where the files are). In this order:

1. **The account and the cap.** A person opens the account with the provider, sets a low spending limit on it and saves
   its key as a repository secret (`docs/repository-secrets.md`). Nothing is painted before that.
2. **The trial.** OpenAI's GPT Image and Google's Gemini image model each paint the same three cards, a Common Unit, a
   Spell and a Legendary in layers, for a few dollars at most. Compare them at about 90 pixels beside today's cards
   (`art-upload.ts --local`). GPT Image is the one to beat. If neither gives clean layers, Qwen-Image-Layered (open,
   Apache 2.0) splits a finished picture into them.
3. **Before paying for more**, read on the provider's own pages that its terms allow use in a game, that it can deliver
   transparent layers, and today's price.
4. **The owner agrees a cap for the whole set**, having seen the trial. Only then is a group painted.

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

1. **Image files.** `direction.json`'s `medium` is `"webp"`, so `check` holds `done` to the list of
   delivered files (`apps/web/src/cards/art/files.json`).
2. **They move.** A picture is delivered flat and in layers, and the client gives the layers their parallax and motion
   (`ART.md`, A delivery in layers). `check` refuses an Epic, Legendary or Mythic, or a token printed as one, that is
   `done` without its layers. They are optional for the rest.
3. **The style is close to Hearthstone's.** `style` says it in words of its own, because a prompt names no other game and
   no artist, and no picture copies one of theirs.
4. **No separate Radiant pictures.**
5. **Big subject on a lighter backdrop (issue #10193).** About 40 Hearthstone cards read brighter (0.38 to
   0.45 lightness, 3 to 17% near-black) than 14 drone cards (0.24 to 0.28, 33 to 35% near-black), so `style`
   asks for a mid-tone or light opposing backdrop, brightest behind the head, near-black for accents only,
   and one brightest accent near the face or hands; `composition` keeps the focal point in the middle half
   while the body fills about four fifths. A set's `looks` entry wins where it says otherwise: Meditative
   keeps its small subject in a large space, and Stinkyscape keeps its black and slate with a pool of light
   behind the subject.

Two kinds of picture follow the game's state, and stay drawn whatever is delivered: a launched or Dormant Starship is
drawn from its pieces, and a Drone Battleship in play stacks its layers into one ship.

## Not here

Alternate art. Its briefs are the tables of issues #3398 (Core), #3388 (Classic), #3396 (Classic+), #3404
(Meditative), #3397 (Meditative+ and Training Grounds), and #3394 and #3406 (Stinkyscape).
