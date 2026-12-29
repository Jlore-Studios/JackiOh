# Music sources and licenses

Every music track the client plays, where it came from, and what may be done with it (SPEC §10.11
"Music", R631; issue #51). `apps/web/scripts/gen-music.mjs` renders them, and `gen:music --check`
holds the files to their scores and to the size cap.

## How the music was made

#51 asked for free AI-generated music with a license that permits use in the game, and failing
that, royalty-free music fetched from a source that permits it. The music here is the first kind,
and needs no outside license:

- **Composition.** The implementing agent (Claude, Anthropic's model, working as this repository's
  builder) composed every track as code, in `apps/web/scripts/music/tracks.mjs` (card intros in `apps/web/scripts/music/intros/`), on the toolkit in
  `compose.mjs` and `theory.mjs`: keys, tempos, chord progressions, arrangements, and melodies, the
  station tracks' on one shared motif. No recording or sample was taken from another work, and no
  melody either, save the five public-domain phrases the Plagiarized card intros quote (below). A melody's
  ornaments and fills come from a seeded generator, so the same score always renders the same
  music.
- **Instruments.** FluidSynth renders the scores with the FluidR3 General MIDI SoundFont (license
  below). The SoundFont supplies the instrument samples; the rendered audio holds no copy of the
  SoundFont itself.
- **Encoding.** ffmpeg encodes each track to AAC-LC in an M4A file, at 44.1 kHz stereo and 80 kbps.
  Loop points live in `apps/web/src/audio/music-manifest.json`, not at the file's end.
- **Card intros** (R1352, issue #547). Each Legendary and Mythic card, and each token printed
  Legendary or Mythic, has a few bars of its own (`intro-<card id>`), composed the same way: the
  motif per card, derived from its id, set and tags, and hand-tuned for the Mythics (from their
  themes, retired since R822000) and the best-known Legendaries. Each is a sting that plays once and ends on a faded tail.
  R2722000 (issue #2722) makes each an orchestral fanfare around that motif: a riser (timpani, cymbal and tremolo
  strings swelling into the first downbeat), the full ensemble under the melody (brass doubling it, tremolo strings,
  a trombone on the bass, an orchestra hit and a crash), and an ending, the tonic struck by everything and held. A
  Mythic adds its own motif, picked by its id and stated by the brass and a choir, so it runs longer than every
  Legendary's. Every instrument is FluidR3's: no new SoundFont or sample set.
  R5825000 (issue #5825) retires that shared fanfare: each intro is now composed in its family's own idiom (a
  western, a music box, a horror sting, a church hymn and the rest, `apps/web/scripts/music/intros/families/`),
  and only the families that call for it quote the motif or use the orchestra. The Plagiarized family (R5833002)
  quotes, as notes written into its score, an eight-beat phrase of one of five public-domain works: Beethoven's
  "Ode to Joy" and the opening of his Fifth Symphony, "Twinkle, Twinkle, Little Star", "Frère Jacques" and the
  ground of Pachelbel's Canon. All five are centuries old and out of copyright; no recording of them was used.
- **Further station tracks.** Past each station's first track, the in-game tracks were auditioned:
  the agent composed candidates from different corners of each station's genre
  (`gen-music.mjs --candidates`), the owner kept some and asked for changes to others, and the kept
  scores moved into `tracks.mjs`. They are made the same way as every other track.

Rejected sources:

- **Open-source music models.** MusicGen's weights are CC-BY-NC 4.0, which does not permit
  commercial use. They also cannot share one motif across tracks.
- **Stock royalty-free tracks.** The issue asks for one recurring motif and instrument palette
  across all of them, which separate stock pieces cannot give.

**License of the tracks:** they belong to the project, like the rest of this repository. No
attribution is required when they play in the game.

## Tracks

| Track | File | What it is | Length |
| --- | --- | --- | --- |
| `menu` | `apps/web/public/audio/music/menu.m4a` | Main menu theme: the JackiOh motif in full, flute and oboe over lute, harp, strings and horns | 160.0 s |
| `tavern-1` | `apps/web/public/audio/music/tavern-1.m4a` | Tavern in-game track 1 (D major): flute and fiddle, lute, harp, hand percussion, with a tense passage in D minor on tremolo strings | 160.6 s |
| `tavern-2` | `apps/web/public/audio/music/tavern-2.m4a` | Tavern in-game track 2, a sea shanty in 6/8 (D minor): accordion calls the theme, voices answer, stomps, a storm before the last chorus | 147.5 s |
| `tavern-3` | `apps/web/public/audio/music/tavern-3.m4a` | Tavern in-game track 3, a caravanserai (E phrygian dominant): sitar, shanai, oud-like guitar, darbuka, a pedal passage on tremolo strings | 151.2 s |
| `tavern-danger` | `apps/web/public/audio/music/tavern-danger.m4a` | Tavern low-health track (D minor): faster, cello pulse, busier percussion | 123.5 s |
| `tavern-start` | `apps/web/public/audio/music/tavern-start.m4a` | Tavern match-start sting | 10.0 s |
| `edm-1` | `apps/web/public/audio/music/edm-1.m4a` | EDM in-game track 1 (D minor): saw lead, square plucks, pads, side-chained bass | 131.5 s |
| `edm-2` | `apps/web/public/audio/music/edm-2.m4a` | EDM in-game track 2, liquid drum & bass (F minor): broken beat, detuned reese bass, electric piano, pads | 126.3 s |
| `edm-3` | `apps/web/public/audio/music/edm-3.m4a` | EDM in-game track 3, synthwave (E minor): gated snare, octave synth bass, polysynth, synth-brass lead | 132.7 s |
| `edm-4` | `apps/web/public/audio/music/edm-4.m4a` | EDM in-game track 4, halftime (C minor): wobbling growl bass, sub, bells, orchestra hits | 126.9 s |
| `edm-5` | `apps/web/public/audio/music/edm-5.m4a` | EDM in-game track 5, orchestral trap (G harmonic minor): 808 kit and gliding bass, flute, bells, pizzicato | 126.9 s |
| `edm-danger` | `apps/web/public/audio/music/edm-danger.m4a` | EDM low-health track (A minor): faster, rolling bass, busier hats | 127.4 s |
| `edm-start` | `apps/web/public/audio/music/edm-start.m4a` | EDM match-start sting | 8.9 s |
| `lofi-1` | `apps/web/public/audio/music/lofi-1.m4a` | Lo-fi in-game track 1 (F major): electric piano, vibraphone, brushed drums, tape wow and crackle | 132.3 s |
| `lofi-2` | `apps/web/public/audio/music/lofi-2.m4a` | Lo-fi in-game track 2 (B-flat major) | 126.3 s |
| `lofi-3` | `apps/web/public/audio/music/lofi-3.m4a` | Lo-fi in-game track 3, boom-bap (E dorian): chopped organ stabs, hard swung drums, jazz guitar, alto sax | 126.3 s |
| `lofi-4` | `apps/web/public/audio/music/lofi-4.m4a` | Lo-fi in-game track 4, rain (D-flat lydian): kalimba, music box, celesta over pads, mostly drumless | 126.9 s |
| `lofi-5` | `apps/web/public/audio/music/lofi-5.m4a` | Lo-fi in-game track 5, vapor (A-flat major): FM electric piano, synth pads, a slow deep tape wow | 126.6 s |
| `lofi-6` | `apps/web/public/audio/music/lofi-6.m4a` | Lo-fi in-game track 6, bossa (G major): nylon guitar on the bossa rhythm, rim clave, soft flute and clarinet | 133.5 s |
| `lofi-7` | `apps/web/public/audio/music/lofi-7.m4a` | Lo-fi in-game track 7, jazzhop (E-flat major): acoustic piano ninths, walking upright, tenor sax | 134.4 s |
| `lofi-danger` | `apps/web/public/audio/music/lofi-danger.m4a` | Lo-fi low-health track (F minor): muted trumpet, a low pulse | 123.5 s |
| `lofi-start` | `apps/web/public/audio/music/lofi-start.m4a` | Lo-fi match-start sting | 11.3 s |
| `epic-1` | `apps/web/public/audio/music/epic-1.m4a` | Epic Orchestral in-game track 1 (D minor): string ostinato, horns, choir, timpani | 134.4 s |
| `epic-2` | `apps/web/public/audio/music/epic-2.m4a` | Epic Orchestral in-game track 2, a battle in 5/4 (E minor): taiko, staccato strings, horn calls, choir | 130.8 s |
| `epic-3` | `apps/web/public/audio/music/epic-3.m4a` | Epic Orchestral in-game track 3, a requiem (C phrygian): choir, church organ, trombone and tuba, bells | 136.8 s |
| `epic-danger` | `apps/web/public/audio/music/epic-danger.m4a` | Epic Orchestral low-health track (D minor): driving ostinato, brass, timpani | 123.5 s |
| `epic-start` | `apps/web/public/audio/music/epic-start.m4a` | Epic Orchestral match-start sting | 10.7 s |
| `victory` | `apps/web/public/audio/music/victory.m4a` | Victory sting and results loop | 29.9 s |
| `defeat` | `apps/web/public/audio/music/defeat.m4a` | Defeat sting and results loop | 40.2 s |
| `draw` | `apps/web/public/audio/music/draw.m4a` | Draw sting and results loop | 34.9 s |
| `bg-tavern-1` | `apps/web/public/audio/music/bg-tavern-1.m4a` | Battlegrounds tavern 1 (G major, 4/4 at 100): clarinet over a fingerpicked guitar, then fiddle, then flute and cello; its late-round stem in G minor | 160.8 s |
| `bg-tavern-2` | `apps/web/public/audio/music/bg-tavern-2.m4a` | Battlegrounds tavern 2 (D mixolydian, a slow jig in 6/8): flute and harp, then fiddle, strummed guitar and frame drum; its late-round stem in D minor | 140.6 s |
| `bg-tavern-3` | `apps/web/public/audio/music/bg-tavern-3.m4a` | Battlegrounds tavern 3 (A major, a jazz waltz at 112): vibraphone, accordion and clarinet over upright bass and brushes; its late-round stem in A minor | 135.8 s |
| `bg-combat-1` | `apps/web/public/audio/music/bg-combat-1.m4a` | Battlegrounds combat 1 (D minor, a reel at 152), five stems: banjo and stomps, bass and guitar, fiddle, brass, and tremolo strings for a close fight | 114.8 s |
| `bg-combat-2` | `apps/web/public/audio/music/bg-combat-2.m4a` | Battlegrounds combat 2 (E minor, 4/4 at 132 on 3+3+2), five stems: low strings and taiko, driving strings, horns, trumpets and choir, and a tense high line | 129.4 s |
| `bg-combat-3` | `apps/web/public/audio/music/bg-combat-3.m4a` | Battlegrounds combat 3 (A minor, a tarantella in 12/8 at 132), five stems: pizzicato, bass and guitar, clarinet, violin and brass, and a tense pulse | 129.4 s |
| `bg-won` | `apps/web/public/audio/music/bg-won.m4a` | Battlegrounds sting: a fight won (D major) | 5.4 s |
| `bg-lost` | `apps/web/public/audio/music/bg-lost.m4a` | Battlegrounds sting: a fight lost (D minor) | 7.1 s |
| `bg-out` | `apps/web/public/audio/music/bg-out.m4a` | Battlegrounds sting: knocked out (D minor, bells, horn and choir) | 9.1 s |
| `bg-first` | `apps/web/public/audio/music/bg-first.m4a` | Battlegrounds sting: first place (D major, the JackiOh motif as a fanfare) | 10.7 s |
| `intro-core-052` | `apps/web/public/audio/music/intro-core-052.m4a` | Intro of #52 Silly Silas (Legendary): bassoon, pizzicato, tuba, F major, 4/4 at 126 | 6.9 s |
| `intro-core-083` | `apps/web/public/audio/music/intro-core-083.m4a` | Intro of #83 Transmogulate (Legendary): celesta, strings, cello, A-flat lydian, 4/4 at 104 | 8.1 s |
| `intro-core-085` | `apps/web/public/audio/music/intro-core-085.m4a` | Intro of #85 Unlicensed Experimentation (Legendary): whistle, string tremolo, contrabass, G-flat phrygian, 4/4 at 100 | 8.4 s |
| `intro-core-087` | `apps/web/public/audio/music/intro-core-087.m4a` | Intro of #87 Pocket Chaos (Legendary): xylophone, calliope, tuba, B harmonic minor, 4/4 at 138 | 6.4 s |
| `intro-core-092` | `apps/web/public/audio/music/intro-core-092.m4a` | Intro of #92 Felinor Fiender (Legendary): pizzicato, strings, D dorian, 4/4 at 116 | 7.4 s |
| `intro-core-093` | `apps/web/public/audio/music/intro-core-093.m4a` | Intro of #93 Combo-Index (Legendary): vibraphone, choir, cello, E major, 4/4 at 112 | 7.6 s |
| `intro-core-095` | `apps/web/public/audio/music/intro-core-095.m4a` | Intro of #95 Call to Chaos (Core Edition) (Legendary): calliope, xylophone, tuba, C mixolydian, 4/4 at 138 | 6.4 s |
| `intro-core-096` | `apps/web/public/audio/music/intro-core-096.m4a` | Intro of #96 My Pawn (Mythic): pizzicato, harpsichord, bassoon, E harmonic minor, 4/4 at 104 | 10.4 s |
| `intro-core-097` | `apps/web/public/audio/music/intro-core-097.m4a` | Intro of #97 Zephrys (Mythic): flute, string tremolo, fretless bass, F lydian, 4/4 at 96 | 11.2 s |
| `intro-core-098` | `apps/web/public/audio/music/intro-core-098.m4a` | Intro of #98 Heroic Power (Mythic): trumpet, horn, contrabass, C major, 4/4 at 96 | 11.2 s |
| `intro-core-099` | `apps/web/public/audio/music/intro-core-099.m4a` | Intro of #99 Craft a Card (Mythic): kalimba, marimba, pizzicato, G major, 4/4 at 108 | 10.1 s |
| `intro-core-100` | `apps/web/public/audio/music/intro-core-100.m4a` | Intro of #100 Ceaseless Void (Mythic): celesta, choir, contrabass, C phrygian, 4/4 at 112 | 9.8 s |
| `intro-classic-004` | `apps/web/public/audio/music/intro-classic-004.m4a` | Intro of Classic #4 Palantir (Legendary): synth brass, strings, contrabass, B dorian, 4/4 at 107 | 7.9 s |
| `intro-classic-007` | `apps/web/public/audio/music/intro-classic-007.m4a` | Intro of Classic #7 InfiniScepter (Legendary): oboe, choir, cello, B lydian, 3/4 at 118 | 7.3 s |
| `intro-classic-009` | `apps/web/public/audio/music/intro-classic-009.m4a` | Intro of Classic #9 Income Tax (Legendary): muted trumpet, strings, tuba, G harmonic minor, 4/4 at 116 | 7.4 s |
| `intro-classic-028` | `apps/web/public/audio/music/intro-classic-028.m4a` | Intro of Classic #28 Second Wind (Legendary): clarinet, choir, cello, G lydian, 4/4 at 105 | 8.1 s |
| `intro-classic-033` | `apps/web/public/audio/music/intro-classic-033.m4a` | Intro of Classic #33 Joro (Legendary): harpsichord, pizzicato, cello, D-flat harmonic minor, 4/4 at 108 | 7.9 s |
| `intro-classic-044` | `apps/web/public/audio/music/intro-classic-044.m4a` | Intro of Classic #44 Back from the GY (Legendary): flute, strings, cello, D major, 3/4 at 142 | 6.3 s |
| `intro-classic-045` | `apps/web/public/audio/music/intro-classic-045.m4a` | Intro of Classic #45 Nature Titan (Legendary): horn, strings, contrabass, E-flat mixolydian, 4/4 at 96 | 8.7 s |
| `intro-classic-056` | `apps/web/public/audio/music/intro-classic-056.m4a` | Intro of Classic #56 Spell Tyrant (Legendary): trombone, organ, contrabass, B-flat minor, 4/4 at 104 | 8.1 s |
| `intro-classic-080` | `apps/web/public/audio/music/intro-classic-080.m4a` | Intro of Classic #80 BOOM! Big Max (Legendary): trumpet, brass, contrabass, D harmonic minor, 4/4 at 120 | 7.2 s |
| `intro-classic-085` | `apps/web/public/audio/music/intro-classic-085.m4a` | Intro of Classic #85 King Wagtoggle (Legendary): trumpet, strings, contrabass, D major, 4/4 at 112 | 7.6 s |
| `intro-classic-090` | `apps/web/public/audio/music/intro-classic-090.m4a` | Intro of Classic #90 In Too Deep (Mythic): vibraphone, halo pad, fretless bass, E-flat lydian, 4/4 at 100 | 10.8 s |
| `intro-classicplus-012` | `apps/web/public/audio/music/intro-classicplus-012.m4a` | Intro of Classic+ #12 The Mother Pancake (Legendary): trumpet, brass, tuba, B-flat major, 4/4 at 108 | 7.9 s |
| `intro-classicplus-012-1` | `apps/web/public/audio/music/intro-classicplus-012-1.m4a` | Intro of Classic+ #12.1 Devour (token printed Legendary): trumpet, horn, tuba, B-flat minor, 4/4 at 129 | 6.8 s |
| `intro-classicplus-012-2` | `apps/web/public/audio/music/intro-classicplus-012-2.m4a` | Intro of Classic+ #12.2 Death Boil (token printed Legendary): trumpet, trombone, tuba, A harmonic minor, 4/4 at 126 | 6.9 s |
| `intro-classicplus-012-3` | `apps/web/public/audio/music/intro-classicplus-012-3.m4a` | Intro of Classic+ #12.3 Fluffy Grip (token printed Legendary): trumpet, horn, tuba, A-flat mixolydian, 4/4 at 106 | 8.0 s |
| `intro-classicplus-012-4` | `apps/web/public/audio/music/intro-classicplus-012-4.m4a` | Intro of Classic+ #12.4 Powder Spray (token printed Legendary): trumpet, brass, tuba, E mixolydian, 4/4 at 128 | 6.8 s |
| `intro-classicplus-012-5` | `apps/web/public/audio/music/intro-classicplus-012-5.m4a` | Intro of Classic+ #12.5 Anti-Waffle Shell (token printed Legendary): trumpet, brass, tuba, F lydian, 4/4 at 115 | 7.5 s |
| `intro-classicplus-012-6` | `apps/web/public/audio/music/intro-classicplus-012-6.m4a` | Intro of Classic+ #12.6 Frozen Wastes (token printed Legendary): trumpet, brass, tuba, B-flat minor, 4/4 at 117 | 7.4 s |
| `intro-classicplus-012-7` | `apps/web/public/audio/music/intro-classicplus-012-7.m4a` | Intro of Classic+ #12.7 Legion of the Hungry (token printed Legendary): trumpet, brass, tuba, A mixolydian, 4/4 at 126 | 6.9 s |
| `intro-classicplus-012-8` | `apps/web/public/audio/music/intro-classicplus-012-8.m4a` | Intro of Classic+ #12.8 Frostspatula (token printed Legendary): trumpet, trombone, tuba, G-flat mixolydian, 4/4 at 119 | 7.3 s |
| `intro-classicplus-013` | `apps/web/public/audio/music/intro-classicplus-013.m4a` | Intro of Classic+ #13 Mommy Barker (Legendary): trumpet, brass, tuba, D-flat mixolydian, 4/4 at 122 | 7.1 s |
| `intro-classicplus-019` | `apps/web/public/audio/music/intro-classicplus-019.m4a` | Intro of Classic+ #19 League of Losers (Legendary): synth brass, strings, synth bass, A minor, 4/4 at 104 | 8.1 s |
| `intro-classicplus-019-1` | `apps/web/public/audio/music/intro-classicplus-019-1.m4a` | Intro of Classic+ #19.1 Top Loser (token printed Legendary): trombone, strings, tuba, A minor, 4/4 at 100 | 8.4 s |
| `intro-classicplus-019-2` | `apps/web/public/audio/music/intro-classicplus-019-2.m4a` | Intro of Classic+ #19.2 Jungle Loser (token printed Legendary): pan flute, marimba, double bass, A dorian, 4/4 at 120 | 7.2 s |
| `intro-classicplus-019-3` | `apps/web/public/audio/music/intro-classicplus-019-3.m4a` | Intro of Classic+ #19.3 Mid Loser (token printed Legendary): square lead, polysynth, synth bass, A minor, 4/4 at 128 | 6.8 s |
| `intro-classicplus-019-4` | `apps/web/public/audio/music/intro-classicplus-019-4.m4a` | Intro of Classic+ #19.4 Support Loser (token printed Legendary): flute, choir, cello, A dorian, 4/4 at 100 | 8.4 s |
| `intro-classicplus-019-5` | `apps/web/public/audio/music/intro-classicplus-019-5.m4a` | Intro of Classic+ #19.5 Bot Loser (token printed Legendary): saw lead, square lead, synth bass, A minor, 4/4 at 140 | 6.3 s |
| `intro-classicplus-027` | `apps/web/public/audio/music/intro-classicplus-027.m4a` | Intro of Classic+ #27 Zephrys Zealotism (Mythic): pan flute, organ, contrabass, D dorian, 4/4 at 104 | 10.4 s |
| `intro-classicplus-029` | `apps/web/public/audio/music/intro-classicplus-029.m4a` | Intro of Classic+ #29 Portal to the Past (Mythic): music box, strings, cello, B-flat major, 4/4 at 100 | 10.8 s |
| `intro-classicplus-035` | `apps/web/public/audio/music/intro-classicplus-035.m4a` | Intro of Classic+ #35 Rollback (Legendary): flute, strings, cello, D dorian, 4/4 at 107 | 7.9 s |
| `intro-classicplus-037` | `apps/web/public/audio/music/intro-classicplus-037.m4a` | Intro of Classic+ #37 Wardrum (Legendary): horn, strings, contrabass, D minor, 4/4 at 108 | 7.9 s |
| `intro-classicplus-042` | `apps/web/public/audio/music/intro-classicplus-042.m4a` | Intro of Classic+ #42 KY's Test (Legendary): tubular bells, celesta, fretless bass, A-flat major, 4/4 at 108 | 7.9 s |
| `intro-classicplus-042-1` | `apps/web/public/audio/music/intro-classicplus-042-1.m4a` | Intro of Classic+ #42.1 KY's Gift (token printed Legendary): vibraphone, celesta, fretless bass, E-flat lydian, 4/4 at 110 | 7.7 s |
| `intro-classicplus-043` | `apps/web/public/audio/music/intro-classicplus-043.m4a` | Intro of Classic+ #43 AI Slop (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 128 | 6.8 s |
| `intro-classicplus-046` | `apps/web/public/audio/music/intro-classicplus-046.m4a` | Intro of Classic+ #46 Felinor Flagbearer (Legendary): pizzicato, strings, E harmonic minor, 4/4 at 129 | 6.8 s |
| `intro-classicplus-046-1` | `apps/web/public/audio/music/intro-classicplus-046-1.m4a` | Intro of Classic+ #46.1 Felinor Flagbearer Prime (token printed Legendary): pizzicato, strings, A major, 4/4 at 149 | 6.0 s |
| `intro-classicplus-047` | `apps/web/public/audio/music/intro-classicplus-047.m4a` | Intro of Classic+ #47 Jogg's Box (Legendary): music box, strings, cello, G major, 4/4 at 112 | 7.6 s |
| `intro-classicplus-048` | `apps/web/public/audio/music/intro-classicplus-048.m4a` | Intro of Classic+ #48 Jlockeed's Lobbyist (Legendary): synth brass, strings, contrabass, E minor, 4/4 at 107 | 7.9 s |
| `intro-classicplus-065-4` | `apps/web/public/audio/music/intro-classicplus-065-4.m4a` | Intro of Classic+ #65.4 Golden Grape (token printed Legendary): marimba, kalimba, double bass, G-flat major, 4/4 at 141 | 6.3 s |
| `intro-classicplus-065-5` | `apps/web/public/audio/music/intro-classicplus-065-5.m4a` | Intro of Classic+ #65.5 Mythic Grape (token printed Mythic): marimba, kalimba, double bass, D lydian, 4/4 at 112 | 9.8 s |
| `intro-classicplus-073` | `apps/web/public/audio/music/intro-classicplus-073.m4a` | Intro of Classic+ #73 Call to Chaos (Classic Edition) (Legendary): square lead, xylophone, tuba, E harmonic minor, 4/4 at 144 | 6.2 s |
| `intro-classicplus-073-1` | `apps/web/public/audio/music/intro-classicplus-073-1.m4a` | Intro of Classic+ #73.1 Classic Golem (token printed Legendary): tuba, trombone, contrabass, B-flat minor, 4/4 at 129 | 6.8 s |
| `intro-classicplus-074` | `apps/web/public/audio/music/intro-classicplus-074.m4a` | Intro of Classic+ #74 Twice Forward One Step Backwards (Mythic): clarinet, pizzicato, bassoon, A minor, 3/4 at 132 | 9.4 s |
| `intro-classicplus-075` | `apps/web/public/audio/music/intro-classicplus-075.m4a` | Intro of Classic+ #75 J-lease J-Jungle EX-plorer (Legendary): pan flute, marimba, double bass, F mixolydian, 4/4 at 120 | 7.2 s |
| `intro-classicplus-075-1` | `apps/web/public/audio/music/intro-classicplus-075-1.m4a` | Intro of Classic+ #75.1 J-lease J-Jungle EX-plorer Pack (token printed Legendary): celesta, strings, cello, G dorian, 4/4 at 110 | 7.7 s |
| `intro-classicplus-078` | `apps/web/public/audio/music/intro-classicplus-078.m4a` | Intro of Classic+ #78 Claude's Datacenter (Legendary): FM piano, warm pad, synth bass, C dorian, 4/4 at 116 | 7.4 s |
| `intro-meditative-007` | `apps/web/public/audio/music/intro-meditative-007.m4a` | Intro of Meditative #7 Introspection (Legendary): pan flute, choir, cello, F lydian, 4/4 at 100 | 8.4 s |
| `intro-meditative-008` | `apps/web/public/audio/music/intro-meditative-008.m4a` | Intro of Meditative #8 Reach the Summit (Mythic): pan flute, strings, contrabass, D major, 4/4 at 108 | 10.1 s |
| `intro-meditative-011` | `apps/web/public/audio/music/intro-meditative-011.m4a` | Intro of Meditative #11 Double Header (Legendary): oboe, choir, cello, E-flat major, 4/4 at 104 | 8.1 s |
| `intro-meditative-017` | `apps/web/public/audio/music/intro-meditative-017.m4a` | Intro of Meditative #17 True Craft a Card (Mythic): dulcimer, marimba, pizzicato, A major, 4/4 at 112 | 9.8 s |
| `intro-meditative-020` | `apps/web/public/audio/music/intro-meditative-020.m4a` | Intro of Meditative #20 Aestheticize the Game (Mythic): flute, harp, cello, E-flat major, 3/4 at 112 | 10.8 s |
| `intro-meditative-026` | `apps/web/public/audio/music/intro-meditative-026.m4a` | Intro of Meditative #26 Alternate Fate (Legendary): clarinet, choir, cello, E lydian, 3/4 at 116 | 7.4 s |
| `intro-meditative-039-4` | `apps/web/public/audio/music/intro-meditative-039-4.m4a` | Intro of Meditative #39.4 Red Jade (token printed Mythic): dulcimer, strings, double bass, D dorian, 4/4 at 124 | 10.9 s |
| `intro-meditative-039-5` | `apps/web/public/audio/music/intro-meditative-039-5.m4a` | Intro of Meditative #39.5 Jade Beauty (token printed Mythic): dulcimer, strings, double bass, G-flat dorian, 4/4 at 111 | 9.8 s |
| `intro-meditative-040` | `apps/web/public/audio/music/intro-meditative-040.m4a` | Intro of Meditative #40 Feng Shui (Legendary): dulcimer, strings, double bass, G major, 4/4 at 104 | 8.1 s |
| `intro-meditative-042` | `apps/web/public/audio/music/intro-meditative-042.m4a` | Intro of Meditative #42 CN Flea Market (Legendary): dulcimer, xylophone, double bass, C major, 4/4 at 124 | 7.0 s |
| `intro-meditative-045` | `apps/web/public/audio/music/intro-meditative-045.m4a` | Intro of Meditative #45 Knowledge Breaker (Legendary): dulcimer, strings, double bass, E dorian, 3/4 at 145 | 6.2 s |
| `intro-meditative-045-1` | `apps/web/public/audio/music/intro-meditative-045-1.m4a` | Intro of Meditative #45.1 Knowledge Breaker Prime (token printed Legendary): dulcimer, strings, double bass, C dorian, 3/4 at 118 | 7.3 s |
| `intro-meditative-047` | `apps/web/public/audio/music/intro-meditative-047.m4a` | Intro of Meditative #47 饕餮 (Legendary): tuba, trombone, contrabass, C phrygian, 4/4 at 100 | 8.4 s |
| `intro-meditative-049` | `apps/web/public/audio/music/intro-meditative-049.m4a` | Intro of Meditative #49 YileGPT (Mythic): square lead, polysynth, synth bass, E dorian, 4/4 at 120 | 11.2 s |
| `intro-meditative-049-1` | `apps/web/public/audio/music/intro-meditative-049-1.m4a` | Intro of Meditative #49.1 YileGPT Prime (token printed Mythic): saw lead, polysynth, synth bass, E minor, 4/4 at 140 | 9.8 s |
| `intro-meditative-049-2` | `apps/web/public/audio/music/intro-meditative-049-2.m4a` | Intro of Meditative #49.2 Yile's Virus (token printed Mythic): square lead, polysynth, synth bass, F phrygian, 4/4 at 132 | 10.3 s |
| `intro-meditative-049-3` | `apps/web/public/audio/music/intro-meditative-049-3.m4a` | Intro of Meditative #49.3 AI Girlfriend (token printed Mythic): electric piano, vibraphone, fingered bass, C major, 4/4 at 100 | 10.8 s |
| `intro-meditative-051` | `apps/web/public/audio/music/intro-meditative-051.m4a` | Intro of Meditative #51 Devin Bot (Legendary): square lead, polysynth, synth bass, F dorian, 4/4 at 132 | 6.7 s |
| `intro-meditative-063` | `apps/web/public/audio/music/intro-meditative-063.m4a` | Intro of Meditative #63 Skull of J'Nari (Legendary): oboe, choir, cello, B major, 3/4 at 127 | 6.9 s |
| `intro-meditative-065` | `apps/web/public/audio/music/intro-meditative-065.m4a` | Intro of Meditative #65 Keymaster Keenus (Legendary): trumpet, strings, contrabass, G major, 4/4 at 112 | 7.6 s |
| `intro-meditative-071` | `apps/web/public/audio/music/intro-meditative-071.m4a` | Intro of Meditative #71 Pareto Optimality (Mythic): piccolo, pizzicato, F harmonic minor, 4/4 at 120 | 11.2 s |
| `intro-meditative-071-1` | `apps/web/public/audio/music/intro-meditative-071-1.m4a` | Intro of Meditative #71.1 The Cane (token printed Mythic): dulcimer, strings, double bass, F dorian, 4/4 at 116 | 9.5 s |
| `intro-meditative-075` | `apps/web/public/audio/music/intro-meditative-075.m4a` | Intro of Meditative #75 Ever Growing Tree (Legendary): flute, choir, cello, A-flat major, 4/4 at 102 | 8.3 s |
| `intro-meditative-079` | `apps/web/public/audio/music/intro-meditative-079.m4a` | Intro of Meditative #79 Touched by KY (Legendary): vibraphone, celesta, fretless bass, D-flat lydian, 4/4 at 99 | 8.5 s |
| `intro-meditative-080` | `apps/web/public/audio/music/intro-meditative-080.m4a` | Intro of Meditative #80 Aluneth (Legendary): flute, choir, cello, A major, 4/4 at 100 | 8.4 s |
| `intro-meditative-086` | `apps/web/public/audio/music/intro-meditative-086.m4a` | Intro of Meditative #86 Mayor Medinamogger (Legendary): trumpet, strings, contrabass, D-flat dorian, 4/4 at 117 | 7.4 s |
| `intro-meditative-087` | `apps/web/public/audio/music/intro-meditative-087.m4a` | Intro of Meditative #87 Tatches the Totem (Legendary): dulcimer, strings, double bass, G-flat dorian, 3/4 at 134 | 6.6 s |
| `intro-meditative-095` | `apps/web/public/audio/music/intro-meditative-095.m4a` | Intro of Meditative #95 Call to Chaos (Meditative Edition) (Legendary): dulcimer, xylophone, tuba, D dorian, 4/4 at 140 | 6.3 s |
| `intro-meditative-095-1` | `apps/web/public/audio/music/intro-meditative-095-1.m4a` | Intro of Meditative #95.1 CN Golem (token printed Legendary): tuba, trombone, contrabass, D dorian, 4/4 at 128 | 6.8 s |
| `intro-meditative-097` | `apps/web/public/audio/music/intro-meditative-097.m4a` | Intro of Meditative #97 Jlockeed's Evil Blueprints (Mythic): synth brass, strings, contrabass, C minor, 4/4 at 112 | 9.8 s |
| `intro-meditative-097-8` | `apps/web/public/audio/music/intro-meditative-097-8.m4a` | Intro of Meditative #97.8 Prison (token printed Legendary): trombone, string tremolo, contrabass, B-flat harmonic minor, 4/4 at 105 | 8.1 s |
| `intro-meditative-097-9` | `apps/web/public/audio/music/intro-meditative-097-9.m4a` | Intro of Meditative #97.9 Jlockeed's Headquarters (token printed Mythic): synth brass, strings, contrabass, A-flat dorian, 4/4 at 109 | 10.0 s |
| `intro-meditativeplus-001` | `apps/web/public/audio/music/intro-meditativeplus-001.m4a` | Intro of Meditative+ #1 Bob's Plan (Mythic): pan flute, harp, double bass, D major, 4/4 at 120 | 11.2 s |
| `intro-meditativeplus-024` | `apps/web/public/audio/music/intro-meditativeplus-024.m4a` | Intro of Meditative+ #24 Bob, Wisconsin's Strongest Soldier (Legendary): trumpet, brass, tuba, B-flat major, 4/4 at 112 | 7.6 s |
| `intro-meditativeplus-026` | `apps/web/public/audio/music/intro-meditativeplus-026.m4a` | Intro of Meditative+ #26 Scratch Pad (Mythic): electric piano, marimba, fingered bass, E major, 4/4 at 112 | 9.8 s |
| `intro-stinkyscape-004` | `apps/web/public/audio/music/intro-stinkyscape-004.m4a` | Intro of Stinkyscape #4 Olivian Expanse (Mythic): glockenspiel, strings, cello, E-flat dorian, 4/4 at 120 | 11.2 s |
| `intro-stinkyscape-004-1` | `apps/web/public/audio/music/intro-stinkyscape-004-1.m4a` | Intro of Stinkyscape #4.1 Farewell (Mythic): organ, choir pad, contrabass, A-flat phrygian, 4/4 at 114 | 9.6 s |
| `intro-stinkyscape-004-2` | `apps/web/public/audio/music/intro-stinkyscape-004-2.m4a` | Intro of Stinkyscape #4.2 KY's Last Exam (Mythic): vibes, celesta, fretless bass, D-flat major, 4/4 at 103 | 10.5 s |
| `intro-stinkyscape-004-3` | `apps/web/public/audio/music/intro-stinkyscape-004-3.m4a` | Intro of Stinkyscape #4.3 Event Horizon (Mythic): organ, choir pad, contrabass, B-flat phrygian, 3/4 at 120 | 10.2 s |
| `intro-stinkyscape-004-4` | `apps/web/public/audio/music/intro-stinkyscape-004-4.m4a` | Intro of Stinkyscape #4.4 Last Word (Mythic): organ, choir pad, contrabass, G phrygian, 4/4 at 102 | 10.6 s |
| `intro-stinkyscape-004-5` | `apps/web/public/audio/music/intro-stinkyscape-004-5.m4a` | Intro of Stinkyscape #4.5 1v1 Final Destination (Mythic): organ, choir pad, contrabass, E-flat phrygian, 3/4 at 113 | 10.8 s |
| `intro-stinkyscape-004-6` | `apps/web/public/audio/music/intro-stinkyscape-004-6.m4a` | Intro of Stinkyscape #4.6 The Big Crunch (Mythic): organ, choir pad, contrabass, G-flat phrygian, 3/4 at 110 | 9.4 s |
| `intro-stinkyscape-006` | `apps/web/public/audio/music/intro-stinkyscape-006.m4a` | Intro of Stinkyscape #6 Tylannt (Mythic): horn, strings, contrabass, D dorian, 4/4 at 106 | 10.3 s |
| `intro-stinkyscape-007` | `apps/web/public/audio/music/intro-stinkyscape-007.m4a` | Intro of Stinkyscape #7 The Greatest Heist (Legendary): oboe, choir, cello, E mixolydian, 4/4 at 102 | 8.3 s |
| `intro-stinkyscape-016` | `apps/web/public/audio/music/intro-stinkyscape-016.m4a` | Intro of Stinkyscape #16 Rod of Ages (Mythic): whistle, steel guitar, acoustic bass, G-flat dorian, 4/4 at 141 | 9.7 s |
| `intro-stinkyscape-018` | `apps/web/public/audio/music/intro-stinkyscape-018.m4a` | Intro of Stinkyscape #18 Imitated Instrumentality (Legendary): glockenspiel, strings, cello, F dorian, 4/4 at 119 | 7.3 s |
| `intro-stinkyscape-018-1` | `apps/web/public/audio/music/intro-stinkyscape-018-1.m4a` | Intro of Stinkyscape #18.1 MELCHIOR (Legendary): clarinet, choir, cello, B mixolydian, 4/4 at 110 | 7.7 s |
| `intro-stinkyscape-018-2` | `apps/web/public/audio/music/intro-stinkyscape-018-2.m4a` | Intro of Stinkyscape #18.2 BALTHASAR (Legendary): oboe, choir, cello, C major, 3/4 at 112 | 7.6 s |
| `intro-stinkyscape-018-3` | `apps/web/public/audio/music/intro-stinkyscape-018-3.m4a` | Intro of Stinkyscape #18.3 CASPER (Legendary): oboe, choir, cello, E-flat mixolydian, 3/4 at 113 | 7.6 s |
| `intro-stinkyscape-026` | `apps/web/public/audio/music/intro-stinkyscape-026.m4a` | Intro of Stinkyscape #26 ZolarKeth (Legendary): horn, strings, contrabass, G-flat major, 4/4 at 126 | 6.9 s |
| `intro-stinkyscape-034` | `apps/web/public/audio/music/intro-stinkyscape-034.m4a` | Intro of Stinkyscape #34 Drone Core VIII (Legendary): saw lead, synth strings, synth bass, G-flat phrygian, 4/4 at 149 | 6.0 s |
| `intro-stinkyscape-035` | `apps/web/public/audio/music/intro-stinkyscape-035.m4a` | Intro of Stinkyscape #35 Drone Core IX (Legendary): saw lead, synth strings, synth bass, B minor, 4/4 at 126 | 6.9 s |
| `intro-stinkyscape-036` | `apps/web/public/audio/music/intro-stinkyscape-036.m4a` | Intro of Stinkyscape #36 Drone Core X (Mythic): saw lead, synth strings, synth bass, D-flat phrygian, 4/4 at 148 | 9.3 s |
| `intro-stinkyscape-037` | `apps/web/public/audio/music/intro-stinkyscape-037.m4a` | Intro of Stinkyscape #37 Kwzka (Legendary): horn, strings, contrabass, A dorian, 4/4 at 115 | 7.5 s |
| `intro-stinkyscape-039` | `apps/web/public/audio/music/intro-stinkyscape-039.m4a` | Intro of Stinkyscape #39 The Narcor Project (Legendary): clarinet, choir, cello, C major, 4/4 at 107 | 7.9 s |
| `intro-stinkyscape-044` | `apps/web/public/audio/music/intro-stinkyscape-044.m4a` | Intro of Stinkyscape #44 Great Paperclip Theory (Mythic): whistle, steel guitar, acoustic bass, C dorian, 4/4 at 137 | 10.0 s |
| `intro-stinkyscape-058` | `apps/web/public/audio/music/intro-stinkyscape-058.m4a` | Intro of Stinkyscape #58 Beam mk5 (Legendary): synth brass, brass, contrabass, B minor, 4/4 at 107 | 7.9 s |
| `intro-stinkyscape-059` | `apps/web/public/audio/music/intro-stinkyscape-059.m4a` | Intro of Stinkyscape #59 Repeater mk5 (Legendary): synth brass, brass, contrabass, E-flat harmonic minor, 4/4 at 116 | 7.4 s |
| `intro-stinkyscape-060` | `apps/web/public/audio/music/intro-stinkyscape-060.m4a` | Intro of Stinkyscape #60 Cannon mk5 (Legendary): synth brass, brass, contrabass, B harmonic minor, 4/4 at 108 | 7.9 s |
| `intro-stinkyscape-061` | `apps/web/public/audio/music/intro-stinkyscape-061.m4a` | Intro of Stinkyscape #61 Flak mk5 (Legendary): synth brass, brass, contrabass, A minor, 4/4 at 116 | 7.4 s |
| `intro-stinkyscape-066` | `apps/web/public/audio/music/intro-stinkyscape-066.m4a` | Intro of Stinkyscape #66 Miner mk5 (Legendary): trumpet, strings, contrabass, G dorian, 4/4 at 109 | 7.8 s |
| `intro-stinkyscape-070` | `apps/web/public/audio/music/intro-stinkyscape-070.m4a` | Intro of Stinkyscape #70 Z'Zoth (Legendary): horn, strings, contrabass, E minor, 4/4 at 125 | 7.0 s |
| `intro-stinkyscape-071` | `apps/web/public/audio/music/intro-stinkyscape-071.m4a` | Intro of Stinkyscape #71 A'Zoth (Legendary): trumpet, strings, contrabass, D minor, 4/4 at 127 | 6.9 s |
| `intro-stinkyscape-073` | `apps/web/public/audio/music/intro-stinkyscape-073.m4a` | Intro of Stinkyscape #73 Paragon mk2 (Legendary): horn, horn, contrabass, B-flat minor, 4/4 at 122 | 7.1 s |
| `intro-stinkyscape-074` | `apps/web/public/audio/music/intro-stinkyscape-074.m4a` | Intro of Stinkyscape #74 Paragon-X (Mythic): trumpet, strings, contrabass, E minor, 4/4 at 114 | 9.6 s |
| `intro-stinkyscape-080` | `apps/web/public/audio/music/intro-stinkyscape-080.m4a` | Intro of Stinkyscape #80 Galaxy (Legendary): horn, horn, contrabass, F minor, 4/4 at 129 | 6.8 s |
| `intro-stinkyscape-085` | `apps/web/public/audio/music/intro-stinkyscape-085.m4a` | Intro of Stinkyscape #85 Prototype-X1 (Legendary): trumpet, horn, contrabass, G dorian, 4/4 at 106 | 8.0 s |
| `intro-stinkyscape-086` | `apps/web/public/audio/music/intro-stinkyscape-086.m4a` | Intro of Stinkyscape #86 Prototype-X2 (Mythic): trumpet, strings, contrabass, C minor, 4/4 at 116 | 9.5 s |
| `intro-stinkyscape-087` | `apps/web/public/audio/music/intro-stinkyscape-087.m4a` | Intro of Stinkyscape #87 Siva 1 (Legendary): pizzicato strings, strings, pizzicato strings, B harmonic minor, 4/4 at 140 | 6.3 s |
| `intro-stinkyscape-088` | `apps/web/public/audio/music/intro-stinkyscape-088.m4a` | Intro of Stinkyscape #88 Siva 2 (Legendary): horn, strings, contrabass, E mixolydian, 4/4 at 124 | 7.0 s |
| `intro-stinkyscape-109` | `apps/web/public/audio/music/intro-stinkyscape-109.m4a` | Intro of Stinkyscape #109 xxFreshJack (Mythic): horn, strings, contrabass, D mixolydian, 4/4 at 117 | 9.4 s |
| `intro-stinkyscape-110` | `apps/web/public/audio/music/intro-stinkyscape-110.m4a` | Intro of Stinkyscape #110 iKwzki (Mythic): horn, strings, contrabass, G-flat major, 4/4 at 105 | 10.3 s |
| `intro-stinkyscape-111` | `apps/web/public/audio/music/intro-stinkyscape-111.m4a` | Intro of Stinkyscape #111 Shockwave447 (Mythic): horn, strings, contrabass, B mixolydian, 4/4 at 112 | 9.8 s |
| `intro-stinkyscape-112` | `apps/web/public/audio/music/intro-stinkyscape-112.m4a` | Intro of Stinkyscape #112 Job Application (Legendary): clarinet, choir, cello, C mixolydian, 3/4 at 110 | 7.7 s |
| `intro-stinkyscape-112-1` | `apps/web/public/audio/music/intro-stinkyscape-112-1.m4a` | Intro of Stinkyscape #112.1 Paycheck (Legendary): flute, strings, cello, B-flat dorian, 4/4 at 109 | 7.8 s |
| `intro-stinkyscape-115` | `apps/web/public/audio/music/intro-stinkyscape-115.m4a` | Intro of Stinkyscape #115 Scornboi (Legendary): horn, strings, contrabass, A dorian, 4/4 at 117 | 7.4 s |
| `intro-stinkyscape-116` | `apps/web/public/audio/music/intro-stinkyscape-116.m4a` | Intro of Stinkyscape #116 Megabase (Legendary): whistle, steel guitar, acoustic bass, B dorian, 4/4 at 129 | 6.8 s |
| `intro-stinkyscape-137` | `apps/web/public/audio/music/intro-stinkyscape-137.m4a` | Intro of Stinkyscape #137 Starfleet Commander (Legendary): horn, strings, contrabass, A dorian, 4/4 at 124 | 7.0 s |
| `intro-stinkyscape-137-1` | `apps/web/public/audio/music/intro-stinkyscape-137-1.m4a` | Intro of Stinkyscape #137.1 Land Doctrine (Legendary): trumpet, horn, tuba, A-flat minor, 4/4 at 121 | 7.2 s |
| `intro-stinkyscape-137-2` | `apps/web/public/audio/music/intro-stinkyscape-137-2.m4a` | Intro of Stinkyscape #137.2 Sea Doctrine (Legendary): trumpet, horn, tuba, D-flat minor, 4/4 at 109 | 7.8 s |
| `intro-stinkyscape-137-3` | `apps/web/public/audio/music/intro-stinkyscape-137-3.m4a` | Intro of Stinkyscape #137.3 Air Doctrine (Legendary): trumpet, horn, tuba, G minor, 4/4 at 111 | 7.7 s |
| `intro-stinkyscape-137-4` | `apps/web/public/audio/music/intro-stinkyscape-137-4.m4a` | Intro of Stinkyscape #137.4 Space Doctrine (Legendary): trumpet, horn, tuba, E-flat minor, 4/4 at 122 | 7.1 s |
| `intro-stinkyscape-147` | `apps/web/public/audio/music/intro-stinkyscape-147.m4a` | Intro of Stinkyscape #147 IN33DH3 (Legendary): horn, strings, contrabass, E-flat dorian, 4/4 at 114 | 7.5 s |
| `intro-stinkyscape-147-1` | `apps/web/public/audio/music/intro-stinkyscape-147-1.m4a` | Intro of Stinkyscape #147.1 IN33DH3 Prime (Legendary): horn, strings, contrabass, B-flat dorian, 4/4 at 107 | 7.9 s |
| `intro-stinkyscape-147-2` | `apps/web/public/audio/music/intro-stinkyscape-147-2.m4a` | Intro of Stinkyscape #147.2 Wardrum Blob (Legendary): clarinet, choir, cello, E mixolydian, 4/4 at 110 | 7.7 s |
| `intro-stinkyscape-148` | `apps/web/public/audio/music/intro-stinkyscape-148.m4a` | Intro of Stinkyscape #148 Alteran Reach (Mythic): whistle, steel guitar, acoustic bass, A dorian, 4/4 at 136 | 10.0 s |
| `intro-stinkyscape-148-1` | `apps/web/public/audio/music/intro-stinkyscape-148-1.m4a` | Intro of Stinkyscape #148.1 Edge of the Universe (Mythic): glockenspiel, strings, cello, D-flat dorian, 4/4 at 116 | 9.5 s |
| `intro-stinkyscape-149` | `apps/web/public/audio/music/intro-stinkyscape-149.m4a` | Intro of Stinkyscape #149 Wildar (Legendary): celesta, strings, cello, A-flat dorian, 4/4 at 119 | 7.3 s |
| `intro-stinkyscape-150` | `apps/web/public/audio/music/intro-stinkyscape-150.m4a` | Intro of Stinkyscape #150 Call to Chaos (Stinky Edition) (Legendary): calliope, xylophone, tuba, A mixolydian, 4/4 at 118 | 7.3 s |
| `intro-stinkyscape-150-1` | `apps/web/public/audio/music/intro-stinkyscape-150-1.m4a` | Intro of Stinkyscape #150.1 Stinkyscape Golem (Legendary): horn, strings, contrabass, A minor, 4/4 at 122 | 7.1 s |
| `intro-stinkyscape-151` | `apps/web/public/audio/music/intro-stinkyscape-151.m4a` | Intro of Stinkyscape #151 Call to Chaos (Scape Edition) (Legendary): calliope, xylophone, tuba, E mixolydian, 4/4 at 131 | 6.7 s |
| `intro-stinkyscape-152` | `apps/web/public/audio/music/intro-stinkyscape-152.m4a` | Intro of Stinkyscape #152 Sanctum (Legendary): oboe, choir, cello, G mixolydian, 3/4 at 119 | 7.3 s |
| `intro-stinkyscape-153` | `apps/web/public/audio/music/intro-stinkyscape-153.m4a` | Intro of Stinkyscape #153 Stimmycheck (Legendary): flute, strings, cello, E dorian, 4/4 at 107 | 7.9 s |
| `intro-stinkyscape-154` | `apps/web/public/audio/music/intro-stinkyscape-154.m4a` | Intro of Stinkyscape #154 Dice of Doom (Mythic): whistle, steel guitar, acoustic bass, B mixolydian, 4/4 at 138 | 9.9 s |
| `intro-stinkyscape-176` | `apps/web/public/audio/music/intro-stinkyscape-176.m4a` | Intro of Stinkyscape #176 Preemptive Strike (Legendary): glockenspiel, strings, cello, B dorian, 4/4 at 129 | 6.8 s |
| `intro-stinkyscape-t-dormant-starship` | `apps/web/public/audio/music/intro-stinkyscape-t-dormant-starship.m4a` | Intro of Stinkyscape Dormant Starship (Legendary): trumpet, strings, contrabass, B-flat major, 4/4 at 113 | 7.6 s |
| `intro-stinkyscape-t-shield-layer` | `apps/web/public/audio/music/intro-stinkyscape-t-shield-layer.m4a` | Intro of Stinkyscape Drone Battleship (Shield Layer) (Mythic): trumpet, strings, contrabass, E-flat minor, 4/4 at 112 | 9.8 s |
| `intro-stinkyscape-t-propagation-layer` | `apps/web/public/audio/music/intro-stinkyscape-t-propagation-layer.m4a` | Intro of Stinkyscape Drone Battleship (Propagation Layer) (Mythic): horn, horn, contrabass, C minor, 4/4 at 125 | 10.8 s |
| `intro-stinkyscape-t-meltdown-layer` | `apps/web/public/audio/music/intro-stinkyscape-t-meltdown-layer.m4a` | Intro of Stinkyscape Drone Battleship (Meltdown Layer) (Mythic): trumpet, horn, contrabass, E-flat major, 4/4 at 109 | 10.0 s |
| `intro-stinkyscape-t-narcor` | `apps/web/public/audio/music/intro-stinkyscape-t-narcor.m4a` | Intro of Stinkyscape Narcor (Legendary): flute, strings, cello, F major, 3/4 at 123 | 7.1 s |
| `intro-stinkyscape-t-red-narcor` | `apps/web/public/audio/music/intro-stinkyscape-t-red-narcor.m4a` | Intro of Stinkyscape Red Narcor (Mythic): flute, strings, cello, D-flat dorian, 4/4 at 127 | 10.6 s |
| `intro-stinkyscape-t-anomaly-found` | `apps/web/public/audio/music/intro-stinkyscape-t-anomaly-found.m4a` | Intro of Stinkyscape Anomaly Found! (Mythic): glockenspiel, strings, cello, F dorian, 4/4 at 107 | 10.2 s |
| `intro-traininggrounds-037` | `apps/web/public/audio/music/intro-traininggrounds-037.m4a` | Intro of Training Grounds #37 Seance (Legendary): celesta, strings, cello, G lydian, 3/4 at 125 | 7.0 s |
| `intro-traininggrounds-038` | `apps/web/public/audio/music/intro-traininggrounds-038.m4a` | Intro of Training Grounds #38 Tutorial Master (Legendary): horn, strings, contrabass, E major, 4/4 at 118 | 7.3 s |
| `intro-traininggrounds-039` | `apps/web/public/audio/music/intro-traininggrounds-039.m4a` | Intro of Training Grounds #39 Call to Chaos (Training-Grounds Edition) (Legendary): calliope, xylophone, tuba, A-flat harmonic minor, 4/4 at 119 | 7.3 s |
| `intro-traininggrounds-039-1` | `apps/web/public/audio/music/intro-traininggrounds-039-1.m4a` | Intro of Training Grounds #39.1 Training-Grounds Golem (token printed Legendary): horn, horns, contrabass, A-flat major, 4/4 at 126 | 6.9 s |
| `intro-traininggrounds-040` | `apps/web/public/audio/music/intro-traininggrounds-040.m4a` | Intro of Training Grounds #40 Goetzmann Game Design (Mythic): whistle, steel guitar, acoustic bass, B mixolydian, 4/4 at 145 | 9.5 s |
| `intro-stinkyscapeplus-003` | `apps/web/public/audio/music/intro-stinkyscapeplus-003.m4a` | Intro of Stinkyscape+ #3 High Evolutionary (Legendary): horn, horn, contrabass, G-flat dorian, 4/4 at 117 | 7.4 s |
| `intro-stinkyscapeplus-004` | `apps/web/public/audio/music/intro-stinkyscapeplus-004.m4a` | Intro of Stinkyscape+ #4 Profe Yates (Legendary): pizzicato, strings, pizzicato, B harmonic minor, 4/4 at 131 | 6.7 s |
| `intro-stinkyscapeplus-004-1` | `apps/web/public/audio/music/intro-stinkyscapeplus-004-1.m4a` | Intro of Stinkyscape+ #4.1 Profe Yates Prime (token printed Legendary): pizzicato, strings, pizzicato, E dorian, 4/4 at 122 | 7.1 s |
| `intro-stinkyscapeplus-005` | `apps/web/public/audio/music/intro-stinkyscapeplus-005.m4a` | Intro of Stinkyscape+ #5 Dingleberry Droat (Legendary): horn, strings, contrabass, E-flat mixolydian, 4/4 at 122 | 7.1 s |
| `intro-stinkyscapeplus-007` | `apps/web/public/audio/music/intro-stinkyscapeplus-007.m4a` | Intro of Stinkyscape+ #7 Churnwalker (Legendary): trumpet, horn, contrabass, G minor, 4/4 at 127 | 6.9 s |
| `intro-stinkyscapeplus-010` | `apps/web/public/audio/music/intro-stinkyscapeplus-010.m4a` | Intro of Stinkyscape+ #10 Drone Assembler mk5 (Legendary): synth brass, brass, contrabass, B harmonic minor, 4/4 at 116 | 7.4 s |
| `intro-stinkyscapeplus-033` | `apps/web/public/audio/music/intro-stinkyscapeplus-033.m4a` | Intro of Stinkyscape+ #33 True Conservative (Legendary): horn, strings, contrabass, B dorian, 4/4 at 111 | 7.7 s |
| `intro-stinkyscapeplus-045` | `apps/web/public/audio/music/intro-stinkyscapeplus-045.m4a` | Intro of Stinkyscape+ #45 Surge Alloy (Legendary): square lead, metal pad, synth bass, B minor, 4/4 at 134 | 6.6 s |
| `intro-stinkyscapeplus-052` | `apps/web/public/audio/music/intro-stinkyscapeplus-052.m4a` | Intro of Stinkyscape+ #52 Airblast Drill (Legendary): square lead, metal pad, synth bass, A-flat minor, 4/4 at 118 | 7.3 s |
| `intro-stinkyscapeplus-056` | `apps/web/public/audio/music/intro-stinkyscapeplus-056.m4a` | Intro of Stinkyscape+ #56 Impact Reactor (Legendary): square lead, metal pad, synth bass, G-flat minor, 4/4 at 147 | 6.1 s |
| `intro-stinkyscapeplus-061` | `apps/web/public/audio/music/intro-stinkyscapeplus-061.m4a` | Intro of Stinkyscape+ #61 Jayaad (Legendary): horn, strings, contrabass, B mixolydian, 4/4 at 120 | 7.2 s |
| `intro-stinkyscapeplus-061-1` | `apps/web/public/audio/music/intro-stinkyscapeplus-061-1.m4a` | Intro of Stinkyscape+ #61.1 Shawarma Law (token printed Legendary): oboe, choir, cello, E lydian, 3/4 at 126 | 6.9 s |
| `intro-stinkyscapeplus-064` | `apps/web/public/audio/music/intro-stinkyscapeplus-064.m4a` | Intro of Stinkyscape+ #64 Surge Wall (Legendary): square lead, metal pad, synth bass, F minor, 4/4 at 144 | 6.2 s |
| `intro-stinkyscapeplus-072` | `apps/web/public/audio/music/intro-stinkyscapeplus-072.m4a` | Intro of Stinkyscape+ #72 Foreshadow (Mythic): square lead, metal pad, synth bass, F minor, 4/4 at 129 | 10.5 s |
| `intro-stinkyscapeplus-075` | `apps/web/public/audio/music/intro-stinkyscapeplus-075.m4a` | Intro of Stinkyscape+ #75 J-lease S-Space EX-plorer (Legendary): horn, strings, contrabass, A-flat mixolydian, 4/4 at 116 | 7.4 s |
| `intro-stinkyscapeplus-075-1` | `apps/web/public/audio/music/intro-stinkyscapeplus-075-1.m4a` | Intro of Stinkyscape+ #75.1 J-lease S-Space EX-plorer Pack (token printed Legendary): glockenspiel, strings, cello, A major, 4/4 at 111 | 7.7 s |
| `intro-stinkyscapeplus-077` | `apps/web/public/audio/music/intro-stinkyscapeplus-077.m4a` | Intro of Stinkyscape+ #77 Black Hole (Mythic): organ, choir pad, contrabass, F minor, 4/4 at 101 | 10.7 s |
| `intro-stinkyscapeplus-078` | `apps/web/public/audio/music/intro-stinkyscapeplus-078.m4a` | Intro of Stinkyscape+ #78 Slashed Dream Cries in Red (Mythic): organ, choir pad, contrabass, B phrygian, 3/4 at 121 | 10.1 s |
| `intro-stinkyscapeplus-079` | `apps/web/public/audio/music/intro-stinkyscapeplus-079.m4a` | Intro of Stinkyscape+ #79 A Glimpse into the Endless Sea (Mythic): organ, choir pad, contrabass, B phrygian, 3/4 at 111 | 9.3 s |
| `intro-stinkyscapeplus-080` | `apps/web/public/audio/music/intro-stinkyscapeplus-080.m4a` | Intro of Stinkyscape+ #80 No Turning Back (Mythic): organ, choir pad, contrabass, G phrygian, 4/4 at 107 | 10.2 s |
| `intro-stinkyscapeplus-081` | `apps/web/public/audio/music/intro-stinkyscapeplus-081.m4a` | Intro of Stinkyscape+ #81 Doomsayer (Mythic): trumpet, strings, contrabass, B-flat major, 4/4 at 115 | 9.5 s |
| `intro-stinkyscapeplus-082` | `apps/web/public/audio/music/intro-stinkyscapeplus-082.m4a` | Intro of Stinkyscape+ #82 Endless Expedition (Mythic): whistle, steel guitar, acoustic bass, A dorian, 4/4 at 135 | 10.1 s |
| `intro-stinkyscapeplus-084` | `apps/web/public/audio/music/intro-stinkyscapeplus-084.m4a` | Intro of Stinkyscape+ #84 Bogos Binted (Legendary): horn, horn, contrabass, E-flat dorian, 4/4 at 120 | 7.2 s |
| `intro-stinkyscapeplus-089` | `apps/web/public/audio/music/intro-stinkyscapeplus-089.m4a` | Intro of Stinkyscape+ #89 Animosity (Mythic): organ, choir pad, contrabass, G-flat phrygian, 4/4 at 111 | 9.8 s |
| `intro-stinkyscapeplus-090` | `apps/web/public/audio/music/intro-stinkyscapeplus-090.m4a` | Intro of Stinkyscape+ #90 Meltdown (Legendary): square lead, metal pad, synth bass, A minor, 4/4 at 129 | 6.8 s |
| `intro-stinkyscapeplus-095` | `apps/web/public/audio/music/intro-stinkyscapeplus-095.m4a` | Intro of Stinkyscape+ #95 JC Backed (Legendary): celesta, strings, cello, D-flat major, 4/4 at 118 | 7.3 s |
| `intro-stinkyscapeplus-098` | `apps/web/public/audio/music/intro-stinkyscapeplus-098.m4a` | Intro of Stinkyscape+ #98 Doomed Ship (Legendary): celesta, strings, cello, A-flat major, 3/4 at 126 | 6.9 s |
| `intro-stinkyscapeplus-106` | `apps/web/public/audio/music/intro-stinkyscapeplus-106.m4a` | Intro of Stinkyscape+ #106 Spectre (Legendary): square lead, metal pad, synth bass, E-flat minor, 4/4 at 139 | 6.4 s |
| `intro-stinkyscapeplus-114` | `apps/web/public/audio/music/intro-stinkyscapeplus-114.m4a` | Intro of Stinkyscape+ #114 Reign (Legendary): square lead, metal pad, synth bass, B-flat minor, 4/4 at 143 | 6.2 s |
| `intro-stinkyscapeplus-119` | `apps/web/public/audio/music/intro-stinkyscapeplus-119.m4a` | Intro of Stinkyscape+ #119 Eclipse (Legendary): square lead, metal pad, synth bass, B-flat dorian, 4/4 at 126 | 6.9 s |
| `intro-stinkyscapeplus-121` | `apps/web/public/audio/music/intro-stinkyscapeplus-121.m4a` | Intro of Stinkyscape+ #121 Toxopid (Mythic): square lead, metal pad, synth bass, B-flat minor, 4/4 at 137 | 10.0 s |
| `intro-stinkyscapeplus-121-1` | `apps/web/public/audio/music/intro-stinkyscapeplus-121-1.m4a` | Intro of Stinkyscape+ #121.1 Toxopid Leg (token printed Mythic): square lead, metal pad, synth bass, B-flat minor, 4/4 at 122 | 11.0 s |
| `intro-stinkyscapeplus-123` | `apps/web/public/audio/music/intro-stinkyscapeplus-123.m4a` | Intro of Stinkyscape+ #123 Oct (Legendary): square lead, metal pad, synth bass, D minor, 4/4 at 121 | 7.2 s |
| `intro-stinkyscapeplus-125` | `apps/web/public/audio/music/intro-stinkyscapeplus-125.m4a` | Intro of Stinkyscape+ #125 Omura (Legendary): square lead, metal pad, synth bass, D minor, 4/4 at 140 | 6.3 s |
| `intro-stinkyscapeplus-127` | `apps/web/public/audio/music/intro-stinkyscapeplus-127.m4a` | Intro of Stinkyscape+ #127 Corvus (Legendary): square lead, metal pad, synth bass, E-flat minor, 4/4 at 119 | 7.3 s |
| `intro-stinkyscapeplus-131` | `apps/web/public/audio/music/intro-stinkyscapeplus-131.m4a` | Intro of Stinkyscape+ #131 Tetrative Reconstructor (Legendary): square lead, metal pad, synth bass, A minor, 4/4 at 132 | 6.7 s |
| `intro-stinkyscapeplus-132` | `apps/web/public/audio/music/intro-stinkyscapeplus-132.m4a` | Intro of Stinkyscape+ #132 Great Paperclip Theory II (Mythic): whistle, steel guitar, acoustic bass, F dorian, 4/4 at 129 | 10.5 s |
| `intro-stinkyscapeplus-133` | `apps/web/public/audio/music/intro-stinkyscapeplus-133.m4a` | Intro of Stinkyscape+ #133 Great Paperclip Theory III (Mythic): square lead, metal pad, synth bass, E-flat minor, 4/4 at 147 | 9.4 s |
| `intro-stinkyscapeplus-133-5` | `apps/web/public/audio/music/intro-stinkyscapeplus-133-5.m4a` | Intro of Stinkyscape+ #133.5 Reignclipse (token printed Legendary): square lead, metal pad, synth bass, G minor, 4/4 at 132 | 6.7 s |
| `intro-stinkyscapeplus-139` | `apps/web/public/audio/music/intro-stinkyscapeplus-139.m4a` | Intro of Stinkyscape+ #139 Operation Omega (Legendary): square lead, metal pad, synth bass, B-flat dorian, 4/4 at 126 | 6.9 s |
| `intro-stinkyscapeplus-142` | `apps/web/public/audio/music/intro-stinkyscapeplus-142.m4a` | Intro of Stinkyscape+ #142 Call to Chaos (Mindustrial-Swarm Edition) (Legendary): calliope, xylophone, tuba, E-flat mixolydian, 3/4 at 168 | 5.5 s |
| `intro-stinkyscapeplus-142-1` | `apps/web/public/audio/music/intro-stinkyscapeplus-142-1.m4a` | Intro of Stinkyscape+ #142.1 Mindustrial Golem (token printed Legendary): square lead, metal pad, synth bass, C minor, 4/4 at 146 | 6.1 s |
| `intro-stinkyscapeplus-142-2` | `apps/web/public/audio/music/intro-stinkyscapeplus-142-2.m4a` | Intro of Stinkyscape+ #142.2 Swarm Golem (token printed Legendary): square lead, metal pad, synth bass, F dorian, 4/4 at 133 | 6.6 s |
| `intro-stinkyscapeplus-145` | `apps/web/public/audio/music/intro-stinkyscapeplus-145.m4a` | Intro of Stinkyscape+ #145 Fire Beam mk5 (Legendary): synth brass, brass, contrabass, C minor, 4/4 at 113 | 7.6 s |
| `intro-stinkyscapeplus-148` | `apps/web/public/audio/music/intro-stinkyscapeplus-148.m4a` | Intro of Stinkyscape+ #148 Scourge Mortar mk5 (Legendary): synth brass, brass, contrabass, D harmonic minor, 4/4 at 109 | 7.8 s |
| `intro-stinkyscapeplus-154` | `apps/web/public/audio/music/intro-stinkyscapeplus-154.m4a` | Intro of Stinkyscape+ #154 Chaos Accelerator (Legendary): square lead, xylophone, tuba, A harmonic minor, 5/4 at 156 | 7.0 s |
| `intro-stinkyscapeplus-155` | `apps/web/public/audio/music/intro-stinkyscapeplus-155.m4a` | Intro of Stinkyscape+ #155 The Far Vagabond (Mythic): flute, strings, cello, D major, 4/4 at 126 | 10.7 s |
| `intro-stinkyscapeplus-156` | `apps/web/public/audio/music/intro-stinkyscapeplus-156.m4a` | Intro of Stinkyscape+ #156 Horizon Breaker (Mythic): trumpet, strings, contrabass, E dorian, 4/4 at 118 | 9.3 s |
| `intro-stinkyscapeplus-157` | `apps/web/public/audio/music/intro-stinkyscapeplus-157.m4a` | Intro of Stinkyscape+ #157 Phantom Shipyard (Legendary): horn, horn, contrabass, D-flat major, 4/4 at 129 | 6.8 s |
| `intro-stinkyscapeplus-160` | `apps/web/public/audio/music/intro-stinkyscapeplus-160.m4a` | Intro of Stinkyscape+ #160 Icarus (Legendary): horn, horn, contrabass, G-flat major, 4/4 at 109 | 7.8 s |
| `intro-stinkyscapeplus-t-tears-of-the-kwzki-tree` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-tears-of-the-kwzki-tree.m4a` | Intro of Stinkyscape+ Tears of the Kwzki Tree (token printed Mythic): organ, choir pad, contrabass, G-flat minor, 4/4 at 100 | 10.8 s |
| `intro-stinkyscapeplus-t-supernova` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-supernova.m4a` | Intro of Stinkyscape+ Supernova (token printed Mythic): organ, choir pad, contrabass, D phrygian, 3/4 at 110 | 9.4 s |
| `intro-stinkyscapeplus-t-alnilam` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-alnilam.m4a` | Intro of Stinkyscape+ Alnilam (token printed Mythic): organ, choir pad, contrabass, D-flat phrygian, 3/4 at 128 | 9.6 s |
| `intro-stinkyscapeplus-t-the-enigmata` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-the-enigmata.m4a` | Intro of Stinkyscape+ The Enigmata (token printed Mythic): organ, choir pad, contrabass, D phrygian, 3/4 at 122 | 10.1 s |
| `intro-stinkyscapeplus-t-terminus-starship-ark-of-ashes` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-ark-of-ashes.m4a` | Intro of Stinkyscape+ Ark of Ashes (token printed Mythic): synth brass, halo pad, synth bass, C mixolydian, 3/4 at 124 | 10.4 s |
| `intro-stinkyscapeplus-t-terminus-starship-dying-ember` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-dying-ember.m4a` | Intro of Stinkyscape+ Dying Ember (token printed Mythic): synth brass, halo pad, synth bass, C mixolydian, 4/4 at 107 | 10.4 s |
| `intro-stinkyscapeplus-t-terminus-starship-heat-death-pilgrim` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-heat-death-pilgrim.m4a` | Intro of Stinkyscape+ Heat Death Pilgrim (token printed Mythic): synth brass, halo pad, synth bass, B mixolydian, 4/4 at 99 | 10.4 s |
| `intro-stinkyscapeplus-t-terminus-starship-entropys-wake` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-entropys-wake.m4a` | Intro of Stinkyscape+ Entropy's Wake (token printed Mythic): synth brass, halo pad, synth bass, G mixolydian, 4/4 at 98 | 10.2 s |
| `intro-stinkyscapeplus-t-terminus-starship-red-giant-requiem` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-red-giant-requiem.m4a` | Intro of Stinkyscape+ Red Giant Requiem (token printed Mythic): synth brass, halo pad, synth bass, B mixolydian, 4/4 at 100 | 10.2 s |
| `intro-stinkyscapeplus-t-terminus-starship-cold-exodus` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-cold-exodus.m4a` | Intro of Stinkyscape+ Cold Exodus (token printed Mythic): synth brass, halo pad, synth bass, E mixolydian, 3/4 at 120 | 9.8 s |
| `intro-stinkyscapeplus-t-terminus-starship-omega-drift` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-omega-drift.m4a` | Intro of Stinkyscape+ Omega Drift (token printed Mythic): synth brass, halo pad, synth bass, D mixolydian, 4/4 at 97 | 10.6 s |
| `intro-stinkyscapeplus-t-terminus-starship-farthest-shore` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-farthest-shore.m4a` | Intro of Stinkyscape+ Farthest Shore (token printed Mythic): synth brass, halo pad, synth bass, A mixolydian, 4/4 at 102 | 9.8 s |
| `intro-stinkyscapeplus-t-terminus-starship-nightfall-covenant` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-nightfall-covenant.m4a` | Intro of Stinkyscape+ Nightfall Covenant (token printed Mythic): synth brass, halo pad, synth bass, A mixolydian, 4/4 at 98 | 10.0 s |
| `intro-stinkyscapeplus-t-terminus-starship-vacuum-psalm` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-vacuum-psalm.m4a` | Intro of Stinkyscape+ Vacuum Psalm (token printed Mythic): synth brass, halo pad, synth bass, G-flat mixolydian, 4/4 at 112 | 10.3 s |
| `intro-felinorsvshumans-002` | `apps/web/public/audio/music/intro-felinorsvshumans-002.m4a` | Intro of Felinors vs Humans #2 M.O.T.H.E.R (Legendary): horn, strings, contrabass, B-flat mixolydian, 4/4 at 125 | 7.0 s |
| `intro-felinorsvshumans-003` | `apps/web/public/audio/music/intro-felinorsvshumans-003.m4a` | Intro of Felinors vs Humans #3 KY's Pocket Galaxy (Legendary): vibraphone, celesta, fretless bass, F major, 4/4 at 111 | 7.7 s |
| `intro-felinorsvshumans-004` | `apps/web/public/audio/music/intro-felinorsvshumans-004.m4a` | Intro of Felinors vs Humans #4 KY's Unification Mandate (Legendary): tubular bells, celesta, fretless bass, B major, 4/4 at 111 | 7.7 s |
| `intro-felinorsvshumans-016` | `apps/web/public/audio/music/intro-felinorsvshumans-016.m4a` | Intro of Felinors vs Humans #16 Travertine (Legendary): celesta, strings, cello, A-flat lydian, 4/4 at 119 | 7.3 s |
| `intro-felinorsvshumans-016-1` | `apps/web/public/audio/music/intro-felinorsvshumans-016-1.m4a` | Intro of Felinors vs Humans #16.1 Travertine Stack (token printed Legendary): celesta, strings, cello, E lydian, 4/4 at 123 | 7.1 s |
| `intro-felinorsvshumans-016-2` | `apps/web/public/audio/music/intro-felinorsvshumans-016-2.m4a` | Intro of Felinors vs Humans #16.2 Travertine Golem (token printed Legendary): trumpet, strings, contrabass, E minor, 4/4 at 127 | 6.9 s |
| `intro-felinorsvshumans-031` | `apps/web/public/audio/music/intro-felinorsvshumans-031.m4a` | Intro of Felinors vs Humans #31 Desperate Plea (Legendary): glockenspiel, strings, cello, C dorian, 4/4 at 107 | 7.9 s |
| `intro-felinorsvshumans-034` | `apps/web/public/audio/music/intro-felinorsvshumans-034.m4a` | Intro of Felinors vs Humans #34 Half-True Craft a Card (Mythic): flute, strings, cello, E dorian, 4/4 at 110 | 9.9 s |
| `intro-felinorsvshumans-037` | `apps/web/public/audio/music/intro-felinorsvshumans-037.m4a` | Intro of Felinors vs Humans #37 Old Grum (Legendary): trumpet, strings, contrabass, C major, 4/4 at 125 | 7.0 s |
| `intro-felinorsvshumans-039` | `apps/web/public/audio/music/intro-felinorsvshumans-039.m4a` | Intro of Felinors vs Humans #39 Whisperer of KY (Legendary): tubular bells, celesta, fretless bass, E-flat major, 3/4 at 123 | 7.1 s |
| `intro-felinorsvshumans-040` | `apps/web/public/audio/music/intro-felinorsvshumans-040.m4a` | Intro of Felinors vs Humans #40 Travel Master Drungar (Legendary): horn, strings, contrabass, C dorian, 4/4 at 119 | 7.3 s |
| `intro-felinorsvshumans-046` | `apps/web/public/audio/music/intro-felinorsvshumans-046.m4a` | Intro of Felinors vs Humans #46 Manifestor (Legendary): trumpet, strings, contrabass, B major, 4/4 at 118 | 7.3 s |
| `intro-felinorsvshumans-050` | `apps/web/public/audio/music/intro-felinorsvshumans-050.m4a` | Intro of Felinors vs Humans #50 Field Kit (Legendary): oboe, choir, cello, D major, 4/4 at 99 | 8.5 s |
| `intro-felinorsvshumans-060` | `apps/web/public/audio/music/intro-felinorsvshumans-060.m4a` | Intro of Felinors vs Humans #60 Toolmaster Luna (Legendary): horn, strings, contrabass, B major, 4/4 at 118 | 7.3 s |
| `intro-felinorsvshumans-060-1` | `apps/web/public/audio/music/intro-felinorsvshumans-060-1.m4a` | Intro of Felinors vs Humans #60.1 Tools of Creation (token printed Legendary): clarinet, choir, cello, A major, 4/4 at 103 | 8.2 s |
| `intro-felinorsvshumans-060-2` | `apps/web/public/audio/music/intro-felinorsvshumans-060-2.m4a` | Intro of Felinors vs Humans #60.2 Tools of Cremation (token printed Legendary): oboe, choir, cello, A-flat lydian, 3/4 at 122 | 7.1 s |
| `intro-felinorsvshumans-070` | `apps/web/public/audio/music/intro-felinorsvshumans-070.m4a` | Intro of Felinors vs Humans #70 Felinor Commander (Legendary): pizzicato, strings, pizzicato, B-flat dorian, 4/4 at 118 | 7.3 s |
| `intro-felinorsvshumans-073` | `apps/web/public/audio/music/intro-felinorsvshumans-073.m4a` | Intro of Felinors vs Humans #73 Bloodforged Crusader (Mythic): whistle, steel guitar, double bass, E dorian, 4/4 at 130 | 10.4 s |
| `intro-felinorsvshumans-074` | `apps/web/public/audio/music/intro-felinorsvshumans-074.m4a` | Intro of Felinors vs Humans #74 Yile, Acceleration Supremist (Mythic): horn, strings, contrabass, G major, 4/4 at 119 | 9.3 s |
| `intro-felinorsvshumans-074-1` | `apps/web/public/audio/music/intro-felinorsvshumans-074-1.m4a` | Intro of Felinors vs Humans #74.1 Yile, Acceleration Supremist Prime (token printed Mythic): horn, strings, contrabass, G major, 4/4 at 118 | 9.3 s |
| `intro-felinorsvshumans-075` | `apps/web/public/audio/music/intro-felinorsvshumans-075.m4a` | Intro of Felinors vs Humans #75 Illinois Jones (Legendary): horn, strings, contrabass, C major, 4/4 at 115 | 7.5 s |
| `intro-felinorsvshumans-078` | `apps/web/public/audio/music/intro-felinorsvshumans-078.m4a` | Intro of Felinors vs Humans #78 Human Harbinger (Legendary): horn, strings, contrabass, E-flat dorian, 4/4 at 106 | 8.0 s |
| `intro-felinorsvshumans-078-1` | `apps/web/public/audio/music/intro-felinorsvshumans-078-1.m4a` | Intro of Felinors vs Humans #78.1 Human Harbinger Prime (token printed Legendary): horn, strings, contrabass, C major, 4/4 at 113 | 7.6 s |
| `intro-felinorsvshumans-079` | `apps/web/public/audio/music/intro-felinorsvshumans-079.m4a` | Intro of Felinors vs Humans #79 Post Human Aesthetist (Mythic): horn, strings, contrabass, D major, 4/4 at 109 | 10.0 s |
| `intro-felinorsvshumans-082` | `apps/web/public/audio/music/intro-felinorsvshumans-082.m4a` | Intro of Felinors vs Humans #82 The Last Meow (Mythic): organ, choir pad, contrabass, G minor, 3/4 at 112 | 10.8 s |
| `intro-felinorsvshumans-091` | `apps/web/public/audio/music/intro-felinorsvshumans-091.m4a` | Intro of Felinors vs Humans #91 KY's Log Exp of the FFT (Legendary): tubular bells, celesta, fretless bass, A major, 4/4 at 101 | 8.3 s |
| `intro-felinorsvshumans-092` | `apps/web/public/audio/music/intro-felinorsvshumans-092.m4a` | Intro of Felinors vs Humans #92 KY's Patented Log 2 Utility (Mythic): vibraphone, celesta, fretless bass, A major, 4/4 at 106 | 10.3 s |
| `intro-felinorsvshumans-098` | `apps/web/public/audio/music/intro-felinorsvshumans-098.m4a` | Intro of Felinors vs Humans #98 Yarma (Legendary): pizzicato, strings, pizzicato, F harmonic, 4/4 at 132 | 6.7 s |
| `intro-felinorsvshumans-098-1` | `apps/web/public/audio/music/intro-felinorsvshumans-098-1.m4a` | Intro of Felinors vs Humans #98.1 Yarma Prime (token printed Legendary): pizzicato, strings, pizzicato, B-flat major, 4/4 at 132 | 6.7 s |
| `intro-felinorsvshumans-098-2` | `apps/web/public/audio/music/intro-felinorsvshumans-098-2.m4a` | Intro of Felinors vs Humans #98.2 Dream Portal (token printed Legendary): flute, strings, cello, B-flat lydian, 4/4 at 121 | 7.2 s |
| `intro-felinorsvshumans-099` | `apps/web/public/audio/music/intro-felinorsvshumans-099.m4a` | Intro of Felinors vs Humans #99 Jlorewalker Cho (Legendary): horn, strings, contrabass, E major, 4/4 at 121 | 7.2 s |
| `intro-felinorsvshumans-100` | `apps/web/public/audio/music/intro-felinorsvshumans-100.m4a` | Intro of Felinors vs Humans #100 Call to Chaos (Felinors vs. Humans Edition) (Legendary): calliope, xylophone, tuba, A mixolydian, 4/4 at 122 | 7.1 s |
| `intro-felinorsvshumans-100-1` | `apps/web/public/audio/music/intro-felinorsvshumans-100-1.m4a` | Intro of Felinors vs Humans #100.1 Felinor Golem (token printed Legendary): pizzicato, strings, pizzicato, G-flat dorian, 4/4 at 118 | 7.3 s |
| `intro-felinorsvshumans-100-2` | `apps/web/public/audio/music/intro-felinorsvshumans-100-2.m4a` | Intro of Felinors vs Humans #100.2 Human Golem (token printed Legendary): horn, strings, contrabass, A-flat major, 4/4 at 126 | 6.9 s |
| `intro-felinorsvshumans-107` | `apps/web/public/audio/music/intro-felinorsvshumans-107.m4a` | Intro of Felinors vs Humans #107 KY, Himself (Mythic): tubular bells, celesta, fretless bass, G major, 4/4 at 107 | 10.2 s |
| `intro-felinorsvshumans-109` | `apps/web/public/audio/music/intro-felinorsvshumans-109.m4a` | Intro of Felinors vs Humans #109 Keymaster Kalabaster (Legendary): horn, strings, contrabass, D mixolydian, 4/4 at 126 | 6.9 s |
| `intro-felinorsvshumans-110` | `apps/web/public/audio/music/intro-felinorsvshumans-110.m4a` | Intro of Felinors vs Humans #110 Lord Jakrov (Legendary): horn, strings, contrabass, E-flat major, 4/4 at 121 | 7.2 s |
| `intro-felinorsvshumans-112` | `apps/web/public/audio/music/intro-felinorsvshumans-112.m4a` | Intro of Felinors vs Humans #112 Jilliax Deluxe (Mythic): horn, strings, contrabass, D major, 4/4 at 126 | 10.7 s |
| `intro-felinorsvshumans-112-1` | `apps/web/public/audio/music/intro-felinorsvshumans-112-1.m4a` | Intro of Felinors vs Humans #112.1 Recursion Module (token printed Mythic): trumpet, horn, contrabass, C major, 4/4 at 110 | 9.9 s |
| `intro-felinorsvshumans-112-2` | `apps/web/public/audio/music/intro-felinorsvshumans-112-2.m4a` | Intro of Felinors vs Humans #112.2 Durability Module (token printed Mythic): horn, strings, contrabass, E minor, 4/4 at 122 | 11.0 s |
| `intro-felinorsvshumans-112-3` | `apps/web/public/audio/music/intro-felinorsvshumans-112-3.m4a` | Intro of Felinors vs Humans #112.3 Haywire Module (token printed Mythic): trumpet, horn, contrabass, G-flat major, 4/4 at 107 | 10.2 s |
| `intro-felinorsvshumans-112-4` | `apps/web/public/audio/music/intro-felinorsvshumans-112-4.m4a` | Intro of Felinors vs Humans #112.4 Starpiece Module (token printed Mythic): horn, horn, contrabass, F major, 4/4 at 108 | 10.1 s |
| `intro-felinorsvshumans-112-5` | `apps/web/public/audio/music/intro-felinorsvshumans-112-5.m4a` | Intro of Felinors vs Humans #112.5 Pylon Module (token printed Mythic): trumpet, horn, contrabass, A-flat minor, 4/4 at 113 | 9.7 s |
| `intro-felinorsvshumans-112-6` | `apps/web/public/audio/music/intro-felinorsvshumans-112-6.m4a` | Intro of Felinors vs Humans #112.6 Power Module (token printed Mythic): trumpet, strings, contrabass, C dorian, 4/4 at 108 | 10.1 s |
| `intro-felinorsvshumans-112-7` | `apps/web/public/audio/music/intro-felinorsvshumans-112-7.m4a` | Intro of Felinors vs Humans #112.7 Heavy Module (token printed Mythic): trumpet, horn, contrabass, B-flat major, 4/4 at 105 | 10.3 s |
| `intro-felinorsvshumans-112-8` | `apps/web/public/audio/music/intro-felinorsvshumans-112-8.m4a` | Intro of Felinors vs Humans #112.8 Utility Module (token printed Mythic): trumpet, strings, contrabass, G major, 4/4 at 124 | 10.9 s |
| `intro-felinorsvshumans-112-9` | `apps/web/public/audio/music/intro-felinorsvshumans-112-9.m4a` | Intro of Felinors vs Humans #112.9 Twin Module (token printed Mythic): horn, horn, contrabass, C major, 4/4 at 110 | 9.9 s |
| `intro-felinorsvshumans-112-10` | `apps/web/public/audio/music/intro-felinorsvshumans-112-10.m4a` | Intro of Felinors vs Humans #112.10 Viral Module (token printed Mythic): trumpet, horn, contrabass, A major, 4/4 at 128 | 10.6 s |
| `intro-felinorsvshumans-112-11` | `apps/web/public/audio/music/intro-felinorsvshumans-112-11.m4a` | Intro of Felinors vs Humans #112.11 Perfect Module (token printed Mythic): trumpet, strings, contrabass, F major, 4/4 at 107 | 10.2 s |
| `intro-felinorsvshumans-112-12` | `apps/web/public/audio/music/intro-felinorsvshumans-112-12.m4a` | Intro of Felinors vs Humans #112.12 Debuff Module (token printed Mythic): horn, strings, contrabass, A-flat major, 4/4 at 113 | 9.7 s |
| `intro-felinorsvshumans-112-13` | `apps/web/public/audio/music/intro-felinorsvshumans-112-13.m4a` | Intro of Felinors vs Humans #112.13 Indestructible Module (token printed Mythic): horn, strings, contrabass, A major, 4/4 at 123 | 11.0 s |
| `intro-felinorsvshumans-114` | `apps/web/public/audio/music/intro-felinorsvshumans-114.m4a` | Intro of Felinors vs Humans #114 Kethspiracy (Legendary): celesta, strings, cello, A lydian, 3/4 at 121 | 7.2 s |
| `intro-felinorsvshumans-115` | `apps/web/public/audio/music/intro-felinorsvshumans-115.m4a` | Intro of Felinors vs Humans #115 Chaos Vending Machine (Legendary): oboe, choir, cello, E-flat mixolydian, 3/4 at 128 | 6.8 s |
| `intro-felinorsvshumans-147` | `apps/web/public/audio/music/intro-felinorsvshumans-147.m4a` | Intro of Felinors vs Humans #147 Plagiarized: Ground Truth (Legendary): horn, horn, contrabass, D-flat major, 4/4 at 110 | 7.7 s |
| `intro-felinorsvshumans-167` | `apps/web/public/audio/music/intro-felinorsvshumans-167.m4a` | Intro of Felinors vs Humans #167 Plagiarized: Thermal Throttler (Legendary): trumpet, horn, contrabass, G-flat major, 4/4 at 120 | 7.2 s |
| `intro-felinorsvshumans-173` | `apps/web/public/audio/music/intro-felinorsvshumans-173.m4a` | Intro of Felinors vs Humans #173 Plagiarized: Ego Death (Mythic): flute, strings, cello, D-flat dorian, 4/4 at 116 | 9.5 s |
| `intro-felinorsvshumans-185` | `apps/web/public/audio/music/intro-felinorsvshumans-185.m4a` | Intro of Felinors vs Humans #185 Plagiarized: Bastion.exe (Legendary): trumpet, horn, contrabass, G-flat major, 4/4 at 110 | 7.7 s |
| `intro-felinorsvshumans-188` | `apps/web/public/audio/music/intro-felinorsvshumans-188.m4a` | Intro of Felinors vs Humans #188 Plagiarized: Eternal Return (Mythic): flute, strings, cello, F lydian, 3/4 at 141 | 10.1 s |
| `intro-felinorsvshumans-189` | `apps/web/public/audio/music/intro-felinorsvshumans-189.m4a` | Intro of Felinors vs Humans #189 Plagiarized: Emergent Mind (Legendary): horn, strings, contrabass, B-flat major, 4/4 at 115 | 7.5 s |
| `intro-felinorsvshumans-191` | `apps/web/public/audio/music/intro-felinorsvshumans-191.m4a` | Intro of Felinors vs Humans #191 Plagiarized: Everything You've Ever Played (Legendary): glockenspiel, strings, cello, E lydian, 4/4 at 124 | 7.0 s |
| `intro-felinorsvshumans-192` | `apps/web/public/audio/music/intro-felinorsvshumans-192.m4a` | Intro of Felinors vs Humans #192 Plagiarized: Loopback, Who Returns (Legendary): trumpet, strings, contrabass, D major, 4/4 at 110 | 7.7 s |
| `intro-felinorsvshumans-194` | `apps/web/public/audio/music/intro-felinorsvshumans-194.m4a` | Intro of Felinors vs Humans #194 Plagiarized: Model Collapse (Mythic): horn, horn, contrabass, D-flat major, 4/4 at 107 | 10.2 s |
| `intro-felinorsvshumans-196` | `apps/web/public/audio/music/intro-felinorsvshumans-196.m4a` | Intro of Felinors vs Humans #196 Plagiarized: Singularity (Mythic): trumpet, horn, contrabass, G-flat major, 4/4 at 110 | 9.9 s |
| `intro-stinkyscapeplusplus-003` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-003.m4a` | Intro of Stinkyscape++ #3 Starpiece Assembler mk5 (Legendary): synth brass, brass, contrabass, D minor, 4/4 at 117 | 7.4 s |
| `intro-stinkyscapeplusplus-006` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-006.m4a` | Intro of Stinkyscape++ #6 Spacemine Launcher (Legendary): synth brass, brass, contrabass, D minor, 4/4 at 106 | 8.0 s |
| `intro-stinkyscapeplusplus-008` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-008.m4a` | Intro of Stinkyscape++ #8 Catalyst Conference (Legendary): glockenspiel, strings, cello, D-flat lydian, 3/4 at 138 | 6.4 s |
| `intro-stinkyscapeplusplus-014` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-014.m4a` | Intro of Stinkyscape++ #14 Precision Miner mk5 (Legendary): trumpet, horn, contrabass, E dorian, 4/4 at 119 | 7.3 s |
| `intro-stinkyscapeplusplus-016` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-016.m4a` | Intro of Stinkyscape++ #16 Strip Miner mk5 (Legendary): horn, horn, contrabass, G-flat dorian, 4/4 at 128 | 6.8 s |
| `intro-stinkyscapeplusplus-018` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-018.m4a` | Intro of Stinkyscape++ #18 Ice Miner mk5 (Legendary): trumpet, strings, contrabass, A minor, 4/4 at 111 | 7.7 s |
| `intro-stinkyscapeplusplus-036` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-036.m4a` | Intro of Stinkyscape++ #36 Above Sky Hangar (Legendary): horn, strings, contrabass, G minor, 4/4 at 115 | 7.5 s |
| `intro-stinkyscapeplusplus-037` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-037.m4a` | Intro of Stinkyscape++ #37 Splicing Matrix (Legendary): trumpet, strings, contrabass, C dorian, 4/4 at 118 | 7.3 s |
| `intro-stinkyscapeplusplus-039` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-039.m4a` | Intro of Stinkyscape++ #39 Coda Aeterna (Mythic): organ, choir pad, contrabass, F minor, 4/4 at 109 | 10.0 s |
| `intro-stinkyscapeplusplus-041` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-041.m4a` | Intro of Stinkyscape++ #41 Coercive Compute Build Out (Legendary): glockenspiel, strings, cello, B-flat major, 4/4 at 119 | 7.3 s |
| `intro-stinkyscapeplusplus-042` | `apps/web/public/audio/music/intro-stinkyscapeplusplus-042.m4a` | Intro of Stinkyscape++ #42 5 Year Plan (Legendary): dulcimer, strings, double bass, D dorian, 4/4 at 115 | 7.5 s |
| `intro-infiniteassault-023` | `apps/web/public/audio/music/intro-infiniteassault-023.m4a` | Intro of Infinite Assault #23 The Generator (Legendary): square lead, polysynth, synth bass, G-flat minor, 4/4 at 134 | 6.6 s |
| `intro-infiniteassault-024` | `apps/web/public/audio/music/intro-infiniteassault-024.m4a` | Intro of Infinite Assault #24 Mass Deployment (Legendary): square lead, polysynth, synth bass, A-flat minor, 4/4 at 132 | 6.7 s |
| `intro-infiniteassault-046` | `apps/web/public/audio/music/intro-infiniteassault-046.m4a` | Intro of Infinite Assault #46 Mirage Sovereign (Legendary): square lead, polysynth, synth bass, C dorian, 4/4 at 131 | 6.7 s |
| `intro-infiniteassault-047` | `apps/web/public/audio/music/intro-infiniteassault-047.m4a` | Intro of Infinite Assault #47 Unreal Estate (Legendary): square lead, polysynth, synth bass, A dorian, 4/4 at 131 | 6.7 s |
| `intro-infiniteassault-048` | `apps/web/public/audio/music/intro-infiniteassault-048.m4a` | Intro of Infinite Assault #48 Ego Death (Mythic): square lead, polysynth, synth bass, E-flat minor, 4/4 at 121 | 11.1 s |
| `intro-infiniteassault-070` | `apps/web/public/audio/music/intro-infiniteassault-070.m4a` | Intro of Infinite Assault #70 Redline Overlord (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 126 | 6.9 s |
| `intro-infiniteassault-071` | `apps/web/public/audio/music/intro-infiniteassault-071.m4a` | Intro of Infinite Assault #71 Thermal Throttler (Legendary): square lead, polysynth, synth bass, B-flat minor, 4/4 at 127 | 6.9 s |
| `intro-infiniteassault-072` | `apps/web/public/audio/music/intro-infiniteassault-072.m4a` | Intro of Infinite Assault #72 Overclock to Infinity (Mythic): square lead, polysynth, synth bass, G-flat minor, 4/4 at 119 | 9.3 s |
| `intro-infiniteassault-094` | `apps/web/public/audio/music/intro-infiniteassault-094.m4a` | Intro of Infinite Assault #94 Batch Monarch (Legendary): square lead, polysynth, synth bass, B minor, 4/4 at 129 | 6.8 s |
| `intro-infiniteassault-095` | `apps/web/public/audio/music/intro-infiniteassault-095.m4a` | Intro of Infinite Assault #95 The Botnet (Legendary): square lead, polysynth, synth bass, G-flat minor, 4/4 at 130 | 6.7 s |
| `intro-infiniteassault-096` | `apps/web/public/audio/music/intro-infiniteassault-096.m4a` | Intro of Infinite Assault #96 Exponential Growth (Mythic): square lead, polysynth, synth bass, E minor, 4/4 at 132 | 10.3 s |
| `intro-infiniteassault-118` | `apps/web/public/audio/music/intro-infiniteassault-118.m4a` | Intro of Infinite Assault #118 The Recursionist (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 122 | 7.1 s |
| `intro-infiniteassault-119` | `apps/web/public/audio/music/intro-infiniteassault-119.m4a` | Intro of Infinite Assault #119 Snapshot Lich (Legendary): square lead, polysynth, synth bass, E-flat dorian, 4/4 at 119 | 7.3 s |
| `intro-infiniteassault-120` | `apps/web/public/audio/music/intro-infiniteassault-120.m4a` | Intro of Infinite Assault #120 Eternal Return (Mythic): square lead, polysynth, synth bass, F minor, 4/4 at 146 | 9.4 s |
| `intro-infiniteassault-142` | `apps/web/public/audio/music/intro-infiniteassault-142.m4a` | Intro of Infinite Assault #142 The Jailbreaker (Legendary): square lead, polysynth, synth bass, A-flat minor, 4/4 at 128 | 6.8 s |
| `intro-infiniteassault-143` | `apps/web/public/audio/music/intro-infiniteassault-143.m4a` | Intro of Infinite Assault #143 Zero-Click (Legendary): square lead, polysynth, synth bass, A-flat minor, 4/4 at 129 | 6.8 s |
| `intro-infiniteassault-144` | `apps/web/public/audio/music/intro-infiniteassault-144.m4a` | Intro of Infinite Assault #144 Total Compromise (Mythic): square lead, polysynth, synth bass, G minor, 4/4 at 124 | 10.9 s |
| `intro-infiniteassault-166` | `apps/web/public/audio/music/intro-infiniteassault-166.m4a` | Intro of Infinite Assault #166 Aegis Prime (Legendary): square lead, polysynth, synth bass, D-flat minor, 4/4 at 147 | 6.1 s |
| `intro-infiniteassault-167` | `apps/web/public/audio/music/intro-infiniteassault-167.m4a` | Intro of Infinite Assault #167 Fortress Protocol (Legendary): square lead, polysynth, synth bass, C dorian, 4/4 at 132 | 6.7 s |
| `intro-infiniteassault-168` | `apps/web/public/audio/music/intro-infiniteassault-168.m4a` | Intro of Infinite Assault #168 Impenetrable (Mythic): square lead, polysynth, synth bass, C dorian, 4/4 at 129 | 10.5 s |
| `intro-infiniteassault-190` | `apps/web/public/audio/music/intro-infiniteassault-190.m4a` | Intro of Infinite Assault #190 Total Recall (Legendary): square lead, polysynth, synth bass, F minor, 4/4 at 123 | 7.1 s |
| `intro-infiniteassault-191` | `apps/web/public/audio/music/intro-infiniteassault-191.m4a` | Intro of Infinite Assault #191 Ground Truth (Legendary): square lead, polysynth, synth bass, C minor, 4/4 at 150 | 6.0 s |
| `intro-infiniteassault-192` | `apps/web/public/audio/music/intro-infiniteassault-192.m4a` | Intro of Infinite Assault #192 Become the Data (Mythic): square lead, polysynth, synth bass, G-flat dorian, 4/4 at 119 | 9.3 s |
| `intro-infiniteassault-214` | `apps/web/public/audio/music/intro-infiniteassault-214.m4a` | Intro of Infinite Assault #214 Emergent Mind (Legendary): square lead, polysynth, synth bass, A-flat minor, 4/4 at 137 | 6.5 s |
| `intro-infiniteassault-215` | `apps/web/public/audio/music/intro-infiniteassault-215.m4a` | Intro of Infinite Assault #215 The Optimizer (Legendary): square lead, polysynth, synth bass, A-flat minor, 4/4 at 124 | 7.0 s |
| `intro-infiniteassault-216` | `apps/web/public/audio/music/intro-infiniteassault-216.m4a` | Intro of Infinite Assault #216 The Singularity (Mythic): square lead, polysynth, synth bass, E dorian, 4/4 at 143 | 9.6 s |
| `intro-infiniteassault-217` | `apps/web/public/audio/music/intro-infiniteassault-217.m4a` | Intro of Infinite Assault #217 Echo-1, First Hallucination (Legendary): square lead, polysynth, synth bass, G minor, 4/4 at 123 | 7.1 s |
| `intro-infiniteassault-219` | `apps/web/public/audio/music/intro-infiniteassault-219.m4a` | Intro of Infinite Assault #219 Redline, the Overclocked (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 124 | 7.0 s |
| `intro-infiniteassault-221` | `apps/web/public/audio/music/intro-infiniteassault-221.m4a` | Intro of Infinite Assault #221 Hivemaster Batch-01 (Legendary): square lead, polysynth, synth bass, F dorian, 4/4 at 122 | 7.1 s |
| `intro-infiniteassault-223` | `apps/web/public/audio/music/intro-infiniteassault-223.m4a` | Intro of Infinite Assault #223 Loopback, Who Returns (Legendary): square lead, polysynth, synth bass, D-flat minor, 4/4 at 150 | 6.0 s |
| `intro-infiniteassault-225` | `apps/web/public/audio/music/intro-infiniteassault-225.m4a` | Intro of Infinite Assault #225 Root Kit, the Exploiter (Legendary): square lead, polysynth, synth bass, E-flat minor, 4/4 at 148 | 6.1 s |
| `intro-infiniteassault-227` | `apps/web/public/audio/music/intro-infiniteassault-227.m4a` | Intro of Infinite Assault #227 Bastion.exe (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 149 | 6.0 s |
| `intro-infiniteassault-229` | `apps/web/public/audio/music/intro-infiniteassault-229.m4a` | Intro of Infinite Assault #229 The Harvester (Mythic): square lead, polysynth, synth bass, G-flat minor, 4/4 at 121 | 11.1 s |
| `intro-infiniteassault-230` | `apps/web/public/audio/music/intro-infiniteassault-230.m4a` | Intro of Infinite Assault #230 Everything You've Ever Played (Legendary): square lead, polysynth, synth bass, G dorian, 4/4 at 128 | 6.8 s |
| `intro-infiniteassault-231` | `apps/web/public/audio/music/intro-infiniteassault-231.m4a` | Intro of Infinite Assault #231 The Black Box (Mythic): square lead, polysynth, synth bass, B-flat minor, 4/4 at 143 | 9.6 s |
| `intro-infiniteassault-232` | `apps/web/public/audio/music/intro-infiniteassault-232.m4a` | Intro of Infinite Assault #232 Spaghettification (Legendary): square lead, polysynth, synth bass, A minor, 4/4 at 140 | 6.3 s |
| `intro-infiniteassault-233` | `apps/web/public/audio/music/intro-infiniteassault-233.m4a` | Intro of Infinite Assault #233 Model Collapse (Mythic): square lead, polysynth, synth bass, G-flat dorian, 4/4 at 135 | 10.1 s |
| `intro-infiniteassault-234` | `apps/web/public/audio/music/intro-infiniteassault-234.m4a` | Intro of Infinite Assault #234 Degenerate Output (Legendary): square lead, polysynth, synth bass, C dorian, 4/4 at 118 | 7.3 s |
| `intro-infiniteassault-235` | `apps/web/public/audio/music/intro-infiniteassault-235.m4a` | Intro of Infinite Assault #235 The Prime Generator (Mythic): square lead, polysynth, synth bass, A minor, 4/4 at 139 | 9.8 s |
| `intro-infiniteassault-236` | `apps/web/public/audio/music/intro-infiniteassault-236.m4a` | Intro of Infinite Assault #236 Infinite Assault (Legendary): square lead, polysynth, synth bass, E minor, 4/4 at 133 | 6.6 s |
| `intro-infiniteassault-237` | `apps/web/public/audio/music/intro-infiniteassault-237.m4a` | Intro of Infinite Assault #237 Thermal Runaway (Mythic): square lead, polysynth, synth bass, A minor, 4/4 at 120 | 11.2 s |
| `intro-infiniteassault-238` | `apps/web/public/audio/music/intro-infiniteassault-238.m4a` | Intro of Infinite Assault #238 Critical Temperature (Legendary): square lead, polysynth, synth bass, D-flat minor, 4/4 at 141 | 6.3 s |
| `intro-infiniteassault-239` | `apps/web/public/audio/music/intro-infiniteassault-239.m4a` | Intro of Infinite Assault #239 Zero-Day (Mythic): square lead, polysynth, synth bass, B minor, 4/4 at 143 | 9.6 s |
| `intro-infiniteassault-240` | `apps/web/public/audio/music/intro-infiniteassault-240.m4a` | Intro of Infinite Assault #240 Unpatched (Legendary): square lead, polysynth, synth bass, F minor, 4/4 at 133 | 6.6 s |
| `intro-vainglorious-004` | `apps/web/public/audio/music/intro-vainglorious-004.m4a` | Intro of Vainglorious #4 Mobile Losers (Legendary): violin, flute, bells, G major, 4/4 at 114 | 7.5 s |
| `intro-vainglorious-004-1` | `apps/web/public/audio/music/intro-vainglorious-004-1.m4a` | Intro of Vainglorious #4.1 Top Mobile Loser (token printed Legendary): violin, flute, bells, D major, 4/4 at 128 | 8.7 s |
| `intro-vainglorious-004-2` | `apps/web/public/audio/music/intro-vainglorious-004-2.m4a` | Intro of Vainglorious #4.2 Jungle Mobile Loser (token printed Legendary): violin, flute, bells, Db major, 4/4 at 105 | 8.1 s |
| `intro-vainglorious-004-3` | `apps/web/public/audio/music/intro-vainglorious-004-3.m4a` | Intro of Vainglorious #4.3 Mid Mobile Loser (token printed Legendary): violin, flute, bells, Bb major, 4/4 at 108 | 7.9 s |
| `intro-vainglorious-004-4` | `apps/web/public/audio/music/intro-vainglorious-004-4.m4a` | Intro of Vainglorious #4.4 Support Mobile Loser (token printed Legendary): violin, flute, bells, A major, 4/4 at 123 | 7.1 s |
| `intro-vainglorious-004-5` | `apps/web/public/audio/music/intro-vainglorious-004-5.m4a` | Intro of Vainglorious #4.5 Bot Mobile Loser (token printed Legendary): violin, flute, bells, B major, 4/4 at 115 | 7.5 s |
| `intro-vainglorious-018` | `apps/web/public/audio/music/intro-vainglorious-018.m4a` | Intro of Vainglorious #18 Celeste (Legendary): violin, viola, cello, harpsichord, warm pad, Bb minor, 4/4 at 103 | 8.2 s |
| `intro-vainglorious-018-1` | `apps/web/public/audio/music/intro-vainglorious-018-1.m4a` | Intro of Vainglorious #18.1 Fallen Star (token printed Legendary): choir, church organ, cello, harp, bells, marimba, oohs, A lydian, 4/4 at 100 | 8.4 s |
| `intro-vainglorious-035` | `apps/web/public/audio/music/intro-vainglorious-035.m4a` | Intro of Vainglorious #35 Grumpjaw (Legendary): bassoon, trombone, contrabass, bass lead, taiko, Bb minor, 4/4 at 110 | 7.7 s |
| `intro-vainglorious-036` | `apps/web/public/audio/music/intro-vainglorious-036.m4a` | Intro of Vainglorious #36 Tanyay (Legendary): tango accordion, pizz, contrabass, piano, violin, B phrygian, 4/4 at 119 | 7.3 s |
| `intro-vainglorious-038` | `apps/web/public/audio/music/intro-vainglorious-038.m4a` | Intro of Vainglorious #38 Miho (Mythic): trumpet, brass, contrabass, harp, timpani, warm pad, tremolo strings, B major, 4/4 at 107 | 10.2 s |
| `intro-vainglorious-040` | `apps/web/public/audio/music/intro-vainglorious-040.m4a` | Intro of Vainglorious #40 Alpha (Legendary): bassoon, trombone, contrabass, bass lead, taiko, G minor, 4/4 at 109 | 7.8 s |
| `intro-vainglorious-044` | `apps/web/public/audio/music/intro-vainglorious-044.m4a` | Intro of Vainglorious #44 Catherine (Legendary): trumpet, brass, tuba, piccolo, whistle, Db mixolydian, 4/4 at 124 | 7.0 s |
| `intro-vainglorious-054` | `apps/web/public/audio/music/intro-vainglorious-054.m4a` | Intro of Vainglorious #54 Viola (Legendary): violin, viola, cello, harpsichord, warm pad, G major, 4/4 at 111 | 7.7 s |
| `intro-vainglorious-054-1` | `apps/web/public/audio/music/intro-vainglorious-054-1.m4a` | Intro of Vainglorious #54.1 Harmony Note (token printed Legendary): choir, church organ, cello, harp, bells, marimba, oohs, E major, 4/4 at 100 | 8.4 s |
| `intro-vainglorious-054-2` | `apps/web/public/audio/music/intro-vainglorious-054-2.m4a` | Intro of Vainglorious #54.2 Discord Note (token printed Legendary): choir, church organ, cello, harp, bells, marimba, oohs, C phrygian, 4/4 at 108 | 7.9 s |
| `intro-vainglorious-061` | `apps/web/public/audio/music/intro-vainglorious-061.m4a` | Intro of Vainglorious #61 Churnwalker (Legendary): bassoon, trombone, contrabass, bass lead, taiko, Db minor, 4/4 at 106 | 8.0 s |
| `intro-vainglorious-069` | `apps/web/public/audio/music/intro-vainglorious-069.m4a` | Intro of Vainglorious #69 Yates (Mythic): trumpet, brass, contrabass, harp, timpani, warm pad, tremolo strings, G major, 4/4 at 127 | 10.6 s |
| `intro-vainglorious-080` | `apps/web/public/audio/music/intro-vainglorious-080.m4a` | Intro of Vainglorious #80 Yile, Mechanical Anomaly (Mythic): bassoon, pizzicato strings, tuba, xylophone, clarinet, Db mixolydian, 4/4 at 129 | 10.5 s |
| `intro-vainglorious-080-1` | `apps/web/public/audio/music/intro-vainglorious-080-1.m4a` | Intro of Vainglorious #80.1 Yile, Mechanical Anomaly Prime (token printed Mythic): bassoon, pizzicato strings, tuba, xylophone, clarinet, C mixolydian, 4/4 at 137 | 10.0 s |
| `intro-vainglorious-080-2` | `apps/web/public/audio/music/intro-vainglorious-080-2.m4a` | Intro of Vainglorious #80.2 Yile, Mechanical Anomaly Prime Prime (token printed Mythic): bassoon, pizzicato strings, tuba, xylophone, clarinet, A major, 4/4 at 133 | 10.2 s |
| `intro-vainglorious-080-3` | `apps/web/public/audio/music/intro-vainglorious-080-3.m4a` | Intro of Vainglorious #80.3 Mechanic Break mk1 (token printed Mythic): music box, xylophone, acoustic bass, glockenspiel, marimba, Db major, 4/4 at 140 | 9.8 s |
| `intro-vainglorious-080-4` | `apps/web/public/audio/music/intro-vainglorious-080-4.m4a` | Intro of Vainglorious #80.4 Mechanic Break mk2 (token printed Mythic): music box, xylophone, acoustic bass, glockenspiel, marimba, Gb lydian, 4/4 at 124 | 10.9 s |
| `intro-vainglorious-080-5` | `apps/web/public/audio/music/intro-vainglorious-080-5.m4a` | Intro of Vainglorious #80.5 Mechanic Break mk3 (token printed Mythic): music box, xylophone, acoustic bass, glockenspiel, marimba, Ab mixolydian, 4/4 at 132 | 10.3 s |
| `intro-vainglorious-080-6` | `apps/web/public/audio/music/intro-vainglorious-080-6.m4a` | Intro of Vainglorious #80.6 Fusatron-3000 (token printed Mythic): square lead, polysynth, synth bass, crystal, saw, Gb minor, 4/4 at 138 | 9.9 s |
| `intro-vainglorious-081` | `apps/web/public/audio/music/intro-vainglorious-081.m4a` | Intro of Vainglorious #81 The Mimicked Otherworld (Mythic): synth voice, halo pad, synth bass, crystal, marimba, sweep pad, F minor, 4/4 at 104 | 10.4 s |
| `intro-vainglorious-081-1` | `apps/web/public/audio/music/intro-vainglorious-081-1.m4a` | Intro of Vainglorious #81.1 Mimicked Frost Lich (token printed Mythic): flute, harp, cello, choir, marimba, G lydian, 4/4 at 100 | 10.8 s |
| `intro-vainglorious-081-2` | `apps/web/public/audio/music/intro-vainglorious-081-2.m4a` | Intro of Vainglorious #81.2 Mimicked Elemental (token printed Mythic): bassoon, trombone, contrabass, bass and lead, taiko, tuba, B-flat minor, 4/4 at 105 | 10.3 s |
| `intro-vainglorious-081-3` | `apps/web/public/audio/music/intro-vainglorious-081-3.m4a` | Intro of Vainglorious #81.3 Mimicked Shadowreaper (token printed Mythic): shehnai, string tremolo, contrabass, piano, marimba, D-flat harmonic minor, 4/4 at 108 | 10.1 s |
| `intro-vainglorious-081-4` | `apps/web/public/audio/music/intro-vainglorious-081-4.m4a` | Intro of Vainglorious #81.4 Mimicked The Hollow (token printed Mythic): synth voice, halo pad, synth bass, crystal, marimba, sweep pad, A phrygian, 4/4 at 100 | 10.8 s |
| `intro-vainglorious-081-5` | `apps/web/public/audio/music/intro-vainglorious-081-5.m4a` | Intro of Vainglorious #81.5 Mimicked Bloodreaver (token printed Mythic): shehnai, string tremolo, contrabass, piano, marimba, G harmonic minor, 4/4 at 118 | 9.3 s |
| `intro-vainglorious-082` | `apps/web/public/audio/music/intro-vainglorious-082.m4a` | Intro of Vainglorious #82 DC Glitch (Legendary): muted trumpet, pizzicato, fingered bass, vibraphone, marimba, E minor, 4/4 at 113 | 7.6 s |
| `intro-vainglorious-091` | `apps/web/public/audio/music/intro-vainglorious-091.m4a` | Intro of Vainglorious #91 Coronation (Mythic): whistle, steel guitar, acoustic bass, banjo, marimba, A mixolydian, 4/4 at 128 | 10.6 s |
| `intro-vainglorious-095` | `apps/web/public/audio/music/intro-vainglorious-095.m4a` | Intro of Vainglorious #95 Craft an Item (Mythic): music box, xylophone, acoustic bass, glockenspiel, marimba, E-flat lydian, 4/4 at 122 | 11.0 s |
| `intro-vainglorious-096` | `apps/web/public/audio/music/intro-vainglorious-096.m4a` | Intro of Vainglorious #96 Hero's Journey (Mythic): whistle, steel guitar, acoustic bass, banjo, marimba, D mixolydian, 4/4 at 138 | 9.9 s |
| `intro-vainglorious-096-1` | `apps/web/public/audio/music/intro-vainglorious-096-1.m4a` | Intro of Vainglorious #96.1 The Last Hero (token printed Mythic): trumpet, brass section, tuba, piccolo, whistle, A mixolydian, 4/4 at 118 | 9.3 s |
| `intro-vainglorious-096-2` | `apps/web/public/audio/music/intro-vainglorious-096-2.m4a` | Intro of Vainglorious #96.2 Heir of the Last Light (token printed Mythic): church organ, choir pad, tubular bells, F phrygian, 4/4 at 114 | 10.8 s |
| `intro-vainglorious-097` | `apps/web/public/audio/music/intro-vainglorious-097.m4a` | Intro of Vainglorious #97 Apex Predator Dario (Legendary): bassoon, trombone, contrabass, F minor, 4/4 at 108 | 7.9 s |
| `intro-vainglorious-097-1` | `apps/web/public/audio/music/intro-vainglorious-097-1.m4a` | Intro of Vainglorious #97.1 MOUSE (token printed Legendary): muted trumpet, pizzicato, electric bass, D minor, 4/4 at 124 | 7.0 s |
| `intro-vainglorious-097-2` | `apps/web/public/audio/music/intro-vainglorious-097-2.m4a` | Intro of Vainglorious #97.2 Mimicked Deathstalker (token printed Mythic): clarinet, accordion, tuba, C major, 4/4 at 132 | 10.3 s |
| `intro-vainglorious-098` | `apps/web/public/audio/music/intro-vainglorious-098.m4a` | Intro of Vainglorious #98 ICE (Legendary): clarinet, accordion, tuba, A mixolydian, 4/4 at 136 | 6.5 s |
| `intro-vainglorious-101` | `apps/web/public/audio/music/intro-vainglorious-101.m4a` | Intro of Vainglorious #101 VG Item Shop (Legendary): clarinet, accordion, tuba, G dorian, 4/4 at 128 | 6.8 s |
| `intro-vainglorious-102` | `apps/web/public/audio/music/intro-vainglorious-102.m4a` | Intro of Vainglorious #102 Jamazon Jrime (Legendary): music box, xylophone, acoustic bass, E lydian, 4/4 at 120 | 7.2 s |
| `intro-vainglorious-106` | `apps/web/public/audio/music/intro-vainglorious-106.m4a` | Intro of Vainglorious #106 Lyra (Legendary): trumpet, brass, tuba, G major, 4/4 at 108 | 7.9 s |
| `intro-vainglorious-109` | `apps/web/public/audio/music/intro-vainglorious-109.m4a` | Intro of Vainglorious #109 Super Evil GIGAcorp (Legendary): square lead, polysynth, synth bass, G-flat dorian, 4/4 at 123 | 7.1 s |
| `intro-vainglorious-120` | `apps/web/public/audio/music/intro-vainglorious-120.m4a` | Intro of Vainglorious #120 Rivershop (Legendary): whistle, steel guitar, acoustic bass, A mixolydian, 4/4 at 134 | 6.6 s |
| `intro-vainglorious-133` | `apps/web/public/audio/music/intro-vainglorious-133.m4a` | Intro of Vainglorious #133 Disenchant Button (Legendary): fiddle, accordion, pizzicato, E mixolydian, 4/4 at 133 | 6.6 s |
| `intro-vainglorious-158` | `apps/web/public/audio/music/intro-vainglorious-158.m4a` | Intro of Vainglorious #158 Legendary Trace (Legendary): synth voice, halo pad, synth bass, G-flat minor, 4/4 at 100 | 8.4 s |
| `intro-vainglorious-159` | `apps/web/public/audio/music/intro-vainglorious-159.m4a` | Intro of Vainglorious #159 Mythic Trace (Mythic): synth voice, halo pad, synth bass, G-flat harmonic minor, 4/4 at 100 | 10.8 s |
| `intro-vainglorious-162` | `apps/web/public/audio/music/intro-vainglorious-162.m4a` | Intro of Vainglorious #162 Joule (Legendary): accordion, pizzicato, contrabass, D-flat phrygian, 4/4 at 121 | 7.2 s |
| `intro-vainglorious-177` | `apps/web/public/audio/music/intro-vainglorious-177.m4a` | Intro of Vainglorious #177 Malene (Legendary): trumpet, brass, tuba, B-flat major, 4/4 at 116 | 7.4 s |
| `intro-vainglorious-179` | `apps/web/public/audio/music/intro-vainglorious-179.m4a` | Intro of Vainglorious #179 Miho Main (Legendary): trumpet, brass, contrabass, G-flat major, 4/4 at 122 | 7.1 s |
| `intro-vainglorious-190` | `apps/web/public/audio/music/intro-vainglorious-190.m4a` | Intro of Vainglorious #190 Deal with the Devil (Mythic): whistle, steel guitar, acoustic bass, B-flat mixolydian, 4/4 at 138 | 9.9 s |
| `intro-vainglorious-191` | `apps/web/public/audio/music/intro-vainglorious-191.m4a` | Intro of Vainglorious #191 Vain Crystal (Legendary): bassoon, trombone, contrabass, E-flat harmonic minor, 4/4 at 96 | 8.7 s |
| `intro-vainglorious-191-1` | `apps/web/public/audio/music/intro-vainglorious-191-1.m4a` | Intro of Vainglorious #191.1 Rupture Cascade (token printed Legendary): synth voice, halo pad, synth bass, E-flat minor, 4/4 at 110 | 7.7 s |
| `intro-vainglorious-191-2` | `apps/web/public/audio/music/intro-vainglorious-191-2.m4a` | Intro of Vainglorious #191.2 Halcyon Missiles (token printed Legendary): synth voice, halo pad, synth bass, A harmonic minor, 4/4 at 118 | 7.3 s |
| `intro-vainglorious-192` | `apps/web/public/audio/music/intro-vainglorious-192.m4a` | Intro of Vainglorious #192 Call to Chaos (Vain Edition) (Legendary): calliope, xylophone, tuba, G harmonic minor, 5/4 at 140 | 7.6 s |
| `intro-vainglorious-192-1` | `apps/web/public/audio/music/intro-vainglorious-192-1.m4a` | Intro of Vainglorious #192.1 Vain Golem (token printed Legendary): bassoon, trombone, contrabass, C harmonic minor, 4/4 at 112 | 7.6 s |
| `intro-vainglorious-192-2` | `apps/web/public/audio/music/intro-vainglorious-192-2.m4a` | Intro of Vainglorious #192.2 Glory Golem (token printed Legendary): bassoon, trombone, contrabass, G minor, 4/4 at 120 | 7.2 s |
| `intro-vainglorious-193` | `apps/web/public/audio/music/intro-vainglorious-193.m4a` | Intro of Vainglorious #193 Call to Chaos (Glorious Edition) (Legendary): calliope, xylophone, tuba, A mixolydian, 5/4 at 152 | 7.1 s |
| `intro-vainglorious-196` | `apps/web/public/audio/music/intro-vainglorious-196.m4a` | Intro of Vainglorious #196 Certified Throwcon (Legendary): clarinet, accordion, tuba, G mixolydian, 4/4 at 134 | 6.6 s |
| `intro-vainglorious-209` | `apps/web/public/audio/music/intro-vainglorious-209.m4a` | Intro of Vainglorious #209 Skill Based Match Making (Legendary): clarinet, accordion, tuba, B-flat dorian, 4/4 at 130 | 6.7 s |
| `intro-vainglorious-210` | `apps/web/public/audio/music/intro-vainglorious-210.m4a` | Intro of Vainglorious #210 Unit Mastery (Legendary): flute, harp, cello, A lydian, 4/4 at 108 | 7.9 s |
| `intro-vainglorious-211` | `apps/web/public/audio/music/intro-vainglorious-211.m4a` | Intro of Vainglorious #211 Unbalanced 5-Stack (Legendary): clarinet, accordion, tuba, G minor, 4/4 at 140 | 6.3 s |
| `intro-vainglorious-212` | `apps/web/public/audio/music/intro-vainglorious-212.m4a` | Intro of Vainglorious #212 Boosting Session (Legendary): clarinet, accordion, tuba, A-flat mixolydian, 4/4 at 136 | 6.5 s |
| `intro-vainglorious-213` | `apps/web/public/audio/music/intro-vainglorious-213.m4a` | Intro of Vainglorious #213 Ranked Lobby (Mythic): clarinet, accordion, tuba, G-flat minor, 4/4 at 122 | 11.0 s |
| `intro-vainglorious-215` | `apps/web/public/audio/music/intro-vainglorious-215.m4a` | Intro of Vainglorious #215 Frozen Through Time (Legendary): whistle, steel guitar, acoustic bass, G dorian, 4/4 at 140 | 6.3 s |
| `intro-vainglorious-215-1` | `apps/web/public/audio/music/intro-vainglorious-215-1.m4a` | Intro of Vainglorious #215.1 The First Winter (token printed Legendary): synth voice, halo pad, synth bass, B minor, 4/4 at 98 | 8.5 s |
| `intro-vainglorious-215-2` | `apps/web/public/audio/music/intro-vainglorious-215-2.m4a` | Intro of Vainglorious #215.2 The Second Winter (token printed Legendary): choir, church organ, cello, D mixolydian, 4/4 at 100 | 8.4 s |
| `intro-vainglorious-215-3` | `apps/web/public/audio/music/intro-vainglorious-215-3.m4a` | Intro of Vainglorious #215.3 The Third Winter (token printed Legendary): synth voice, halo pad, synth bass, A harmonic minor, 4/4 at 96 | 8.7 s |
| `intro-vainglorious-215-4` | `apps/web/public/audio/music/intro-vainglorious-215-4.m4a` | Intro of Vainglorious #215.4 Coldsnap (token printed Legendary): choir, church organ, cello, F lydian, 4/4 at 104 | 8.1 s |
| `intro-vainglorious-215-5` | `apps/web/public/audio/music/intro-vainglorious-215-5.m4a` | Intro of Vainglorious #215.5 Permafrost (token printed Legendary): shanai, tremolo, contrabass, D-flat harmonic minor, 4/4 at 112 | 7.6 s |
| `intro-vainglorious-215-6` | `apps/web/public/audio/music/intro-vainglorious-215-6.m4a` | Intro of Vainglorious #215.6 Hrimthurr (token printed Legendary): bassoon, trombone, contrabass, A-flat minor, 4/4 at 97 | 8.6 s |
| `intro-vainglorious-215-7` | `apps/web/public/audio/music/intro-vainglorious-215-7.m4a` | Intro of Vainglorious #215.7 Fimbulwinter (token printed Legendary): flute, harp, cello, E dorian, 4/4 at 100 | 8.4 s |
| `intro-vaingloriousplus-001` | `apps/web/public/audio/music/intro-vaingloriousplus-001.m4a` | Intro of Vainglorious+ #1 Ozo (Legendary): bassoon, trombone, contrabass, bass lead, taiko, F minor, 4/4 at 124 | 7.0 s |
| `intro-vaingloriousplus-002` | `apps/web/public/audio/music/intro-vaingloriousplus-002.m4a` | Intro of Vainglorious+ #2 Bo Knows Vainglorious (Mythic): trumpet, brass, contrabass, D major, 4/4 at 104 | 10.4 s |
| `intro-vaingloriousplus-004-1` | `apps/web/public/audio/music/intro-vaingloriousplus-004-1.m4a` | Intro of Vainglorious+ #4.1 River Loser (token printed Legendary): trumpet, brass, tuba, A dorian, 4/4 at 110 | 7.7 s |
| `intro-vaingloriousplus-004-2` | `apps/web/public/audio/music/intro-vaingloriousplus-004-2.m4a` | Intro of Vainglorious+ #4.2 River Mobile Loser (token printed Legendary): violin, flute, bells, E major, 4/4 at 111 | 7.7 s |
| `intro-vaingloriousplus-005` | `apps/web/public/audio/music/intro-vaingloriousplus-005.m4a` | Intro of Vainglorious+ #5 Mr. Vamos (Legendary): accordion, pizzicato, contrabass, E mixolydian, 4/4 at 126 | 6.9 s |
| `intro-vaingloriousplus-011` | `apps/web/public/audio/music/intro-vaingloriousplus-011.m4a` | Intro of Vainglorious+ #11 Jafka (Legendary): violin, viola, cello, harpsichord, warm pad, A-flat minor, 4/4 at 98 | 8.5 s |
| `intro-vaingloriousplus-014` | `apps/web/public/audio/music/intro-vaingloriousplus-014.m4a` | Intro of Vainglorious+ #14 J-lease V-Vain EX-plorer (Legendary): violin, viola, cello, harpsichord, warm pad, F dorian, 4/4 at 108 | 7.9 s |
| `intro-vaingloriousplus-016` | `apps/web/public/audio/music/intro-vaingloriousplus-016.m4a` | Intro of Vainglorious+ #16 Wastes Titan (Legendary): square lead, polysynth, synth bass, B phrygian, 4/4 at 97 | 8.6 s |
| `intro-vaingloriousplus-021` | `apps/web/public/audio/music/intro-vaingloriousplus-021.m4a` | Intro of Vainglorious+ #21 Go Big or Go Home (Mythic): muted trumpet, vibraphone, pizzicato, finger bass, D-flat mixolydian, 4/4 at 126 | 10.7 s |
| `intro-vaingloriousplus-022` | `apps/web/public/audio/music/intro-vaingloriousplus-022.m4a` | Intro of Vainglorious+ #22 The Otherworld's Champions (Legendary): synth voice, halo pad, synth bass, E lydian, 4/4 at 106 | 8.0 s |
| `intro-vaingloriousplus-022-1` | `apps/web/public/audio/music/intro-vaingloriousplus-022-1.m4a` | Intro of Vainglorious+ #22.1 Worldspine Wurm (token printed Legendary): bassoon, trombone, contrabass, bass lead, taiko, D minor, 4/4 at 96 | 8.7 s |
| `intro-vaingloriousplus-022-3` | `apps/web/public/audio/music/intro-vaingloriousplus-022-3.m4a` | Intro of Vainglorious+ #22.3 Vigor (token printed Legendary): choir, church organ, cello, harp, bells, oohs, G lydian, 4/4 at 98 | 8.5 s |
| `intro-vaingloriousplus-022-4` | `apps/web/public/audio/music/intro-vaingloriousplus-022-4.m4a` | Intro of Vainglorious+ #22.4 It That Betrays (token printed Legendary): bassoon, trombone, contrabass, bass lead, taiko, G-flat phrygian, 4/4 at 102 | 8.3 s |
| `intro-classic-t-glitch` | `apps/web/public/audio/music/intro-classic-t-glitch.m4a` | Intro of Classic Glitch (token printed Mythic): muted trumpet, pizzicato, fingered bass, vibraphone, marimba, G-flat phrygian, 4/4 at 122 | 11.0 s |
| `intro-core-095-1` | `apps/web/public/audio/music/intro-core-095-1.m4a` | Intro of Core #95.1 Chaos Golem (token printed Legendary): tuba, trombone, contrabass, A phrygian, 4/4 at 113 | 7.6 s |
| `intro-infiniteassault-216-1` | `apps/web/public/audio/music/intro-infiniteassault-216-1.m4a` | Intro of Infinite Assault #216.1 Singularity (token printed Mythic): square lead, polysynth, synth bass, G minor, 4/4 at 144 | 9.5 s |
| `intro-infiniteassault-235-1` | `apps/web/public/audio/music/intro-infiniteassault-235-1.m4a` | Intro of Infinite Assault #235.1 The Prime Generator, Iteration Two (token printed Mythic): square lead, polysynth, synth bass, D dorian, 4/4 at 129 | 10.5 s |
| `intro-stinkyscape-t-drone-core-xxx` | `apps/web/public/audio/music/intro-stinkyscape-t-drone-core-xxx.m4a` | Intro of Stinkyscape Drone Core XXX (token printed Mythic): trumpet, strings, contrabass, A minor, 4/4 at 122 | 11.0 s |
| `intro-stinkyscapeplus-t-terminus-starship-ashen-skiff` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-ashen-skiff.m4a` | Intro of Stinkyscape+ Ashen Skiff (token printed Mythic): synth brass, halo pad, synth bass, A minor, 4/4 at 143 | 9.8 s |
| `intro-stinkyscapeplus-t-terminus-starship-cinder-barge` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-cinder-barge.m4a` | Intro of Stinkyscape+ Cinder Barge (token printed Mythic): synth brass, halo pad, synth bass, G minor, 4/4 at 142 | 10.4 s |
| `intro-stinkyscapeplus-t-terminus-starship-cold-sun` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-cold-sun.m4a` | Intro of Stinkyscape+ Cold Sun (token printed Mythic): synth brass, halo pad, synth bass, E minor, 4/4 at 123 | 10.6 s |
| `intro-stinkyscapeplus-t-terminus-starship-dusk-tender` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-dusk-tender.m4a` | Intro of Stinkyscape+ Dusk Tender (token printed Mythic): synth brass, halo pad, synth bass, B-flat minor, 4/4 at 122 | 10.2 s |
| `intro-stinkyscapeplus-t-terminus-starship-final-ferry` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-final-ferry.m4a` | Intro of Stinkyscape+ Final Ferry (token printed Mythic): synth brass, halo pad, synth bass, B minor, 4/4 at 134 | 10.0 s |
| `intro-stinkyscapeplus-t-terminus-starship-final-harvest` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-final-harvest.m4a` | Intro of Stinkyscape+ Final Harvest (token printed Mythic): synth brass, halo pad, synth bass, E-flat minor, 4/4 at 145 | 10.6 s |
| `intro-stinkyscapeplus-t-terminus-starship-grave-horizon` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-grave-horizon.m4a` | Intro of Stinkyscape+ Grave Horizon (token printed Mythic): synth brass, halo pad, synth bass, A-flat minor, 4/4 at 121 | 10.1 s |
| `intro-stinkyscapeplus-t-terminus-starship-last-light` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-last-light.m4a` | Intro of Stinkyscape+ Last Light (token printed Mythic): synth brass, halo pad, synth bass, B minor, 4/4 at 132 | 9.8 s |
| `intro-stinkyscapeplus-t-terminus-starship-long-goodbye` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-long-goodbye.m4a` | Intro of Stinkyscape+ Long Goodbye (token printed Mythic): synth brass, halo pad, synth bass, G dorian, 4/4 at 146 | 10.4 s |
| `intro-stinkyscapeplus-t-terminus-starship-starless-hymn` | `apps/web/public/audio/music/intro-stinkyscapeplus-t-terminus-starship-starless-hymn.m4a` | Intro of Stinkyscape+ Starless Hymn (token printed Mythic): synth brass, halo pad, synth bass, D-flat minor, 4/4 at 118 | 10.3 s |
| `intro-vaingloriousplus-t-false-vacuum` | `apps/web/public/audio/music/intro-vaingloriousplus-t-false-vacuum.m4a` | Intro of Vainglorious+ False Vacuum (token printed Mythic): organ, choir pad, contrabass, F minor, 4/4 at 101 | 10.4 s |

## Third-party material

### FluidR3 GM SoundFont

The instrument samples used to render every track. Debian/Ubuntu package `fluid-soundfont-gm`
(`/usr/share/sounds/sf2/FluidR3_GM.sf2`), originally from
<http://www.musescore.org/download/fluid-soundfont.tar.gz>. Only rendered audio is in this
repository, not the SoundFont. Its notice is kept here all the same:

```
Copyright (c) 2000-2002, 2008 Frank Wen <getfrank@gmail.com>
Copyright (c) 2008 Toby Smithe

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation
files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use,
copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
OTHER DEALINGS IN THE SOFTWARE.
```

### Tools

FluidSynth (LGPL-2.1) and ffmpeg (LGPL/GPL) only run on the machine that renders the music. Neither
ships with the game.
