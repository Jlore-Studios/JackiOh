// The card intros of the Units no tag gives a family (R1352, R5827000, R5834000–R5834004): each row names a
// themed family (monster, robot or anthem of ../families/units/, or heist and hymn of ../families/spells/) and
// says in its comment why; a row's tune sets its key and tempo, never its family's forces. Units it gave an
// existing family are filed in that family's own file. ../README.md says who owns this file.
import { LOSER_PROG } from "../gestures.mjs";

export const CARDS = [
  // ---- Classic ----
  {
    // A spider: it creeps in on the monster family's low lurch, in harmonic minor over the flat sixth's pull.
    card: "classic-033", family: "monster", name: "Joro", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    tune: { tonic: "Db", mode: "harmonic", bpm: 108, prog: ["i", ["V", "i"]] },
  },
  {
    // A primordial titan waking: the hymn family's choir and organ sing the vast.
    card: "classic-045", family: "hymn", name: "Nature Titan", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // Something huge waking: a long tonic, a leap to the fifth that sinks and climbs again, in E-flat mixolydian.
    tune: { tonic: "Eb", mode: "mixolydian", bpm: 96, melody: [[0, 2], [4, 1], [3, 1], [5, 1.5], [4, 0.5], [0, 2]] },
  },
  {
    // A tyrant stealing spells from the graveyard: the heist family's muted-trumpet crew.
    card: "classic-056", family: "heist", name: "Spell Tyrant", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // Rifling the graveyard: a low stalk that leaps up for its loot and creeps back down, in B-flat minor.
    tune: { tonic: "Bb", mode: "minor", bpm: 104, melody: [[0, 1], [0, 0.5], [-2, 0.5], [3, 1], [2, 1], [1, 0.5], [-1, 0.5], [-3, 1], [0, 2]] },
  },
  {
    // A royal herald: the anthem family's brass call and whistle, in D major.
    card: "classic-085", family: "anthem", name: "King Wagtoggle", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    tune: { tonic: "D", mode: "major", bpm: 112, prog: ["I", ["V", "I"]] },
  },
  // ---- Classic+ ----
  {
    // The League's top lane: its five roles are an esports lineup, so all five take the anthem family's brass band and chant, each lane in its own mode and tempo.
    card: "classicplus-019-1", family: "anthem", name: "Top Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "minor", bpm: 100, prog: LOSER_PROG },
  },
  {
    // The League's jungle lane, in the anthem family with its lineup.
    card: "classicplus-019-2", family: "anthem", name: "Jungle Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "dorian", bpm: 120, prog: LOSER_PROG },
  },
  {
    // The League's mid lane, in the anthem family with its lineup.
    card: "classicplus-019-3", family: "anthem", name: "Mid Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "minor", bpm: 128, prog: LOSER_PROG },
  },
  {
    // The League's support lane, in the anthem family with its lineup.
    card: "classicplus-019-4", family: "anthem", name: "Support Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "dorian", bpm: 100, prog: LOSER_PROG },
  },
  {
    // The League's bot lane, in the anthem family with its lineup.
    card: "classicplus-019-5", family: "anthem", name: "Bot Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "minor", bpm: 140, prog: LOSER_PROG },
  },
  {
    // A stone brute: the monster family's low stomp and lurch.
    card: "classicplus-073-1", family: "monster", name: "Classic Golem", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
  },
  {
    // A smuggler into the jungle: the heist family's sneaking crew.
    card: "classicplus-075", family: "heist", name: "J-lease J-Jungle EX-plorer", set: "Classic+", type: "Unit", tags: [], rarity: "Legendary",
    // Through the undergrowth: a twitchy figure around the fifth that ducks back to the tonic, in F mixolydian.
    tune: { tonic: "F", mode: "mixolydian", bpm: 120, melody: [[4, 0.5], [4, 0.5], [5, 0.5], [4, 0.5], [2, 1], [0, 1], [1, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [0, 2]] },
  },
  // ---- Meditative ----
  {
    // A bot that prints bots: the robot family's boot-up, its sixteenth arpeggio filling the bar as its 1/1s fill the board.
    card: "meditative-051", family: "robot", name: "Devin Bot", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    tune: { mode: "dorian", bpm: 132 },
  },
  {
    // The crew's locksmith, whose every keyword opens something: the heist family's brushes and walking bass.
    card: "meditative-065", family: "heist", name: "Keymaster Keenus", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // Picking the lock: the tonic struck between ever-higher tumblers until the fifth clicks open.
    tune: { mode: "dorian", bpm: 112, melody: [[0, 0.5], [1, 0.5], [0, 0.5], [2, 0.5], [0, 0.5], [3, 0.5], [0, 0.5], [4, 0.5], [5, 1], [3, 1], [0, 2]] },
  },
  {
    // The con artist, who talks his way into City Hall: the heist family's crew.
    card: "meditative-086", family: "heist", name: "Mayor Medinamogger", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // The smooth talk: a lilting turn that slides down and talks its way back up.
    tune: { tonic: "G", mode: "dorian", bpm: 108, melody: [[2, 0.75], [3, 0.25], [2, 0.5], [0, 0.5], [-1, 1], [-3, 1], [-2, 0.5], [0, 0.5], [2, 1], [0, 2]] },
  },
  {
    // The jail the crew breaks out of: the heist family's slammed door is its cell door.
    card: "meditative-097-8", family: "heist", name: "Prison", set: "Meditative", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // Pacing the cell: the tonic over and over, a lunge at the bars, and the door again.
    tune: { mode: "minor", bpm: 100, melody: [[0, 1], [0, 1], [-1, 1], [0, 1], [3, 0.5], [2, 0.5], [-1, 1], [0, 2]] },
  },
  // ---- Meditative+ ----
  {
    // A soldier on parade: the anthem family's brass band and snare, in B-flat.
    card: "meditativeplus-024", family: "anthem", name: "Bob, Wisconsin's Strongest Soldier", set: "Meditative+", type: "Unit", tags: [], rarity: "Legendary",
    tune: { tonic: "Bb", mode: "major", bpm: 112 },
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
  {
    // The cosmos itself: the hymn family's choir sings the vast.
    card: "stinkyscape-080", family: "hymn", name: "Galaxy", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary",
    // The heavens opening: the choir climbs the lydian chord to the octave and comes slowly home.
    tune: { tonic: "Db", mode: "lydian", bpm: 100, melody: [[0, 1], [2, 1], [4, 1], [7, 1], [6, 1], [4, 1], [0, 2]] },
  },
  // A weapon platform, the first prototype: the robot family's servo.
  { card: "stinkyscape-085", family: "robot", name: "Prototype-X1", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  // A weapon platform, the second prototype and a Mythic: the robot family's servo, grown by its Mythic bars.
  { card: "stinkyscape-086", family: "robot", name: "Prototype-X2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  // A stone brute: the monster family's low stomp.
  { card: "stinkyscape-150-1", family: "monster", name: "Stinkyscape Golem", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  // A stone brute: the monster family's low stomp.
  { card: "traininggrounds-039-1", family: "monster", name: "Training-Grounds Golem", set: "Training Grounds", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  // A swarm-lord that evolves what it commands: the monster family's lurch.
  { card: "stinkyscapeplus-003", family: "monster", name: "High Evolutionary", set: "Stinkyscape+", type: "Unit", tags: ["Swarm"], rarity: "Legendary" },
  // A horror that chains onward: the monster family's lurch.
  { card: "stinkyscapeplus-007", family: "monster", name: "Churnwalker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  {
    // A prophecy of the end, a Mythic: the hymn family's choir and organ, its amen the last word, grown by its Mythic bars.
    card: "stinkyscapeplus-081", family: "hymn", name: "Doomsayer", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic",
    // The prophecy: the choir rises to the fifth, then falls past the tonic and settles on it.
    tune: { tonic: "D", mode: "mixolydian", bpm: 104, melody: [[2, 1], [4, 1], [3, 1.5], [1, 0.5], [-1, 1], [1, 1], [0, 2]] },
  },
  {
    // The fixer who resets the score: the heist family's crew.
    card: "stinkyscapeplus-084", family: "heist", name: "Bogos Binted", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary",
    // Rigging the count: a figure that flips between two notes, then settles the books on the tonic.
    tune: { tonic: "E", mode: "minor", bpm: 116, melody: [[5, 0.5], [3, 0.5], [5, 0.5], [3, 0.5], [1, 0.5], [2, 0.5], [3, 1], [-1, 1], [1, 1], [0, 2]] },
  },
  {
    // The boy who flew too near the sun: the hymn family's choir sings his rise and fall.
    card: "stinkyscapeplus-160", family: "hymn", name: "Icarus", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary",
    // Wings of wax: a run up to the high ninth, held, and the fall back down.
    tune: { tonic: "A", mode: "major", bpm: 108, melody: [[0, 0.5], [2, 0.5], [4, 0.5], [6, 0.5], [8, 2], [7, 0.5], [5, 0.5], [3, 1], [0, 2]] },
  },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  // Living stone: the monster family's low stomp.
  { card: "felinorsvshumans-016-2", family: "monster", name: "Travertine Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // A giant, a GIGA one: the monster family's low stomp.
  { card: "felinorsvshumans-037", family: "monster", name: "Old Grum", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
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
  // ---- Stinkyscape++ (#5689): derived ----
  // A mining machine, mk5, the Stinkyscape set's Miner mk5 made precise: the robot family's servo, as Miner mk5's.
  { card: "stinkyscapeplusplus-014", family: "robot", name: "Precision Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  // A mining machine, mk5, that strips the field: the robot family's servo, as Miner mk5's.
  { card: "stinkyscapeplusplus-016", family: "robot", name: "Strip Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  // A mining machine, mk5, that cuts ice: the robot family's servo, as Miner mk5's.
  { card: "stinkyscapeplusplus-018", family: "robot", name: "Ice Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  // ---- Vainglorious (#8012): derived ----
  // A chaining horror, as Stinkyscape+'s Churnwalker: the monster's low lurch.
  { card: "vainglorious-061", family: "monster", name: "Churnwalker", set: "Vainglorious", type: "Unit", tags: [], rarity: "Legendary" },
  // A fusing machine that exiles the small: the robot family's servo.
  { card: "vainglorious-080-6", family: "robot", name: "Fusatron-3000", set: "Vainglorious", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // ---- #8016 Units ----
  {
    // A cheered Heroic: the anthem family's brass call.
    card: "vainglorious-177", family: "anthem", name: "Malene", set: "Vainglorious", type: "Unit", tags: ["Heroic"], rarity: "Legendary",
    tune: { tonic: "Bb", mode: "major", bpm: 116, prog: ["I", ["V", "I"]] },
  },
  {
    // A crystal drinking its hero's life: the monster's low lurch.
    card: "vainglorious-191", family: "monster", name: "Vain Crystal", set: "Vainglorious", type: "Unit", tags: ["Losecon"], rarity: "Legendary",
    tune: { tonic: "Eb", mode: "harmonic", bpm: 96, prog: ["i", ["V", "i"]] },
  },
  {
    // A rushing brute dying into Minions: the monster's stomp.
    card: "vainglorious-192-1", family: "monster", name: "Vain Golem", set: "Vainglorious", type: "Unit", tags: ["Golem", "Token"], rarity: "Legendary",
    tune: { tonic: "C", mode: "harmonic", bpm: 112, prog: ["i", ["V", "i"]] },
  },
  {
    // A rushing Windfury brute paying Items: the stomp, a step up.
    card: "vainglorious-192-2", family: "monster", name: "Glory Golem", set: "Vainglorious", type: "Unit", tags: ["Golem", "Token"], rarity: "Legendary",
    tune: { tonic: "G", mode: "minor", bpm: 120, prog: ["i", ["IV", "i"]] },
  },
  // A 3/10 Beast that swallows Units under itself: the monster's low lurch.
  { card: "vainglorious-035", family: "monster", name: "Grumpjaw", set: "Vainglorious", type: "Unit", tags: [], rarity: "Legendary" },
  // A Beast that Tributes itself to maul and comes back from Dormancy: the monster's low lurch.
  { card: "vainglorious-040", family: "monster", name: "Alpha", set: "Vainglorious", type: "Unit", tags: [], rarity: "Legendary" },
  {
    // A star that falls from the heavens, Holy: the hymn family's choir sings the vast, as Galaxy's.
    card: "vainglorious-018-1", family: "hymn", name: "Fallen Star", set: "Vainglorious", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // A star falling: a high held note, then a stepped descent that lands on the tonic, in A lydian.
    tune: { tonic: "A", mode: "lydian", bpm: 100, melody: [[7, 1], [5, 1], [4, 0.5], [2, 0.5], [1, 1], [0, 4]] },
  },
  // The captain of the guard, a Heroic Holy Unit that freezes what it strikes: the anthem family's brass band and snare.
  { card: "vainglorious-044", family: "anthem", name: "Catherine", set: "Vainglorious", type: "Unit", tags: ["Heroic"], rarity: "Legendary" },
  // A frozen thing to fear: the monster's low lurch.
  { card: "vainglorious-081-2", family: "monster", name: "Mimicked Elemental", set: "Vainglorious", type: "Unit", tags: ["Other-Origins", "Token"], rarity: "Mythic" },
  // A 10/10 hero a crowd would cheer: the anthem's brass.
  { card: "vainglorious-096-1", family: "anthem", name: "The Last Hero", set: "Vainglorious", type: "Unit", tags: ["Heroic", "Token"], rarity: "Mythic" },
  // #8015
  // Disciple names no family: monster, a stalker's lurch.
  { card: "vainglorious-097", family: "monster", name: "Apex Predator Dario", set: "Vainglorious", type: "Unit", tags: ["Disciple"], rarity: "Legendary" },
  {
    // Token names no family: heist, a scurrying mouse.
    card: "vainglorious-097-1", family: "heist", name: "MOUSE", set: "Vainglorious", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "D", mode: "minor", bpm: 124, melody: [[0, 0.5], [2, 0.5], [0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [5, 0.5], [4, 1], [-1, 0.5], [0, 2.5]] },
  },
  {
    // Heroic names no family: anthem.
    card: "vainglorious-106", family: "anthem", name: "Lyra", set: "Vainglorious", type: "Unit", tags: ["Heroic"], rarity: "Legendary",
    tune: { tonic: "G", mode: "major", bpm: 108 },
  },
  // No tags: robot, a machine corporation.
  { card: "vainglorious-109", family: "robot", name: "Super Evil GIGAcorp", set: "Vainglorious", type: "Unit", tags: [], rarity: "Legendary" },
  // ---- Vainglorious (#8017): derived ----
  // A frost giant, tribeless: the monster family (R5825000).
  { card: "vainglorious-215-6", family: "monster", name: "Hrimthurr", set: "Vainglorious", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // ---- Vainglorious+ (#9663) ----
  {
    // No tags: monster, a brawler all shoulders and momentum.
    card: "vaingloriousplus-001", family: "monster", name: "Ozo", set: "Vainglorious+", type: "Unit", tags: [], rarity: "Legendary",
    tune: { tonic: "F", mode: "minor", bpm: 124, prog: ["i", ["IV", "i"]] },
  },
  {
    // Token names no family: the anthem of the League's lineup (Classic+ #19), its sixth lane.
    card: "vaingloriousplus-004-1", family: "anthem", name: "River Loser", set: "Vainglorious+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: { tonic: "A", mode: "dorian", bpm: 110, prog: LOSER_PROG },
  },
  {
    // No tags: robot, a walking hulk of scrap and relics.
    card: "vaingloriousplus-016", family: "robot", name: "Wastes Titan", set: "Vainglorious+", type: "Unit", tags: [], rarity: "Legendary",
    tune: { tonic: "B", mode: "phrygian", bpm: 97 },
  },
  {
    // A wurm as long as a wall: the low lurch at its slowest.
    card: "vaingloriousplus-022-1", family: "monster", name: "Worldspine Wurm", set: "Vainglorious+", type: "Unit", tags: ["Other-Origins", "Token"], rarity: "Legendary",
    tune: { tonic: "D", mode: "harmonic", bpm: 96, prog: ["i", ["V", "i"]] },
  },
  {
    // Growth itself, sheltering its herd: the hymn family's choir, as Nature Titan's.
    card: "vaingloriousplus-022-3", family: "hymn", name: "Vigor", set: "Vainglorious+", type: "Unit", tags: ["Other-Origins", "Token"], rarity: "Legendary",
    tune: { tonic: "G", mode: "lydian", bpm: 98, melody: [[0, 1], [2, 1], [4, 1.5], [5, 0.5], [4, 1], [1, 1], [0, 2]] },
  },
  {
    // A thing that takes what is yours: the lurch, one step off where it should be.
    card: "vaingloriousplus-022-4", family: "monster", name: "It That Betrays", set: "Vainglorious+", type: "Unit", tags: ["Other-Origins", "Token"], rarity: "Legendary",
    tune: { tonic: "Gb", mode: "phrygian", bpm: 102, prog: ["i", ["II", "i"]] },
  },
  // ---- Tokens #9997 gave a rarity: a golem, the monster family as the other golems ----
  { card: "core-095-1", family: "monster", name: "Chaos Golem", set: "Core", type: "Unit", tags: ["Golem", "Token"], rarity: "Legendary" },
];
