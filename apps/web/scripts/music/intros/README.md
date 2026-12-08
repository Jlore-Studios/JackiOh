# Card intros

One module per family of card intros (R1352, R5827000, R5825000). Each Legendary and Mythic
card, and every token printed Legendary or Mythic, has an intro of its own: a score per card in
its family's own idiom, which R5825000 lists family by family, derived from its id and set, played once, with one intro per card
and the length limits and loudness below. `index.mjs` holds the families together and the
length limits; `tracks.mjs` only lists the tracks.

## Import graph

`index` → `families` → `orchestral` → `styles` → `gestures` → `compose`/`theory`, plus
`index` → `gestures` for the set glint and `cards` for the rows. Families never import
`index`, so there are no cycles.

- `index.mjs`: the length limits (`INTRO_TAIL_S`, `INTRO_FADE_S`, `INTRO_SPAN_S`,
  `INTRO_LEGENDARY_MAX_S`, `INTRO_MYTHIC_MIN_S`, `INTRO_MAX_S`, `INTRO_LIMITS`), the two
  sameness shares (`INTRO_ORCHESTRAL_MAX_SHARE`, `INTRO_MOTIF_MAX_SHARE`), `introSpec`,
  `cardIntro`, the families (`INTRO_FAMILIES`), the rows (`INTRO_CARDS`, in catalog order)
  and the tracks (`INTRO_TRACKS`).
- `gestures.mjs`: the riser, the Mythic motif (`MYTHIC_MOTIF_CONTOURS`), the full
  ensemble, the ending and the set glint, as helpers a family may use if it wants to.
- `styles.mjs`: `INTRO_STYLES`, the orchestral wrapper's accompaniment.
- `orchestral.mjs`: `orchestralIntro(s)`, R2722000's fanfare around the melody, which only
  the epic station builds with.
- `families/<family>.mjs`: one file per family, holding its palette, its descriptors and its
  build. A family of several sub-styles keeps them in `families/<family>/_<sub>.mjs` (human),
  and a part that kept a folder of its own puts its families there (`families/spells/`,
  `families/units/`); a module whose name starts with an underscore is a helper, no family.
- `cards/<family>.mjs`: the `INTRO_CARDS` rows grouped by the family they resolve to.
  Cards no tag gives a family are in `cards/unit.mjs`, `cards/spell.mjs`,
  `cards/field-spell.mjs`, `cards/trap.mjs` and `cards/field-trap.mjs`, each naming a family of
  a folder (`families/spells/` or `families/units/`) chosen by hand, its comment saying why; one
  given an existing family is in that family's file. The `Plagiarized` cards go in
  `cards/plagiarized.mjs`. Each row names its family in an explicit `family` field.

## The `FAMILY` contract

Each `families/<family>.mjs` exports `FAMILY`:

- `id`: the family's name, which its cards' rows name in `family`.
- `palette`: at least the `modes`, `feel`, `style` and `center` the derivation reads
  (each family's forces: a lead, a second, a bass and a color, the accompaniment `style`,
  the modes it may take, its `feel` for how fast, and the MIDI note its melody centers
  on). The old `INTRO_PALETTES` doc above the palettes describes every field.
- optional `paletteOf(card)`: a card's own palette when one family covers two
  (`plagiarized` keeps the unit palette, and a Spell takes the sparkle one).
- `descriptors`: what the sameness check reads: the opening gesture, the ending gesture,
  the accompaniment style, the meters and the forces.
- `build(s)`: how the family builds an intro from the card's facts, returning `{ song }`
  with `song.id === s.track`.

## The facts and what `cardIntro` enforces

`introSpec` derives from the card and its `tune`: the family, track, seed, tune and
limits, the palette (with the family's alternates and the tune's laid over it), the
tonic, mode, tempo, meter, bars, progression, melody, whether it is Mythic, the set's
glint and the tune's extra. It throws when the melody does not fill its bars, the
progression has the wrong bar count, or its music runs outside `INTRO_SPAN_S`.

`cardIntro` builds the family's score, then throws when the build changes the track id
or leaves body beats; sets the fade (`post.fadeOutS`) and the loudness over the file
(`post.loudnessOverFile`), in that order; throws when a Legendary's file runs past
`INTRO_LEGENDARY_MAX_S` or a Mythic's outside `INTRO_MYTHIC_MIN_S` to `INTRO_MAX_S`; and
returns the song with its `INTRO_TAIL_S` ring-out. What stays: one intro per card
(R1352), the length limits (a Legendary's file at most 9 s, a Mythic's from 9.25 s to 12
s, its music at least 3 s) and the loudness over the file, all applied by `cardIntro`.

## Adding a card

A Legendary or Mythic added to a set that ships needs its row in
`intros/cards/<family>.mjs` (its facts as the catalog printed them, a `family` naming
its family, and a `tune` if it is hand-tuned), its `intro` in `music-cards.json`, a
render and a license row: `music-assets.test.ts` refuses a shipped one without them. A
new set also joins `INTRO_CARD_SETS`, `INTRO_SETS` and `INTRO_SET_GLINT`.

## Adding a family

A family joins `INTRO_FAMILIES` in `index.mjs` and R5825000's list in the same change, with
descriptors no other family with intros shares (opening, ending and accompaniment) and a test
that holds its score to them. `src/net/intro-sameness.test.ts` (R5827000, R5825000) fails when
two families share all three, when more than a quarter of the intros use the orchestral wrapper
or quote the motif, or when a family that is not orchestral opens with the timpani riser.
