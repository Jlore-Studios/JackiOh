// Fixture `PlayerView`s. Every web test renders one of these and nothing else, which is the
// point: if a component needs something that is not in a `PlayerView`, the fixture cannot give
// it and the gap is a finding against SPEC §10.8.

import type {
  BackrowView,
  CardDef,
  CardFace,
  CardView,
  GameEvent,
  HeroPowerView,
  Keyword,
  KeywordKind,
  ModifierView,
  PendingOption,
  PendingView,
  PlayerId,
  PlayerView,
  PromptKind,
  SideView,
  UnitView,
} from "@jackioh/shared";

import type { PracticeResponse, PracticeSnapshot } from "../practice/protocol.ts";
import type { DuosTeamView } from "../wire/generated/DuosTeamView.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import type { Team } from "../wire/generated/Team.ts";

let counter = 0;

/** Deterministic instance ids, so snapshots are stable. */
export function resetIds(): void {
  counter = 0;
}

function nextId(prefix: string): string {
  counter += 1;
  return `${prefix}${counter}`;
}

export function card(over: Partial<CardView> = {}): CardView {
  return { instanceId: nextId("c"), defId: "core-001", radiant: false, cost: 2, ...over };
}

export function unit(owner: PlayerId, over: Partial<UnitView> = {}): UnitView {
  return {
    instanceId: nextId("u"),
    defId: "core-004",
    radiant: false,
    cost: 3,
    owner,
    controller: owner,
    attack: 3,
    maxHealth: 4,
    health: 4,
    keywords: [],
    armor: 0,
    position: "ATK",
    counters: {},
    buried: 0,
    canAct: true,
    ...over,
  };
}

/** R2801000: a Dormant Starship (R1852000) holding a copy of each of `pieces`, in the order they fused. */
export function dormantStarship(owner: PlayerId, pieces: readonly string[], over: Partial<UnitView> = {}): UnitView {
  return unit(owner, {
    defId: "stinkyscape-t-dormant-starship",
    attack: 0,
    slumber: {},
    starship: { pieces: pieces.map((defId) => ({ defId })) },
    canAct: false,
    ...over,
  });
}

export function faceUpBackrow(
  owner: PlayerId = "p1",
  over: Partial<Extract<BackrowView, { faceDown: false }>> = {},
): BackrowView {
  return {
    instanceId: nextId("b"),
    defId: "core-020",
    radiant: false,
    cost: 1,
    faceDown: false,
    type: "Field Spell",
    counters: {},
    owner,
    controller: owner,
    ...over,
  };
}

export const faceDownBackrow: BackrowView = { faceDown: true };

export function emptySide(player: PlayerId, over: Partial<SideView> = {}): SideView {
  return {
    player,
    hero: { health: 30, armor: 0, powers: [], power: null },
    modifiers: [],
    mana: { current: 4, max: 4 },
    hand: [],
    libraryCount: 12,
    graveyard: [],
    exile: [],
    resolving: [],
    units: [null, null, null, null, null],
    backrow: [null, null, null, null, null],
    locks: { units: [false, false, false, false, false], backrow: [false, false, false, false, false] },
    reserved: { units: [false, false, false, false, false], backrow: [false, false, false, false, false] },
    fatigueCount: 0,
    ...over,
  };
}

/**
 * The keyword kinds that carry a number, the `Keyword` variants whose `n` is required. A `Record`, so a numbered kind
 * the engine adds, or one that stops being numbered, is a compile error here rather than a test that builds `{ kind }`
 * and the engine's `face` call refusing it ("missing field `n`": Crit in keyword-visuals.cy.tsx, #6181).
 */
const NUMBERED_KEYWORD_KINDS: Readonly<Record<Extract<Keyword, { n: number }>["kind"], true>> = {
  Armor: true,
  Lucky: true,
  Brittle: true,
  "Spell Damage": true,
  Burn: true,
  Toxic: true,
  Woozy: true,
  Durability: true,
  Unlucky: true,
  Crit: true,
};

/** A keyword of `kind`, with `n` where the kind carries a number: the one builder the web's tests and the component specs share (#6181). */
export function keywordOf(kind: KeywordKind, n = 2): Keyword {
  return (Object.hasOwn(NUMBERED_KEYWORD_KINDS, kind) ? { kind, n } : { kind }) as Keyword;
}

const ALL_KEYWORDS: Keyword[] = [
  { kind: "Taunt" },
  { kind: "Rush" },
  { kind: "Charge" },
  { kind: "First Strike" },
  { kind: "Poisonous" },
  { kind: "Lifesteal" },
  { kind: "Reborn" },
  { kind: "Divine Shield" },
  { kind: "Trample" },
  { kind: "Cleave" },
  { kind: "Pierce" },
  { kind: "Indestructible" },
  { kind: "Immutable" },
  { kind: "Stack" },
  { kind: "Can't attack" },
  { kind: "Armor", n: 2 },
  { kind: "Lucky", n: 3 },
  // R383, R385, E6, E35's kinds, so the unit still carries every keyword there is.
  { kind: "Animated" },
  { kind: "Animated on your turn" },
  { kind: "Brittle", n: 2 },
  { kind: "Spell Damage", n: 1 },
  { kind: "Immune to Spells" },
  // R636, R637.
  { kind: "Windfury" },
  { kind: "Temporary" },
  // R49.
  { kind: "Deft" },
  // R1220.
  { kind: "Untributable" },
  // R1086.
  { kind: "Equip" },
  // #783's keywords (R783000, R783002, R783004, R783010, R783012).
  { kind: "Ranged" },
  { kind: "Flying" },
  { kind: "Cloaked" },
  { kind: "Crater" },
  { kind: "Flashback" },
  // #1838's keyword (R1838000).
  { kind: "Tradable" },
  // Stinkyscape's Starship keywords (R1852000, R1852003).
  { kind: "Starship Piece" },
  { kind: "Starship" },
  // Issue #2657's keyword (R2657000).
  { kind: "Can't Defend" },
  // Stinkyscape+'s printed kinds (R3535002, R3548000, R3572000): the Unprinted ones (Evolve, Burn, Toxic) are not here.
  { kind: "GIGA" },
  { kind: "Flexible" },
  { kind: "Frenzy" },
  { kind: "Evasive" },
  { kind: "Woozy", n: 2 },
  // The Felinors vs Humans kinds (R5236031, R5264500).
  { kind: "Durability", n: 2 },
  { kind: "Fragile" },
  { kind: "Unlucky", n: 1 },
  // Vainglorious's Crit (R5865000).
  { kind: "Crit", n: 10 },
];

export function baseView(over: Partial<PlayerView> = {}): PlayerView {
  return {
    viewer: "p1",
    turn: 3,
    active: "p1",
    phase: "main",
    you: emptySide("p1"),
    opponent: emptySide("p2", { hand: { count: 4 } }),
    pending: null,
    events: [],
    result: null,
    clockMs: null,
    ...over,
  };
}

/**
 * R169's badge list: what `viewFor` hands the hero panel for #77 Professor Curvature (still
 * dormant, R48) and #78 /fullsend's Combo rider. The captions are the engine's own, copied, so a
 * drift in `viewFor.modifierLabel` shows up as a fixture that no longer matches the engine's test.
 */
export const yourModifiers: ModifierView[] = [
  { id: "m1", label: "(4)+ Cost cards cost (1) less (next turn)" },
  { id: "m2", label: 'Your cards gain "Combo: draw 1"' },
];

/** The opponent's side of the same list — §10.8 gives a seat no privacy over its own badges. */
export const opponentModifiers: ModifierView[] = [{ id: "m3", label: "Next Spell gains Echo +1" }];

/** §8 #98: a Heroic Power the viewer controls, with the instance its `activate` needs (R752). */
export const heroPower: HeroPowerView = {
  instanceId: "power-1",
  defId: "core-098",
  name: "rush",
  title: "Ranching",
  x: 2,
  usedThisTurn: false,
};

/**
 * The M5-T1 acceptance fixture: a full board — 10 units, 10 backrow cards, a Stack pile, every keyword,
 * radiant cards, plague and grade counters, locks, a reserved zone (R64), a card mid-resolution, a hero
 * power, and an opponent hand that is a count only (SPEC §10.8).
 */
export function fullBoardView(over: Partial<PlayerView> = {}): PlayerView {
  resetIds();

  const yourUnits: UnitView[] = [
    unit("p1", { defId: "core-004", attack: 2, maxHealth: 3, health: 1, keywords: [{ kind: "Taunt" }] }),
    unit("p1", {
      defId: "core-011",
      radiant: true,
      attack: 7,
      maxHealth: 7,
      health: 7,
      keywords: ALL_KEYWORDS,
      armor: 2,
      counters: { plague: 2, grade: 3 },
    }),
    unit("p1", { defId: "core-017", position: "DEF", attack: 1, maxHealth: 6, health: 6 }),
    // A Stack pile: three cards buried under the top one (§3.2), face-down beneath it.
    unit("p1", { defId: "core-034", keywords: [{ kind: "Stack" }], buried: 3, attack: 5, maxHealth: 5, health: 4 }),
    unit("p1", { defId: "core-051", attack: 0, maxHealth: 1, health: 1, canAct: false, cost: 0 }),
  ];

  const enemyUnits: UnitView[] = [
    unit("p2", { defId: "core-008", attack: 4, maxHealth: 4, health: 4, keywords: [{ kind: "Divine Shield" }] }),
    unit("p2", { defId: "core-013", position: "DEF", attack: 3, maxHealth: 5, health: 2 }),
    unit("p2", { defId: "core-022", radiant: true, attack: 3, maxHealth: 2, health: 2, counters: { plague: 1 } }),
    unit("p2", { defId: "core-040", attack: 1, maxHealth: 1, health: 1, armor: 1 }),
    unit("p2", { defId: "core-100", attack: 10, maxHealth: 10, health: 10, cost: 0, keywords: [{ kind: "Trample" }] }),
  ];

  return baseView({
    you: emptySide("p1", {
      hero: {
        health: 21,
        armor: 3,
        powers: [heroPower],
        power: heroPower,
      },
      modifiers: yourModifiers,
      mana: { current: 2, max: 4 },
      hand: [
        card({ defId: "core-002", cost: 1 }),
        card({ defId: "core-019", cost: 3, radiant: true }),
        card({ defId: "core-055", cost: 0 }),
        card({ defId: "core-077", cost: 6 }),
      ],
      graveyard: [card({ defId: "core-003" }), card({ defId: "core-005" })],
      exile: [card({ defId: "core-007" })],
      units: yourUnits.map((u) => u),
      backrow: [
        faceUpBackrow("p1", { defId: "core-020", type: "Field Spell" }),
        faceUpBackrow("p1", { defId: "core-061", type: "Field Trap", counters: { grade: 2 } }),
        faceDownBackrow,
        faceDownBackrow,
        faceUpBackrow("p1", { defId: "core-084", type: "Trap", radiant: true }),
      ],
      locks: { units: [false, false, false, false, false], backrow: [false, false, true, false, false] },
    }),
    opponent: emptySide("p2", {
      hero: { health: 30, armor: 0, powers: [], power: null },
      modifiers: opponentModifiers,
      mana: { current: 0, max: 3 },
      hand: { count: 6 },
      libraryCount: 9,
      graveyard: [card({ defId: "core-009" })],
      exile: [],
      units: enemyUnits.map((u) => u),
      // The opponent's traps are face-down; their Field Spells are public (SPEC §10.8). All five lanes
      // are filled for the 10 backrow cards BUILD M5-T1 asks for; `baseView`/`emptySide` are all-null.
      backrow: [
        faceDownBackrow,
        faceDownBackrow,
        faceUpBackrow("p2", { defId: "core-031", type: "Field Spell" }),
        faceDownBackrow,
        faceDownBackrow,
      ],
      locks: { units: [false, true, false, false, false], backrow: [false, false, false, false, false] },
    }),
    ...over,
  });
}

/**
 * R504's outline case: neither seat holds a card. The opponent's empty hand is a count of zero,
 * as §10.8 sends it, so the hand keeps its element, its count and one card-sized outline.
 */
export function emptyHandView(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [] }),
    opponent: emptySide("p2", { hand: { count: 0 } }),
    ...over,
  });
}

/**
 * Hidden cards (§10.8): the opponent's hand as a count of backs and their backrow face-down, beside
 * one of the viewer's own hand cards. What the viewer may not read has no identity in the view.
 */
export function hiddenCardsView(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [card({ defId: "core-002", cost: 1 })] }),
    opponent: emptySide("p2", {
      hand: { count: 5 },
      backrow: [faceDownBackrow, faceDownBackrow, faceDownBackrow, faceDownBackrow, faceDownBackrow],
    }),
    ...over,
  });
}

export function pendingFor(kind: PromptKind, options: PendingOption[], over: Partial<Extract<PendingView, { forYou: true }>> = {}): PendingView {
  return {
    forYou: true,
    choiceId: "ch1",
    kind,
    options,
    min: 1,
    max: 1,
    prompt: `Choose (${kind})`,
    ...over,
  };
}

export const waitingPending: PendingView = { forYou: false, pendingFor: "p2" };

export function withEvents(view: PlayerView, events: GameEvent[]): PlayerView {
  return { ...view, events };
}

// A co-op replay's steps (R1242000): the seat's `DuosView`s, drawn from the server's answer alone

/** One team's life as a co-op replay shows it: its pool and both seats' own HP. */
export function duosTeamView(team: Team): DuosTeamView {
  return {
    team,
    pool: 20,
    poolCap: 20,
    sides: [
      { own: 10, spent: false },
      { own: 10, spent: false },
    ],
    ended: [false, false],
    passesLeft: [0, 0],
    passCost: 1,
  };
}

/** One step of a co-op replay: the seat's own duel and its teammate's, at `round`. */
export function duosView(round: number, result: DuosView["result"] = null): DuosView {
  return {
    seat: "a1",
    own: baseView(),
    teammate: baseView(),
    team: duosTeamView("a"),
    enemy: duosTeamView("b"),
    round,
    roundSeats: ["a1", "a2"],
    concedeOfferedBy: null,
    result,
  };
}

// A match-made definition, as `PlayerView.defs` carries one (R243)

const RARITY_ORDER: readonly CardDef["rarity"][] = ["Token", "Common", "Rare", "Epic", "Legendary", "Mythic"];

function fusedFaceOf(faces: readonly CardFace[]): CardFace {
  const stat = (pick: (face: CardFace) => number | undefined): number | undefined => {
    const values = faces.map(pick).filter((value): value is number => value !== undefined);
    return values.length === 0 ? undefined : values.reduce((sum, value) => sum + value, 0);
  };
  const attack = stat((face) => face.attack);
  const health = stat((face) => face.health);
  const keywords: Keyword[] = [];
  for (const keyword of faces.flatMap((face) => face.keywords)) {
    if (!keywords.some((seen) => seen.kind === keyword.kind)) keywords.push(keyword);
  }
  return {
    ...(attack === undefined ? {} : { attack }),
    ...(health === undefined ? {} : { health }),
    keywords,
    text: faces.map((face) => face.text).join("\n"),
  };
}

/**
 * A fused definition shaped as the engine's Fuse builds one (R77, R102, R179; the Token tag only when every
 * ingredient is a token, R1177000). The game runs the engine's builder; hidden-information.test.ts pins
 * what the view carries of it. The order is the engine's: an Equip played onto its host is `[equip, host]`
 * (play_steps.rs `fuse_equip`), a piece fused into a Starship `[ship, piece]` (starship.rs). Its type is the
 * first ingredient's here, where the engine's is the target's. R3045000: an ingredient that is itself a
 * fusion goes in parentheses in the id, as the engine writes it (R179), so a fusion of fusions reads back:
 * `fusedDef([equip, fusedDef([equip, host])], 2)` is a host equipped twice.
 */
export function fusedDef(ingredients: readonly CardDef[], n = 1): CardDef {
  const first = ingredients[0];
  if (first === undefined) throw new Error("a fusion needs ingredients");
  const spelled = ingredients.map((def) => (def.ingredients === undefined ? def.id : `(${def.id})`));
  const id = `t-${n}:${spelled.join("+")}`;
  const cost = Math.min(
    ingredients.reduce((sum, def) => sum + (typeof def.cost === "number" ? def.cost : def.cost === "X" ? 0 : def.cost.base), 0),
    4,
  );
  const rarity = ingredients.reduce(
    (rarest, def) => (RARITY_ORDER.indexOf(def.rarity) > RARITY_ORDER.indexOf(rarest) ? def.rarity : rarest),
    first.rarity,
  );
  const token = ingredients.every((def) => def.token);
  return {
    id,
    index: id,
    name: ingredients.map((def) => def.name).join(" + "),
    set: first.set,
    type: first.type,
    tags: [...new Set(ingredients.flatMap((def) => def.tags))].filter((tag) => token || tag !== "Token"),
    rarity,
    token,
    cost,
    // R179, R468: the list the id names, which a Chinese face reads its ingredients' words by (R1301).
    ingredients: ingredients.map((def) => ({ defId: def.id })),
    base: fusedFaceOf(ingredients.map((def) => def.base)),
    radiant: fusedFaceOf(ingredients.map((def) => def.radiant)),
  };
}

// ---------------------------------------------------------------------------------------------
// A practice core's answer, as the practice tests read it (#2160)
// ---------------------------------------------------------------------------------------------

/** The snapshot a practice core's answer carries; any other answer fails the test, saying what came. */
export function snapshotOf(response: PracticeResponse): PracticeSnapshot {
  if (response.type === "started" || response.type === "snapshot") return response.snapshot;
  throw new Error(`expected a snapshot, got ${JSON.stringify(response).slice(0, 400)}`);
}
