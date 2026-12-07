// The card intros of the Units no tag gives a family (R1352, R5827000, R5834000–R5834004): each row names a
// themed family (heist, hymn, monster, robot or anthem, defined under ../families/units/, or one borrowed
// unchanged from another part) and says in its comment why. ../README.md says who owns this file.
import { GM, MOTIF_CELL, line, note } from "../../compose.mjs";
import { pitch } from "../../theory.mjs";
import { droop, LOSER_MELODY, LOSER_PROG } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    // Borrowed from terminus unchanged: it is tagged Terminus and exiles everything on the board, the end of all things its organ-and-choir family sounds, and its tune below keeps the void's own colors.
    card: "core-100", family: "terminus", name: "Ceaseless Void", set: "Core", type: "Unit", tags: [], rarity: "Mythic",
    // Its theme's void: the motif stretched to twice its length on celesta stars, over choir and drone.
    tune: {
      palette: { lead: GM.celesta, second: GM.choir, bass: GM.contrabass, color: GM.metalPad, style: "chant", center: 79 },
      tonic: "C", mode: "phrygian", bpm: 112, prog: ["i", ["ii", "i"]],
      melody: [[0, 1], [1, 1], [3, 2.5], [2, 0.5], [1, 1], [0, 2]],
    },
  },
  // ---- Classic ----
  {
    // A spider: it creeps in on the monster family's low lurch, and its harpsichord tune below keeps the web's colors.
    card: "classic-033", family: "monster", name: "Joro", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A spider on its web: harpsichord in harmonic minor, the answer creeping over the flat sixth.
    tune: {
      palette: { lead: GM.harpsichord, second: GM.pizz, bass: GM.cello, color: GM.celesta, style: "baroque", center: 67 },
      tonic: "Db", mode: "harmonic", bpm: 108, prog: ["i", ["V", "i"]],
      melody: [...MOTIF_CELL, [6, 0.5], [5, 0.5], [6, 0.5], [4, 0.5], [0, 2]],
    },
  },
  {
    // A primordial titan waking: the hymn family's choir and organ sing the vast, over the horns of its tune below.
    card: "classic-045", family: "hymn", name: "Nature Titan", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // Something huge waking: horns on the motif widened to a fifth and an octave, choir, timpani.
    tune: {
      palette: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 60 },
      tonic: "Eb", mode: "mixolydian", bpm: 96, prog: ["I", ["VII", "I"]],
      melody: [[0, 1], [4, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [6, 1], [3, 1], [0, 2]],
    },
  },
  {
    // A tyrant stealing spells from the graveyard: the heist family's muted-trumpet crew, its tune below keeping the trombone and organ.
    card: "classic-056", family: "heist", name: "Spell Tyrant", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A tyrant's entrance: trombone and organ in B-flat minor.
    tune: {
      palette: { lead: GM.trombone, second: GM.organ, bass: GM.contrabass, color: GM.celesta, style: "fanfare", center: 58 },
      tonic: "Bb", mode: "minor", bpm: 104,
    },
  },
  {
    // A royal herald: the anthem family's brass call and whistle, its trumpet tune below kept.
    card: "classic-085", family: "anthem", name: "King Wagtoggle", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A royal herald: trumpet with a repeated-note pickup over strings, harpsichord and timpani.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.harpsichord, style: "fanfare", center: 72 },
      tonic: "D", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [3, 0.5], [1, 0.5], [0, 2]],
    },
  },
  // ---- Classic+ ----
  {
    // The League's top lane: its five roles are an esports lineup, so all five take the anthem family's brass band and chant, each in its lane's colors below.
    card: "classicplus-019-1", family: "anthem", name: "Top Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The top lane's tank: the League's call on a trombone that sags on its last note.
    tune: {
      palette: { lead: GM.trombone, second: GM.strings, bass: GM.tuba, color: GM.harp, style: "fanfare", center: 56 },
      tonic: "A", mode: "minor", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => droop(sec, 0, 6.5),
    },
  },
  {
    // The League's jungle lane, in the anthem family with its lineup; its pan flute colors are the lane's own.
    card: "classicplus-019-2", family: "anthem", name: "Jungle Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "A", mode: "dorian", bpm: 120, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    // The League's mid lane, in the anthem family with its lineup; its synth colors are the lane's own.
    card: "classicplus-019-3", family: "anthem", name: "Mid Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The mid lane's mage flips a coin: two bright tings over a synth that comes down on tails.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67, extra: GM.bells },
      tonic: "A", mode: "minor", bpm: 128, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => {
        note(sec, 7, 0, 0.5, pitch(sec.k, 7, 1), 64, { exact: true });
        note(sec, 7, 0.5, 0.75, pitch(sec.k, 11, 1), 58, { exact: true });
      },
    },
  },
  {
    // The League's support lane, in the anthem family with its lineup; its flute and choir colors are the lane's own.
    card: "classicplus-019-4", family: "anthem", name: "Support Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.flute, second: GM.choir, bass: GM.cello, color: GM.harp, style: "swell", center: 74 },
      tonic: "A", mode: "dorian", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    // The League's bot lane, in the anthem family with its lineup; its saw colors are the lane's own.
    card: "classicplus-019-5", family: "anthem", name: "Bot Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.saw, second: GM.square, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 69 },
      tonic: "A", mode: "minor", bpm: 140, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    // A stone brute: the monster family's low stomp, its tuba tune below kept.
    card: "classicplus-073-1", family: "monster", name: "Classic Golem", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // Stone on the march: low brass and timpani.
    tune: { palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.harp, style: "march", center: 52 } },
  },
  {
    // A smuggler into the jungle: the heist family's sneaking crew, with the pan flute and marimba of its tune below.
    card: "classicplus-075", family: "heist", name: "J-lease J-Jungle EX-plorer", set: "Classic+", type: "Unit", tags: [], rarity: "Legendary",
    // Into the jungle: pan flute over marimba and bongos.
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "F", mode: "mixolydian", bpm: 120,
    },
  },
  // ---- Meditative ----
  {
    // A bot that prints bots: the robot family's boot-up and servo, its square wave tune below kept.
    card: "meditative-051", family: "robot", name: "Devin Bot", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // A bot spinning up: a square wave's motif over a sixteenth arpeggio that fills the bar, as its 1/1s fill the board.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 72 },
      mode: "dorian", bpm: 132,
    },
  },
  {
    // The crew's locksmith, whose every keyword opens something: the heist family's brushes and walking bass under the trumpet of its tune below.
    card: "meditative-065", family: "heist", name: "Keymaster Keenus", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // Every keyword at once: the whole orchestra on the motif, a glockenspiel doubling it an octave up.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 67 },
      bpm: 112,
      extra: (sec, s) => line(sec, { ch: 10, notes: s.melody, octave: s.leadOctave + 1, vel: 48 }),
    },
  },
  // The con artist, who talks his way into City Hall: the heist family's crew.
  { card: "meditative-086", family: "heist", name: "Mayor Medinamogger", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary" },
  {
    // The jail the crew breaks out of: the heist family's vault-shut ending is its cell door, its trombone tune below kept.
    card: "meditative-097-8", family: "heist", name: "Prison", set: "Meditative", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // A cell door: a trombone over string tremolo, a timpani stroke and a bell's clang falling.
    tune: { palette: { lead: GM.trombone, second: GM.tremolo, bass: GM.contrabass, color: GM.bells, style: "dark", center: 60 }, mode: "harmonic" },
  },
  // ---- Meditative+ ----
  {
    // A soldier on parade: the anthem family's brass band and snare, its trumpet and tuba tune below kept.
    card: "meditativeplus-024", family: "anthem", name: "Bob, Wisconsin's Strongest Soldier", set: "Meditative+", type: "Unit", tags: [], rarity: "Legendary",
    // Wisconsin's strongest on parade: the trumpet's motif over brass on every beat, a tuba and a snare's march, in B-flat.
    tune: {
      palette: { lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "march", center: 67 },
      tonic: "Bb", mode: "major", bpm: 112,
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  // A mining machine, mk5: the robot family's servo.
  { card: "stinkyscape-066", family: "robot", name: "Miner mk5", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // An eldritch summoner: the monster family's low lurch.
  { card: "stinkyscape-070", family: "monster", name: "Z'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // An eldritch summoner, its sibling: the monster family's low lurch.
  { card: "stinkyscape-071", family: "monster", name: "A'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // A war machine, mk2: the robot family's servo.
  { card: "stinkyscape-073", family: "robot", name: "Paragon mk2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // A war machine, its Mythic form: the robot family's servo, grown by its Mythic bars.
  { card: "stinkyscape-074", family: "robot", name: "Paragon-X", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  // The cosmos itself: the hymn family's choir sings the vast.
  { card: "stinkyscape-080", family: "hymn", name: "Galaxy", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // A weapon platform, the first prototype: the robot family's servo.
  { card: "stinkyscape-085", family: "robot", name: "Prototype-X1", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // A weapon platform, the second prototype and a Mythic: the robot family's servo, grown by its Mythic bars.
  { card: "stinkyscape-086", family: "robot", name: "Prototype-X2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  // A stone brute: the monster family's low stomp.
  { card: "stinkyscape-150-1", family: "monster", name: "Stinkyscape Golem", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // Borrowed from starship unchanged: a hull waiting to launch, the swell its family plays.
  { card: "stinkyscape-t-dormant-starship", family: "starship", name: "Dormant Starship", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // Borrowed from drone unchanged: a layer of the Drone Battleship, which summons the Drone Interceptors and Corvettes the drone family plays.
  { card: "stinkyscape-t-shield-layer", family: "drone", name: "Drone Battleship (Shield Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // Borrowed from drone unchanged: a layer of the Drone Battleship, which summons the Drone Interceptors and Corvettes the drone family plays.
  { card: "stinkyscape-t-propagation-layer", family: "drone", name: "Drone Battleship (Propagation Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // Borrowed from drone unchanged: a layer of the Drone Battleship, which summons the Drone Interceptors and Corvettes the drone family plays.
  { card: "stinkyscape-t-meltdown-layer", family: "drone", name: "Drone Battleship (Meltdown Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  // A stone brute: the monster family's low stomp.
  { card: "traininggrounds-039-1", family: "monster", name: "Training-Grounds Golem", set: "Training Grounds", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  // A swarm-lord that evolves what it commands: the monster family's lurch.
  { card: "stinkyscapeplus-003", family: "monster", name: "High Evolutionary", set: "Stinkyscape+", type: "Unit", tags: ["Swarm"], rarity: "Legendary" },
  // A horror that chains onward: the monster family's lurch.
  { card: "stinkyscapeplus-007", family: "monster", name: "Churnwalker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // A prophecy of the end, a Mythic: the hymn family's choir and organ, its amen the last word, grown by its Mythic bars.
  { card: "stinkyscapeplus-081", family: "hymn", name: "Doomsayer", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  // The fixer who resets the score: the heist family's crew.
  { card: "stinkyscapeplus-084", family: "heist", name: "Bogos Binted", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // Issue #5691: patched Epic to Mythic.
  // Borrowed from starship unchanged: a Starship Piece that launches, which the starship family's swell sounds.
  { card: "stinkyscapeplus-156", family: "starship", name: "Horizon Breaker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  // Borrowed from starship unchanged: a yard that builds and launches starships.
  { card: "stinkyscapeplus-157", family: "starship", name: "Phantom Shipyard", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // The boy who flew too near the sun: the hymn family's choir sings his rise and fall.
  { card: "stinkyscapeplus-160", family: "hymn", name: "Icarus", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  // Living stone: the monster family's low stomp.
  { card: "felinorsvshumans-016-2", family: "monster", name: "Travertine Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // A giant, a GIGA one: the monster family's low stomp.
  { card: "felinorsvshumans-037", family: "monster", name: "Old Grum", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  // Borrowed from human unchanged: it is tagged Human.
  { card: "felinorsvshumans-046", family: "human", name: "Manifestor", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  // Borrowed from human unchanged: it is tagged Human.
  { card: "felinorsvshumans-099", family: "human", name: "Jlorewalker Cho", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  // Jilliax Deluxe and its thirteen Modules stay together in the robot family: a machine built of parts, each Module its own score by its id.
  { card: "felinorsvshumans-112", family: "robot", name: "Jilliax Deluxe", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-1", family: "robot", name: "Recursion Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-2", family: "robot", name: "Durability Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-3", family: "robot", name: "Haywire Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-4", family: "robot", name: "Starpiece Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-5", family: "robot", name: "Pylon Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-6", family: "robot", name: "Power Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-7", family: "robot", name: "Heavy Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-8", family: "robot", name: "Utility Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-9", family: "robot", name: "Twin Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-10", family: "robot", name: "Viral Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-11", family: "robot", name: "Perfect Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-12", family: "robot", name: "Debuff Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // A Module of Jilliax Deluxe, in the robot family with it: its own score by its id.
  { card: "felinorsvshumans-112-13", family: "robot", name: "Indestructible Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
];
