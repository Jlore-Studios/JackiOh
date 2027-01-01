// What a "Choose one" option says to the player (presentation only, CLAUDE.md rule 7).
//
// A card script's mode options are its public interface (`crates/cards` owns them, e2e answers with
// them). This map gives each a label and a line of detail from the card's §8 text. A declared number uses
// its `{key}` placeholder, filled from the definition or a visible instance after these words read through
// `t()`. The option string stays the key the answer sends; an unknown option prints capitalised with no
// detail. #2646, #8460: modeText.test.ts holds this map to every option a card offers in a Choose one, at
// any length (cardModes.json, `ENGINE_MODES`). The words are English here; the
// Chinese card table has each card's text, not its options' words.

import { SHIPPED_SETS, type CardDef } from "@jackioh/shared";

import { cardOfPast } from "../cards/fused.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { MIGHTY_OPTION } from "./contract.ts";

type ModeText = { label: string; detail: string };

export const MODE_TEXT: Readonly<Record<string, Readonly<Record<string, ModeText>>>> = {
  // #17 Flood (radiant).
  "core-017": {
    "bounce all units": { label: "Bounce all Units", detail: "Every Unit returns to its controller's hand. Then draw 1." },
    "bounce all enemy units": { label: "Bounce enemy Units", detail: "Your opponent's Units return to their hand. Then draw 1." },
    "destroy all enemy units": { label: "Destroy enemy Units", detail: "Destroy every enemy Unit. Then draw 1." },
  },
  // #24 Efficiency Dividend.
  "core-024": {
    damage: { label: "Deal {damage}X damage", detail: "Deal {damage}X damage to a Unit." },
    heal: { label: "Heal {heal}X", detail: "Heal a target by {heal} times X." },
    mana: { label: "Mana next turn", detail: "Gain X mana next turn." },
  },
  // #30 Archivist.
  "core-030": {
    highest: { label: "Highest cost", detail: "Draw the highest-cost card in your deck." },
    lowest: { label: "Lowest cost", detail: "Draw the lowest-cost card in your deck." },
  },
  // #48 5pek Controller (radiant).
  "core-048": {
    enemy: { label: "Enemy Units", detail: "Switch the position of every enemy Unit." },
    all: { label: "All Units", detail: "Switch the position of all Units." },
  },
  // #87 Pocket Chaos; radiant: "You may skip adding it".
  "core-087": {
    health: { label: "Swap hero Health", detail: "You and your opponent trade hero Health." },
    board: { label: "Swap boards", detail: "Every zone changes sides, each card keeping its lane." },
    library: { label: "Swap decks", detail: "You and your opponent trade decks." },
    gift: { label: "Give a copy", detail: "Add a Pocket Chaos to your opponent's hand." },
    skip: { label: "Keep it to yourself", detail: "Your opponent gets no Pocket Chaos." },
  },
  // #88 Twisting Nether (radiant).
  "core-088": {
    enemy: { label: "Enemy permanents", detail: "Destroy every enemy permanent." },
    all: { label: "All permanents", detail: "Destroy every permanent on both sides." },
  },
  // C+ #40 Appropriations (X spell): the effects the Discover menu shows, X filled in on play; ⌊ ⌋ rounds down (R4154105, R4666000, R5700000, R8341008).
  "classicplus-040": {
    Military: { label: "Military", detail: "Your Units on the field and in your hand get +(⌊X/2⌋+1) Attack and Rush." },
    Education: { label: "Education", detail: "Shuffle X random Radiant Books into your deck. They have Cast on draw." },
    Culture: { label: "Culture", detail: "Each card on your field, in your hand and in your deck has a (9X+5)% chance to become Radiant." },
    Healthcare: { label: "Healthcare", detail: "Your Units on the field and in your hand get +2X Health and Armor X." },
  },
  // C+ #7 The House: the twin is the Activate's mode (R1704002).
  "classicplus-007": {
    defender: { label: "Right-house defender", detail: "Spend a Plague Counter to summon a Right-house defender." },
    attacker: { label: "Wrong-House Attacker", detail: "Spend a Plague Counter to summon a Wrong-House Attacker." },
  },
  // M #22 Mind Games: the detail names no numbers; the reward waits until the start of the caster's next turn (R861).
  "meditative-022": {
    greed: { label: "Greed", detail: "In secret: at the start of your next turn, gain mana and draw cards." },
    attack: { label: "Attack", detail: "In secret: at the start of your next turn, deal damage to all enemies." },
    defend: { label: "Defend", detail: "In secret: at the start of your next turn, heal your side and grant Armor." },
  },
  // M #22.1 Fortify Mind: a guess at the opponent's Mind Games.
  "meditative-022-1": {
    greed: { label: "Guess Greed", detail: "Beats Defend; loses to Attack." },
    attack: { label: "Guess Attack", detail: "Beats Greed; loses to Defend." },
    defend: { label: "Guess Defend", detail: "Beats Attack; loses to Greed." },
  },
  // M #98 Showdown: the board draws lane 1 on the left for both seats (Board.tsx), so each option says where.
  "meditative-098": lanes("Lock the other four lanes until the start of your next turn."),
  // M+ #4 Supply Drop: the wait and the numbers are the card's and its Embiggened version's, so none are named.
  "meditativeplus-004": {
    combat: { label: "Combat", detail: "In a few turns, deal damage to each enemy, with Pierce and Lifesteal." },
    supplies: { label: "Supplies", detail: "In a few turns, add Radiant Jlockeed cards to your hand." },
  },
  // M+ #24 Bob, Wisconsin's Strongest Soldier: the Coins' count is the card's, so the detail names none.
  "meditativeplus-024": {
    freeze: { label: "Freeze", detail: "Freeze all enemy Units." },
    take: { label: "Take a Unit", detail: "Put the enemy Unit you choose into your hand. Your opponent gets Coins." },
    discover: { label: "Discover a Unit", detail: "Discover a Unit and make it Radiant." },
    copies: { label: "Draw and copy", detail: "Draw 1, then fill your hand with copies of it." },
  },
  // C #70 Book of Plague: the counts are the card's and its Radiant face's, so the details name none.
  "classic-070": {
    counters: { label: "Plague Counters", detail: "Place Plague Counters on a permanent you choose." },
    cards: { label: "Plague cards", detail: "Add random Plague cards to your hand." },
  },
  // C #8 Pickle: the opponent answers, so the words are theirs; the engine's labels carry the counts.
  "classic-008": {
    discard: { label: "Discard", detail: "You discard at random from your hand." },
    exile: { label: "Exile bottom", detail: "You exile the bottom of your deck." },
    draw: { label: "They draw", detail: "Your opponent draws." },
  },
  // C #20 The Power to Punish; the Radiant's third option destroys all enemy Units.
  "classic-020": {
    "deal damage": { label: "Deal damage", detail: "Deal damage to a target." },
    "opponent discards": { label: "Opponent discards", detail: "Your opponent discards at random from their hand." },
    "destroy a Unit at the start of your next turn": { label: "Doom a Unit", detail: "Choose a Unit. It is destroyed at the start of your next turn." },
    "destroy all enemy Units at the start of your next turn": { label: "Doom enemy Units", detail: "Every enemy Unit is destroyed at the start of your next turn." },
  },
  // C #81 The Power to Thrive.
  "classic-081": {
    heal: { label: "Heal", detail: "Heal your hero." },
    draw: { label: "Draw cards", detail: "Draw from your deck." },
    reduce: { label: "Discount", detail: "Reduce the Cost of a card in your hand." },
  },
  // C+ #34 Memory Leak.
  "classicplus-034": {
    endOfTurn: { label: "Lock at end of turn", detail: "End of turn: Lock a random zone on your opponent's side." },
    afterPlay: { label: "Lock what they play", detail: "After your opponent plays a Unit or Field Spell, Lock its zone." },
  },
  // C+ #35 Rollback (radiant).
  "classicplus-035": {
    "your side": { label: "Your side", detail: "Return your side of the board to how it was." },
    "your opponent's side": { label: "Their side", detail: "Return your opponent's side of the board to how it was." },
    "both sides": { label: "Both sides", detail: "Return the whole board to how it was." },
  },
  // C+ #42 KY's Test: the engine's labels name the rolled rewards.
  "classicplus-042": {
    Easy: { label: "Easy", detail: "An easy problem. Answer it right for its reward." },
    Medium: { label: "Medium", detail: "A medium problem. Answer it right for its reward." },
    Hard: { label: "Hard", detail: "A hard problem. Answer it right for its reward." },
  },
  // C+ #44 Simplicity Audit (radiant).
  "classicplus-044": {
    "All permanents": { label: "All permanents", detail: "Exile every permanent whose card has fewer lines of code than this one." },
    "Only your opponent's": { label: "Only your opponent's", detail: "Exile each enemy permanent whose card has fewer lines of code than this one." },
  },
  // C+ #45 Complexity Audit (radiant): C+ #44 with "more lines of code".
  "classicplus-045": {
    "All permanents": { label: "All permanents", detail: "Exile every permanent whose card has more lines of code than this one." },
    "Only your opponent's": { label: "Only your opponent's", detail: "Exile each enemy permanent whose card has more lines of code than this one." },
  },
  // C+ #62 KY's Papaya: its cells are `MODE_SHAPES`'; the engine's labels say where each is.
  "classicplus-062": {
    done: { label: "Done", detail: "Pick no more cells: the curve goes through the ones picked." },
  },
  // C+ #77 Anti-Softlock (radiant).
  "classicplus-077": {
    "All cards": { label: "All cards", detail: "Every card on the field, in hands and in decks gains Stack and Pierce." },
    "Only yours": { label: "Only yours", detail: "Your cards on the field, in your hand and in your deck gain Stack and Pierce." },
  },
  // #51 KY's Private Tutor: a type, then a cost bracket.
  "core-051": {
    Spell: { label: "Spell", detail: "Look for a Spell in your deck." },
    Unit: { label: "Unit", detail: "Look for a Unit in your deck." },
    "Field Spell": { label: "Field Spell", detail: "Look for a Field Spell in your deck." },
    Trap: { label: "Trap", detail: "Look for a Trap or a Field Trap in your deck." },
    "0-1": { label: "0–1", detail: "Look for one that costs (0) or (1)." },
    "2": { label: "2", detail: "Look for one that costs (2)." },
    "3": { label: "3", detail: "Look for one that costs (3)." },
    "4+": { label: "4+", detail: "Look for one that costs (4) or more." },
  },
  // #65 Anguish Amulet (radiant: choose twice). "Lose" is not damage.
  "core-065": {
    "exile bottom": { label: "Exile bottom", detail: "Exile the bottom card of your deck." },
    "lose 3": { label: "Lose 3", detail: "Lose that much Health. It isn't damage." },
    "summon Spikey Pillow": { label: "Spikey Pillow", detail: "Summon a Spikey Pillow." },
    nothing: { label: "Nothing", detail: "Nothing happens." },
  },
  // #82 KY's Trial: a set, then a number in it (R831004: a set is offered by its name).
  "core-082": trialSets(),
  // #98 Heroic Power's Cry (R3134002): the powers offered, by their stored names (R103).
  "core-098": heroicPowers(false),
  // VG+ #14 J-lease V-Vain EX-plorer (R9663071): the crafted Field Spell's Cost by its name.
  "vaingloriousplus-014": craftedFieldSpell(),
  // M #20 Aestheticize the Game: the thresholds are the card's, so the detail names none.
  "meditative-020": {
    health: { label: "Health", detail: "For the rest of the game, you also win while your hero has enough Health." },
    graveyard: { label: "Graveyard", detail: "For the rest of the game, you also win while your graveyard holds enough cards." },
    board: { label: "Board", detail: "For the rest of the game, you also win while your Units have enough Attack and Health in total." },
  },
  // M #85 Playtester, as v0.5.2 played it (R1161, kept for its replays).
  "meditative-085": {
    "Book of Buff": { label: "Book of Buff", detail: "Add a Book of Buff to your hand." },
    "Book of Nerf": { label: "Book of Nerf", detail: "Add a Book of Nerf to your hand." },
  },
  // M #54 Money Machine (R3551001): the print its Cry declares with the play.
  "meditative-054": {
    coin: { label: "The Coin", detail: "Print The Coin. Shuffle it into both decks. Flip a coin for yours: on heads, put it in your hand instead." },
    warhero: { label: "Warhero Tokens", detail: "Print Warhero Tokens. Shuffle them into both decks. Flip a coin for yours: on heads, put them in your hand instead." },
  },
  // S #2 Absolute Zero (radiant).
  "stinkyscape-002": {
    "give Indestructible": { label: "Indestructible too", detail: "Freeze the Unit forever, and give it Indestructible." },
    "freeze only": { label: "Freeze only", detail: "Freeze the Unit forever." },
  },
  // S #6 Tylannt (#8566).
  "stinkyscape-006": {
    "Embark on a quest": { label: "Embark on a quest", detail: "Summon a random Quest and run its Cry." },
    "Complete your Quests": { label: "Complete your Quests", detail: "Complete the current stage on all your Quests." },
  },
  // S #18.1 MELCHIOR (R21's pool): the base Activate's Discover through v0.5.11r, kept for its replays (R3142001).
  "stinkyscape-018-1": combatKeywords(),
  // S #26 ZolarKeth (#2657, #3041): `universities` is v0.5.9f's Activate's other option, kept for its replays.
  "stinkyscape-026": {
    university: { label: "University", detail: "Summon a University." },
    piece: { label: "Starship Piece", detail: "This gains “End of turn: Summon {pieces|random Starship Piece|random Starship Pieces}.”" },
    universities: { label: "Universities", detail: "Activate your Universities." },
  },
  // S #112 Job Application, Stage 3.
  "stinkyscape-112": {
    "Accept the offer": { label: "Accept the offer", detail: "Get a Paycheck at the start of each of your turns, from the next one." },
    "Send in another application": { label: "Apply again", detail: "Re-apply, with every reward tripled." },
  },
  // S #112.1 Paycheck.
  "stinkyscape-112-1": {
    Payday: { label: "Payday", detail: "Gain mana this turn, draw and gain Credits." },
    "All in on red": { label: "All in on red", detail: "A spin of the wheel: a win gives twice the Payday, a loss nothing." },
  },
  // S #116 Megabase: its Activate's amounts, until v0.9.5s.
  "stinkyscape-116": {
    "5 Credits": { label: "5 Credits", detail: "Both players gain 5 Credits." },
    "10 Credits": { label: "10 Credits", detail: "Both players gain 10 Credits." },
    "15 Credits": { label: "15 Credits", detail: "Both players gain 15 Credits." },
  },
  // S #121 System Schematic (S #117 to #120).
  "stinkyscape-121": {
    "Core System": { label: "Core System", detail: "Add a Core System to your hand. It costs ({setCost})." },
    "Secure System": { label: "Secure System", detail: "Add a Secure System to your hand. It costs ({setCost})." },
    "Unsecure System": { label: "Unsecure System", detail: "Add an Unsecure System to your hand. It costs ({setCost})." },
    "Wild System": { label: "Wild System", detail: "Add a Wild System to your hand. It costs ({setCost})." },
  },
  // S #148.1 Edge of the Universe (radiant).
  "stinkyscape-148-1": {
    Draw: { label: "Draw", detail: "Escape the Universe: you win, and it is a draw for your opponent." },
    Loss: { label: "Loss", detail: "Escape the Universe: you win, and your opponent loses." },
  },
  // S #157 The Gauntlet (radiant).
  "stinkyscape-157": {
    "gain Brittle": { label: "More Brittle", detail: "This gains more Brittle." },
    "Tribute this": { label: "Tribute this", detail: "Tribute this card." },
  },
  // S+ #4 Profe Yates through v0.6.5b: the one Activate it kept while it stayed (its replays; R3996000 gave it all three).
  "stinkyscapeplus-004": {
    overwhelm: { label: "Overwhelm", detail: "Activate: Freeze all Units in this lane and the surrounding lanes." },
    wolfsMaw: { label: "Wolf's Maw", detail: "Activate: Pull a Flying Unit down and deal damage to it. It loses Flying." },
    ironMandate: { label: "Iron Mandate", detail: "Activate: Fuse this into a Unit. This does not trigger its Cry again." },
  },
  // S+ #7 Blood Bonder.
  "stinkyscapeplus-007": {
    enemy: { label: "Chain enemy Units", detail: "When one takes damage, all other chained Units also take the damage." },
    friendly: { label: "Chain friendly Units", detail: "When one takes damage, it is split between all allies, rounded down." },
  },
  // S+ #132 Great Paperclip Theory II.
  // FvH #41 Icecream Vendor's Activate.
  "felinorsvshumans-041": {
    "Vanilla a Unit": { label: "Vanilla", detail: "Vanilla a Unit: it loses its text." },
    "Freeze a Unit": { label: "Freeze", detail: "Freeze a Unit." },
  },
  // FvH #60 Toolmaster Luna's Cry: the Field Spell it summons.
  "felinorsvshumans-060": {
    "Summon the Tools of Creation": {
      label: "Tools of Creation",
      detail: "Summon the Tools of Creation: after you play the rightmost card in your hand, draw cards.",
    },
    "Summon the Tools of Cremation": {
      label: "Tools of Cremation",
      detail: "Summon the Tools of Cremation: after you play the leftmost card in your hand, give random cards in your graveyard Flashback.",
    },
  },
  // S++ #19 Icy Heart's Activate (#5689).
  "stinkyscapeplusplus-019": {
    "Freeze a Unit": { label: "Freeze", detail: "Freeze a Unit." },
    "Allure a Frozen enemy Unit": { label: "Allure", detail: "Allure a Frozen enemy Unit." },
  },
  // S++ #40 Mencion Stronghold (radiant): the stance your Units take as it is played and at the start of each turn.
  "stinkyscapeplusplus-040": {
    "Immune to Spells": { label: "Immune to Spells", detail: "Your Units have Immune to Spells." },
    "Armor 10": { label: "Armor {stanceArmor}", detail: "Your Units have Armor {stanceArmor}." },
    Indestructible: { label: "Indestructible", detail: "Your Units have Indestructible." },
    Evasive: { label: "Evasive", detail: "Your Units have Evasive." },
  },
  // VG #22 Sorrow Blade and #23 Bonesaw (R5865905, R5865906).
  "vainglorious-022": {
    stand: { label: "Stand", detail: "Play it as itself: it gains First Strike and Rush." },
    equip: { label: "Equip", detail: "Play it onto one of your Units, fusing into it." },
  },
  "vainglorious-023": {
    stand: { label: "Stand", detail: "Play it as itself: it gains First Strike and Rush." },
    equip: { label: "Equip", detail: "Play it onto one of your Units, fusing into it." },
  },
  // VG #80.3 Mechanic Break mk1, radiant.
  "vainglorious-080-3": {
    "A Unit Ignores Taunt": { label: "Ignores Taunt", detail: "A Unit Ignores Taunt." },
    "Discover from either exile": { label: "Discover from exile", detail: "Discover a card from either exile and make it Radiant." },
    "Armor that can't be lowered": { label: "Lasting Armor", detail: "Your hero gains +{armor} Armor that can't be lowered." },
    "A card from anywhere": { label: "A card from anywhere", detail: "Add a card from anywhere in the game to your hand, a rare one first." },
  },
  // VG #80.4 Mechanic Break mk2, radiant.
  "vainglorious-080-4": {
    "Transform a Unit into an Animated Field Spell": { label: "Animated Field Spell", detail: "Transform a Unit into a Field Spell with Animated on your turn." },
    "End of turn: Double Attack and Health": { label: "Double at end of turn", detail: "Give a Unit “End of turn: Double this one's Attack and Health”." },
    "Immune to Spells, Indestructible and Evasive": { label: "Untouchable", detail: "Give a Unit Immune to Spells, Indestructible and Evasive." },
    "Gain Credits": { label: "Gain Credits", detail: "Gain {credits} Credits." },
  },
  // VG #80.5 Mechanic Break mk3, radiant.
  "vainglorious-080-5": {
    "State of the Game and The Rock": { label: "State of the Game and The Rock", detail: "Summon State of the Game and The Rock in Defense Position, their Taunt working." },
    "Infinite luck": { label: "Infinite luck", detail: "Add API Key Fishing and Dice of Doom to your hand and have infinite luck for the rest of the game." },
    "Fusatron-3000": { label: "Fusatron-3000", detail: "Summon a Fusatron-3000 and trigger its Cry." },
    "The strongest Units": { label: "The strongest Units", detail: "Fill your board with the strongest Units." },
  },
  // VG #81 The Mimicked Otherworld, radiant: the Radiant token it adds.
  "vainglorious-081": {
    "Mimicked Frost Lich": { label: "Mimicked Frost Lich", detail: "Add a Radiant Mimicked Frost Lich to your hand." },
    "Mimicked Shadowreaper": { label: "Mimicked Shadowreaper", detail: "Add a Radiant Mimicked Shadowreaper to your hand." },
    "Mimicked The Hollow": { label: "Mimicked The Hollow", detail: "Add a Radiant Mimicked The Hollow to your hand." },
    "Mimicked Bloodreaver": { label: "Mimicked Bloodreaver", detail: "Add a Radiant Mimicked Bloodreaver to your hand." },
    "Mimicked Deathstalker": { label: "Mimicked Deathstalker", detail: "Add a Radiant Mimicked Deathstalker to your hand." },
  },
  // VG #127 Silvernail: the enemy row its tripwire crosses.
  "vainglorious-127": {
    "unit zones": { label: "Unit zones", detail: "Stretch a tripwire across the enemy unit zones." },
    "backrow zones": { label: "Backrow zones", detail: "Stretch a tripwire across the enemy backrow zones." },
  },
  // S+ #132 Great Paperclip Theory II: its base face's paths, which since issue #5347 (R5347004) a coin takes
  // and a replay of the versions before still chooses (`script_kept_5347`).
  "stinkyscapeplus-132": {
    α: { label: "α", detail: "Add a Dagger to your hand. The first time you play each of Dagger, Mace, Fortress and Scepter, add the next one to your hand." },
    β: { label: "β", detail: "Add a Flare to your hand. The first time you play each of Flare, Horizon, Zenith and Antumbra, add the next one to your hand." },
  },
  // VG #190 Deal with the Devil.
  "vainglorious-190": {
    "Metal Flesh": { label: "Metal Flesh", detail: "Set your hero's Health to {health}. It gains Armor {armor}." },
    "Midas's Touch": { label: "Midas's Touch", detail: "The first card you play each turn becomes Radiant. All your permanents are Fragile and have Brittle {brittle}." },
    "Crowdsourced Help": { label: "Crowdsourced Help", detail: "Summon a Wardrum Blob. Something is off with it." },
    "Payday Loan": { label: "Payday Loan", detail: "Set your max mana to {mana} and gain {mana} mana. Lose a max mana at the end of each of your turns." },
  },
  "vainglorious-191": {
    None: { label: "None", detail: "Infuse none of your hero's Health: 3/8. Its Activate casts Rupture Cascade or Halcyon Missiles." },
    "40%": { label: "40%", detail: "Infuse 40% of your hero's Health, lost on its Death: 5/16, Immune to Spells. Its Activate casts both." },
    // Past versions' levels, whose stats differ from one to the next, so none are named.
    "50%": { label: "50%", detail: "Infuse 50% of your hero's Health." },
    "80%": { label: "80%", detail: "Infuse 80% of your hero's Health." },
    All: { label: "All", detail: "Infuse all of your hero's Health, lost on its Death: 7/18, Immune to Spells. Its Activate casts both, twice a turn." },
    "Rupture Cascade": { label: "Rupture Cascade", detail: "Cast Rupture Cascade." },
    "Halcyon Missiles": { label: "Halcyon Missiles", detail: "Cast Halcyon Missiles." },
  },
  // VG #215.7 Fimbulwinter's base second Activate (R9686010); the Radiant's does both, with no choice.
  "vainglorious-215-7": {
    Permafrost: { label: "Permafrost", detail: "Transform {cards|random card|random cards} in your opponent's hand into Permafrost." },
    Coldsnap: { label: "Coldsnap", detail: "Cast Coldsnap for your opponent." },
  },
  "vainglorious-216": {
    mine: { label: "Scout Mine", detail: "Summon a Scout Mine." },
    trap: { label: "Scout Trap", detail: "Summon a Scout Trap." },
  },
  // VG #38 Miho: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-038": {
    reizan: { label: "Reizan", detail: "Gain Charge and Divine Shield." },
    shingetsu: { label: "Shingetsu", detail: "Mark {steal|random card|random cards} in your opponent's hand; steal them at the start of your next turn." },
    tsukuyomi: { label: "Tsukuyomi", detail: "Allure an enemy Unit and the Units beside it." },
    unguarded: { label: "Unguarded", detail: "Everything set to happen on a later turn happens a turn sooner." },
  },
  // VG #44 Catherine: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-044": {
    captainOfTheGuard: { label: "Captain of the Guard", detail: "Gain +{armor} Armor for each time this game you've Frozen or Vanilla'd an enemy." },
    mercilessPursuit: { label: "Merciless Pursuit", detail: "Gain Rush, Windfury and First Strike." },
    stormguard: { label: "Stormguard", detail: "Gain Immune to Spells and “Damage this takes is also dealt to its attacker.”" },
    blastTremor: { label: "Blast Tremor", detail: "Vanilla all enemies, then deal {damage} damage to them." },
  },
  // VG #54 Viola: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-054": {
    melodiousTune: { label: "Melodious Tune", detail: "Gain “After you cast a Spell, gain Spell Damage +{spellDamage}.”" },
    harmony: { label: "Harmony", detail: "Gain “Activate: Cast a Harmony Note.”" },
    discord: { label: "Discord", detail: "Gain “Activate: Cast a Discord Note.”" },
    powerBallad: { label: "Power Ballad", detail: "Gain “Activate: Spend your last 3 Notes on the song their mix plays.”" },
  },
  // VG+ #11 Jafka: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vaingloriousplus-011": {
    mercyIsNotForgiveness: { label: "Mercy Is Not Forgiveness", detail: "Toxic {toxic} all enemies." },
    caressingMoonlight: { label: "Caressing Moonlight", detail: "Deal {damage} Pierce damage with Cleave to a Unit." },
    twilightTrill: { label: "Twilight Trill", detail: "Trigger your opponent's Toxic {times|time|times}." },
    gentleButCruel: { label: "Gentle but Cruel", detail: "After another friendly Unit attacks, this attacks its target, up to {attacks|time|times} a turn." },
  },
  // VG #69 Yates: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-069": {
    devastationFlail: { label: "Devastation Flail", detail: "Gain “Can attack Units {attacks|time|times} a turn. Attacking a hero ends its attacks this turn.”" },
    wolfsMaw: { label: "Wolf's Maw", detail: "Gain “Activate: Pull an enemy Unit into Defense Position in front of this and deal {mawDamage} Pierce damage to it. Its Attack is 0 this turn.”" },
    overwhelm: { label: "Overwhelm", detail: "Freeze all enemy Units and deal {damage} damage to them, {laneDamage} in this lane." },
    ironMandate: { label: "Iron Mandate", detail: "Gain “Activate: Two-Man with a friendly Unit. Usable once.”" },
    // Its Activate's two sides (R10343022).
    left: { label: "Left", detail: "Stand to the Unit's left: this takes the attacks and damage for both." },
    right: { label: "Right", detail: "Stand to the Unit's right: the Unit takes the attacks and damage for both." },
  },
  // VG #96.1 The Last Hero: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-096-1": {
    verdantAria: { label: "Verdant Aria", detail: "Summon the Jade Beauty." },
    starlightSonata: { label: "Starlight Sonata", detail: "Summon the Drone Battleship, every part." },
    ironRequiem: { label: "Iron Requiem", detail: "Summon the Toxopid and trigger its Cry." },
    staticLullaby: { label: "Static Lullaby", detail: "Add {tokens|random Terminus token|random Terminus tokens} to your hand." },
  },
  // VG #106 Lyra: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-106": {
    arcanePassage: { label: "Arcane Passage", detail: "Move this to any zone." },
    principalArcanum: { label: "Principal Arcanum", detail: "Gain Windfury and “When this attacks, Freeze its target.”" },
    imperialSigil: { label: "Imperial Sigil", detail: "For {sigilTurns|turn|turns}, at the end of each turn, deal {damage} damage to the enemies in a lane and heal your Units there {heal}." },
    brightBulwark: { label: "Bright Bulwark", detail: "For {bulwarkTurns|turn|turns}, the Units in the 8 zones around this are Vanilla." },
  },
  // VG #177 Malene: Heroic (R5865020), each option's words as printed; Mighty takes MIGHTY_TEXT (#8460).
  "vainglorious-177": {
    lightRibbons: { label: "Light Ribbons", detail: "Deal {damage} damage to {hits|random enemy Unit|random enemy Units} on the field or in their hand. Freeze survivors." },
    shadowTendrils: { label: "Shadow Tendrils", detail: "Deal {damage} damage to {hits|random enemy Unit|random enemy Units} on the field or in their hand. Survivors gain Fragile." },
    royalAmnesty: { label: "Royal Amnesty", detail: "Gain +{buff}/+{buff} and Divine Shield." },
    wickedEscapade: { label: "Wicked Escapade", detail: "Gain Reborn, and Discover another of these to gain as a Death." },
  },
  // S #163 Swear Loyalities: the faction sworn to, by its Faction card (#8460).
  "stinkyscape-163": {
    "Vanguard Coalition": { label: "Faction: Vanguard Coalition", detail: "Add Faction: Vanguard Coalition to your hand, then exile every card in your hand and deck of another faction." },
    "ETHICS": { label: "Faction: ETHICS", detail: "Add Faction: ETHICS to your hand, then exile every card in your hand and deck of another faction." },
    "Golden Accord": { label: "Faction: Golden Accord", detail: "Add Faction: Golden Accord to your hand, then exile every card in your hand and deck of another faction." },
    "Pegasus": { label: "Faction: Pegasus", detail: "Add Faction: Pegasus to your hand, then exile every card in your hand and deck of another faction." },
    "Star-jumper Core": { label: "Faction: Star-Jumper Core", detail: "Add Faction: Star-Jumper Core to your hand, then exile every card in your hand and deck of another faction." },
  },
  // VG #171 Swear Roll: the Roll Lock sworn to (#8460).
  "vainglorious-171": {
    Top: { label: "Roll Lock: Top", detail: "Add Roll Lock: Top to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Jungle: { label: "Roll Lock: Jungle", detail: "Add Roll Lock: Jungle to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Mid: { label: "Roll Lock: Mid", detail: "Add Roll Lock: Mid to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Support: { label: "Roll Lock: Support", detail: "Add Roll Lock: Support to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Bot: { label: "Roll Lock: Bot", detail: "Add Roll Lock: Bot to your hand, then exile every card in your hand and deck of another Roll Lock." },
  },
};

/** Showdown's five lanes, `lane-1` to `lane-5`, each named by where it sits on the board. */
function lanes(detail: string): Record<string, ModeText> {
  const where = ["on the left", "second from the left", "in the middle", "second from the right", "on the right"];
  return Object.fromEntries(where.map((place, index) => [`lane-${String(index + 1)}`, { label: `Lane ${String(index + 1)}`, detail: `The lane ${place}. ${detail}` }]));
}

/**
 * The options a card offers by their shape rather than by name, keyed by the card's id: C+ #62 KY's
 * Papaya's cells, each `x,y` on the curve's grid from the caster's seat (`papaya.rs`).
 */
const MODE_SHAPES: Readonly<Record<string, { shape: RegExp; text: ModeText }>> = {
  "classicplus-062": { shape: /^\d+,\d+$/, text: { label: "Cell", detail: "The curve goes through this cell." } },
};

/** #82 KY's Trial's sets, as the engine names them (`SHIPPED_SETS`). */
function trialSets(): Record<string, ModeText> {
  return Object.fromEntries(
    SHIPPED_SETS.map((set) => [set, { label: set, detail: `Then Discover a number in the ${set} set, and add the Radiant card with that number to your hand.` }]),
  );
}

/**
 * VG+ #14 J-lease V-Vain EX-plorer's craft (R9663071): the three Field Spells by name. Its effects have no words
 * here: the view sends each one's at the chosen Cost (R10005000).
 */
function craftedFieldSpell(): Record<string, ModeText> {
  const options: readonly [string, string][] = [
    ["The River", "Craft a Field Spell that costs (1)."],
    ["Base Walls", "Craft a Field Spell that costs (3)."],
    ["The Fountain", "Craft a Field Spell that costs (5)."],
  ];
  return Object.fromEntries(options.map(([name, detail]) => [name, { label: name, detail }]));
}

/**
 * #98 Heroic Power's Cry Discovers one of three of its fourteen powers (R3134002, R3551002), each offered by its
 * stored name (R103) and told by its Activate's words, naming no number the card declares. The Radiant face's
 * lines are its own (Armor Up is Tank Up).
 */
function heroicPowers(radiant: boolean): Record<string, ModeText> {
  const base: readonly [string, string, string][] = [
    ["recruit", "Expedition Map", "Spend (2): Recruit a permanent."],
    ["draw", "Life Tap", "Spend (0): Draw cards. Take damage."],
    ["ping", "Ping", "Spend (0): Pierce. Deal damage to a Unit or a hero."],
    ["burn", "Steady Shot", "Spend (0): Deal damage to the enemy hero."],
    ["rush", "Ranching", "Spend (1): Summon a Rush Token."],
    ["felinor", "Cat Cafe", "Spend (0): Summon a Felinor Token."],
    ["discover", "Witness Value", "Spend (1): Discover a Unit."],
    ["stitching", "Stitching", "Spend (1): Discover two cheap Units. Fuse them."],
    ["armor", "Armor Up", "Spend (0): Your hero gains Armor."],
    ["insect", "Die Insect", "Spend (1): Deal damage to a random enemy."],
    ["brainstorm", "KY Brainstorm", "Spend (1): Add a random KY card to your hand. Your Spells cost less."],
    ["pluck", "Pluck", "Spend (1): Add a random Fruit to your hand. It costs less."],
    ["tricks", "Terminus Tricks", "Spend (2): Discover a Trap to summon."],
    ["endTimes", "End Times", "Spend (10): Discover a Terminus card. Its next use costs less each end of your turn."],
  ];
  const shining: Readonly<Record<string, readonly [string, string]>> = {
    recruit: ["Expedition Map", "Spend (2): Recruit a permanent. Make it Radiant."],
    draw: ["Life Tap", "Spend (0): Draw from each player's deck."],
    ping: ["Ping", "Spend (0): Pierce. Deal damage. If this kills a Unit, summon a Ghoul Token with its stats."],
    burn: ["Steady Shot", "Spend (0): Deal damage to the enemy hero. This permanently deals 2 more damage."],
    rush: ["Ranching", "Spend (1): Summon a Radiant Rush Token."],
    felinor: ["Cat Cafe", "Spend (0): Summon a random Felinor."],
    discover: ["Witness Value", "Spend (1): Discover a Radiant Unit."],
    stitching: ["Stitching", "Spend (1): Discover two cheap Radiant Units. Fuse them."],
    armor: ["Tank Up", "Spend (0): Your hero gains more Armor."],
    insect: ["Die Insect", "Spend (1): Lucky 1. Deal damage to a random enemy."],
    brainstorm: ["KY Brainstorm", "Spend (1): Add a Radiant KY card to your hand. Your Spells cost less."],
    pluck: ["Pluck", "Spend (1): Add a random Radiant Fruit to your hand. It costs less."],
    tricks: ["Terminus Tricks", "Spend (2): Discover a Radiant Trap to summon."],
    endTimes: ["End Times", "Spend (10): Discover a Terminus card. Its next use costs less each end of your turn."],
  };
  return Object.fromEntries(
    base.map(([option, label, detail]) => {
      const [name, words] = radiant ? (shining[option] ?? [label, detail]) : [label, detail];
      return [option, { label: name, detail: words }];
    }),
  );
}

/** R21's combat keywords, the pool S #18.1 MELCHIOR Discovers from (`RANDOM_KEYWORD_POOL`, S01's Frenzy fifteenth, R3551004). */
function combatKeywords(): Record<string, ModeText> {
  const pool = ["Taunt", "Rush", "First Strike", "Flying", "Ranged", "Poisonous", "Reborn", "Divine Shield", "Windfury", "Cleave", "Deft", "Lifesteal", "Pierce", "Trample", "Frenzy"];
  return Object.fromEntries(pool.map((keyword) => [keyword, { label: keyword, detail: `Each of your Units gains ${keyword}.` }]));
}

/**
 * The options whose words change on the card's Radiant face, keyed like `MODE_TEXT`. Any option
 * missing here reads the same on both faces.
 */
export const RADIANT_MODE_TEXT: Readonly<Record<string, Readonly<Record<string, ModeText>>>> = {
  // VG #22 and #23, radiant: standing adds Frenzy.
  "vainglorious-022": { stand: { label: "Stand", detail: "Play it as itself: it gains First Strike, Rush and Frenzy." } },
  "vainglorious-069": { ironMandate: { label: "Iron Mandate", detail: "Gain “Activate: Two-Man with a friendly Unit. It becomes Radiant. Usable once.”" } },
  "vainglorious-023": { stand: { label: "Stand", detail: "Play it as itself: it gains First Strike, Rush and Frenzy." } },
  // C+ #40 Appropriations, radiant.
  "classicplus-040": {
    Military: { label: "Military", detail: "Your Units on the field and in your hand get +⌊9X/4⌋ Attack and Rush." },
    Education: { label: "Education", detail: "Shuffle 3X−1 random Radiant Books into your deck. They have Cast on draw." },
    Culture: { label: "Culture", detail: "Each card on your field, in your hand and in your deck has a (20X+10)% chance to become Radiant." },
    Healthcare: { label: "Healthcare", detail: "Your Units on the field and in your hand get +(5X+1) Health and Armor 2X." },
  },
  // C+ #7 The House, radiant: the twins it summons are Radiant.
  "classicplus-007": {
    defender: { label: "Radiant Right-house defender", detail: "Spend a Plague Counter to summon a Radiant Right-house defender." },
    attacker: { label: "Radiant Wrong-House Attacker", detail: "Spend a Plague Counter to summon a Radiant Wrong-House Attacker." },
  },
  // C #70 Book of Plague, radiant: the cards it adds are Radiant.
  "classic-070": {
    counters: { label: "Plague Counters", detail: "Place Plague Counters on a permanent you choose." },
    cards: { label: "Radiant Plague cards", detail: "Add random Radiant Plague cards to your hand." },
  },
  // M #98 Showdown, radiant.
  "meditative-098": lanes("Lock the other four lanes until the start of your next turn. This turn, Book of Buff is cast on each card you put into this one."),
  // #24 Efficiency Dividend, radiant (§8 #24, R275).
  "core-024": {
    damage: { label: "Deal {damage}X damage", detail: "Deal {damage}X damage to a Unit." },
    heal: { label: "Heal {heal}X", detail: "Heal a target by {heal} times X." },
    mana: { label: "Mana next turn", detail: "Gain X plus 1 mana next turn." },
  },
  // #98 Heroic Power, radiant (R3134002): its own lines, Armor Up named Tank Up.
  "core-098": heroicPowers(true),
  // M #54 Money Machine, radiant (R3551001): Radiant prints into both decks.
  "meditative-054": {
    coin: { label: "Radiant The Coin", detail: "Print Radiant The Coin. Shuffle it into both decks. Flip a coin for yours: on heads, put it in your hand instead." },
    warhero: { label: "Radiant Warhero Tokens", detail: "Print Radiant Warhero Tokens. Shuffle them into both decks. Flip a coin for yours: on heads, put them in your hand instead." },
  },
  // S #26 ZolarKeth, radiant (#2657): the University and the Starship Piece are Radiant.
  "stinkyscape-026": {
    university: { label: "Radiant University", detail: "Summon a Radiant University." },
    piece: { label: "Radiant Starship Piece", detail: "This gains “End of turn: Summon {pieces|random Radiant Starship Piece|random Radiant Starship Pieces}.”" },
  },
  // S+ #132 Great Paperclip Theory II, radiant: every card it adds is Radiant.
  "stinkyscapeplus-132": {
    α: { label: "α", detail: "Add a Radiant Dagger to your hand. The first time you play each of Dagger, Mace, Fortress and Scepter, add the next one, Radiant, to your hand." },
    β: { label: "β", detail: "Add a Radiant Flare to your hand. The first time you play each of Flare, Horizon, Zenith and Antumbra, add the next one, Radiant, to your hand." },
  },
  // S #116 Megabase, radiant, until v0.9.5s.
  "stinkyscape-116": {
    "5 Credits": { label: "5 Credits", detail: "You gain 5 Credits, and your opponent 5 fewer." },
    "10 Credits": { label: "10 Credits", detail: "You gain 10 Credits, and your opponent 5 fewer." },
    "15 Credits": { label: "15 Credits", detail: "You gain 15 Credits, and your opponent 5 fewer." },
  },
  // S #121 System Schematic, radiant: "The one chosen Radiant".
  "stinkyscape-121": {
    "Core System": { label: "Core System", detail: "Add a Radiant Core System to your hand. It costs ({setCost})." },
    "Secure System": { label: "Secure System", detail: "Add a Radiant Secure System to your hand. It costs ({setCost})." },
    "Unsecure System": { label: "Unsecure System", detail: "Add a Radiant Unsecure System to your hand. It costs ({setCost})." },
    "Wild System": { label: "Wild System", detail: "Add a Radiant Wild System to your hand. It costs ({setCost})." },
  },
  "vainglorious-190": {
    "Midas's Touch": { label: "Midas's Touch", detail: "The first 2 cards you play each turn become Radiant. All your permanents are Fragile and have Brittle {brittle}." },
    "Crowdsourced Help": { label: "Crowdsourced Help", detail: "Summon a Wardrum Blob. Something is a little off with it." },
  },
  "vainglorious-191": {
    None: { label: "None", detail: "Infuse none of your hero's Health: 6/16. Its Activate casts a Radiant Rupture Cascade or a Radiant Halcyon Missiles." },
    "40%": { label: "40%", detail: "Infuse 40% of your hero's Health, lost on its Death: 10/32, Immune to Spells. Its Activate casts both, Radiant." },
    All: { label: "All", detail: "Infuse all of your hero's Health, lost on its Death: 14/36, Immune to Spells. Its Activate casts both, Radiant, twice a turn." },
    "Rupture Cascade": { label: "Rupture Cascade", detail: "Cast a Radiant Rupture Cascade." },
    "Halcyon Missiles": { label: "Halcyon Missiles", detail: "Cast a Radiant Halcyon Missiles." },
  },
  "vainglorious-216": {
    mine: { label: "Scout Mine", detail: "Summon a Radiant Scout Mine." },
    trap: { label: "Scout Trap", detail: "Summon a Radiant Scout Trap." },
  },
  // S #163 Swear Loyalities, radiant: the Faction card is Radiant.
  "stinkyscape-163": {
    "Vanguard Coalition": { label: "Faction: Vanguard Coalition", detail: "Add a Radiant Faction: Vanguard Coalition to your hand, then exile every card in your hand and deck of another faction." },
    "ETHICS": { label: "Faction: ETHICS", detail: "Add a Radiant Faction: ETHICS to your hand, then exile every card in your hand and deck of another faction." },
    "Golden Accord": { label: "Faction: Golden Accord", detail: "Add a Radiant Faction: Golden Accord to your hand, then exile every card in your hand and deck of another faction." },
    "Pegasus": { label: "Faction: Pegasus", detail: "Add a Radiant Faction: Pegasus to your hand, then exile every card in your hand and deck of another faction." },
    "Star-jumper Core": { label: "Faction: Star-Jumper Core", detail: "Add a Radiant Faction: Star-Jumper Core to your hand, then exile every card in your hand and deck of another faction." },
  },
  // VG #171 Swear Roll, radiant: the Roll Lock is Radiant.
  "vainglorious-171": {
    Top: { label: "Roll Lock: Top", detail: "Add a Radiant Roll Lock: Top to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Jungle: { label: "Roll Lock: Jungle", detail: "Add a Radiant Roll Lock: Jungle to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Mid: { label: "Roll Lock: Mid", detail: "Add a Radiant Roll Lock: Mid to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Support: { label: "Roll Lock: Support", detail: "Add a Radiant Roll Lock: Support to your hand, then exile every card in your hand and deck of another Roll Lock." },
    Bot: { label: "Roll Lock: Bot", detail: "Add a Radiant Roll Lock: Bot to your hand, then exile every card in your hand and deck of another Roll Lock." },
  },
};

/** R5865551: a Heroic card's (R5865020) Mighty play; its own options take its `MODE_TEXT` row. */
export const MIGHTY_TEXT: ModeText = { label: "Mighty", detail: "Every Heroic option, in the order printed." };

/** R5865551: "Mighty (+2)" by the premium its two printed prices make (R5109001), else "Mighty". */
export function mightyLabel(printed: CardDef["cost"] | undefined): string {
  if (typeof printed !== "object") return t("Mighty");
  const premium = printed.embiggen - printed.base;
  return premium > 0 ? t("Mighty (+{premium})", { premium: formatNumber(premium) }) : t("Mighty");
}

/** A mode's words in the reader's language. */
function read(text: ModeText): ModeText {
  return { label: t(text.label), detail: t(text.detail) };
}

/**
 * An option's label and detail for card `defId` on the face it will resolve with (`radiant`), in the
 * reader's language; an unknown one is its own word, capitalised.
 */
export function modeText(
  defId: string | undefined,
  option: string,
  radiant = false,
): { label: string; detail?: string } {
  // R10803000: a past version's option is named as its card's, and says no detail: its numbers were others.
  const id = defId === undefined ? undefined : cardOfPast(defId);
  if (id !== defId) return { label: modeText(id, option, radiant).label };
  const face = radiant && defId !== undefined ? RADIANT_MODE_TEXT[defId]?.[option] : undefined;
  if (face !== undefined) return read(face);
  const known = defId === undefined ? undefined : MODE_TEXT[defId]?.[option];
  if (known !== undefined) return read(known);
  const shaped = defId === undefined ? undefined : MODE_SHAPES[defId];
  if (shaped?.shape.test(option) === true) return read(shaped.text);
  if (option === MIGHTY_OPTION) return read(MIGHTY_TEXT);
  if (option.length === 0) return { label: option };
  // The option's own word first, where the language has one: "draw" is not the result word "Draw".
  const own = t(option);
  return { label: own !== option ? own : t(`${option.charAt(0).toUpperCase()}${option.slice(1)}`) };
}
