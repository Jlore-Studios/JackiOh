// #9112: what the first load reads of the Stinkyscape and Stinkyscape+ painters (stinkyscape.ts,
// stinkyscapeplus.ts) without drawing: whose art an id draws, the family and kind its name picks, and the
// Drone Battleship's layers. The painters load with the scene data (sceneData.ts), so this module
// imports neither; each re-exports what it held.

import type { CardType, Tag, UnitView } from "@jackioh/shared";

export const STINKYSCAPE_PREFIX = "stinkyscape-";

export function isStinkyscapeArt(defId: string): boolean {
  return defId.startsWith(STINKYSCAPE_PREFIX);
}

// The families

export type StinkyFamily =
  | "drone" | "fleet" | "weapon" | "miner" | "resource" | "anomaly" | "doctrine" | "terminus"
  | "swarm" | "acclaimed" | "jlockeed" | "ai" | "crew" | "space";

export type WeaponKind =
  | "cannon" | "repeater" | "flak" | "beam" | "ray" | "rail" | "triple" | "missiles" | "launcher"
  | "rounds" | "mine" | "tank" | "tractor";

export type StinkySubject = { family: StinkyFamily; kind: string; tier: number };

/**
 * The cards printed with the Starship Piece keyword. A face's art reads no keywords, so the set's
 * list is kept here, and `stinkyscape.test.ts` holds it to the catalog's. The Stinkyscape Golem left it
 * with the keyword (#3142, R3142002) and is drawn from its name (`FLEET_NAMES`).
 */
export const STARSHIP_PIECES: ReadonlySet<string> = new Set(
  [
    "038", "040", "043", "048", "049", "050", "051", "052", "053", "054", "055", "056", "057", "058", "059",
    "060", "061", "062", "063", "064", "065", "066", "067", "090", "093", "098", "100", "101", "104", "105",
    "106", "107", "108", "122", "131", "132", "133", "134", "136", "140", "141", "142", "143", "175", "177",
    "t-ai-10",
  ].map((suffix) => `${STINKYSCAPE_PREFIX}${suffix}`),
);

/**
 * R7619000: the cards issue #7619 took the Swarm tag from, still drawn as the Swarm they shipped as.
 */
export const FORMER_SWARM: ReadonlySet<string> = new Set([
  "stinkyscape-091",
  "stinkyscape-092",
  "stinkyscapeplus-002",
  "stinkyscapeplus-003",
  "stinkyscapeplus-006-2",
  "stinkyscapeplus-027",
  "stinkyscapeplus-027-1",
  "stinkyscapeplus-075",
  "stinkyscapeplus-083",
  "stinkyscapeplus-086",
  "stinkyscapeplus-087",
  "stinkyscapeplus-088",
  "stinkyscapeplus-092",
  "stinkyscapeplus-093",
  "stinkyscapeplus-101",
  "stinkyscapeplus-142-2",
  "stinkyscapeplus-161",
  "stinkyscapeplus-163",
]);

/**
 * The ships #2521 took the Starship Piece keyword from, and the Orca (079) #4154 took it from: still
 * ships, so still drawn as the fleet they shipped as (R503).
 */
const FORMER_STARSHIP_PIECES: ReadonlySet<string> = new Set(
  ["068", "069", "072", "073", "074", "075", "076", "077", "078", "079", "080", "081", "082", "083", "085", "086"].map(
    (suffix) => `${STINKYSCAPE_PREFIX}${suffix}`,
  ),
);

/** First match wins: each weapon the set names, word by word. */
export const WEAPON_WORDS: readonly (readonly [string, WeaponKind])[] = [
  ["missile", "missiles"],
  ["launcher", "launcher"],
  ["rounds", "rounds"],
  ["siege tank", "tank"],
  ["tractor beam", "tractor"],
  ["yamato", "cannon"],
  ["cannon", "cannon"],
  ["repeater", "repeater"],
  ["flak", "flak"],
  ["beam", "beam"],
  ["freeze ray", "ray"],
  ["disintegrex", "ray"],
  ["rr-5000", "rail"],
  ["trila", "triple"],
  ["spacemine", "mine"],
];

/** A piece of a ship that is not a weapon, by the word its name holds. */
const PIECE_WORDS: readonly (readonly [string, string])[] = [
  ["dormant", "dormant"],
  ["megabase", "station"],
  ["shield", "shield"],
  ["plating", "plate"],
  ["hull", "plate"],
  ["crystal", "crystal"],
  ["capsule", "pod"],
  ["chamber", "pod"],
  ["burner", "engine"],
  ["chassis", "engine"],
  ["overdrive", "engine"],
  ["warpfield", "module"],
  ["capacitor", "module"],
  ["module", "module"],
  ["nanobots", "module"],
  ["stimulus", "module"],
];

/**
 * The fleet's cards that print no Starship Piece: the hull waiting to launch, the base and, since it lost the
 * keyword (#3142), the Stinkyscape Golem, a golem and ship hybrid (R3142002). The Training Grounds Golem is
 * `traininggrounds.ts`'s, so it never reaches this file.
 */
const FLEET_NAMES: readonly string[] = ["dormant starship", "megabase", "golem"];
const FIGHTER_NAMES: readonly string[] = ["falcon", "stratos", "yuma", "honey badger"];
const BATTLESHIP_NAMES: readonly string[] = ["paragon-x", "halo", "prototype-x2", "phalanx", "galaxy"];
const MINER_NAMES: readonly string[] = ["miner", "ozark", "orca", "galaxy"];

const RESOURCE_WORDS: readonly (readonly [string, string])[] = [
  ["asteroid field", "field"],
  ["spice tower", "tower"],
  ["asteroid", "asteroid"],
  ["meteor", "comet"],
  ["comet", "comet"],
  ["reknite", "reknite"],
  ["korrelite", "korrelite"],
  ["gellium", "gel"],
  ["axnit", "axnit"],
  ["red narcor", "red-narcor"],
  ["narcor", "narcor"],
  ["spice", "spice"],
  ["metal scraps", "scrap"],
  ["power cell", "cell"],
];

const ANOMALY_WORDS: readonly (readonly [string, string])[] = [
  ["anomaly", "vortex"],
  ["scanning probe", "probe"],
  ["wormhole", "wormhole"],
];

const DOCTRINE_WORDS: readonly (readonly [string, string])[] = [
  ["land", "land"],
  ["sea", "sea"],
  ["air", "air"],
  ["space", "space"],
  ["firststrike", "strike"],
];

/**
 * R3338001: the Terminus cards' pictures of their own, by id (Dice of Doom prints no Terminus tag, so its id is what
 * finds it): Olivian Expanse and its six Terminus cards, and Dice of Doom. Any other Terminus card keeps the shared
 * black hole (`terminus`, the `hole` kind).
 */
export const TERMINUS_KINDS: Readonly<Record<string, string>> = {
  "stinkyscape-004": "expanse",
  "stinkyscape-004-1": "lamp",
  "stinkyscape-004-2": "exam",
  "stinkyscape-004-3": "edge",
  "stinkyscape-004-4": "crown",
  "stinkyscape-004-5": "destination",
  "stinkyscape-004-6": "crunch",
  "stinkyscape-154": "d100",
};

const ROMAN: Readonly<Record<string, number>> = { I: 1, V: 5, X: 10 };
const TIER_MAX = 10;

/** A name's mark: mk3, X1 or a Roman numeral at its end (v3 and Mk2 in a catalog older than R5519000's); 1 without one. */
export function tierOf(name: string): number {
  const digits = /(?:\bv|\bmk|-x)(\d+)\b/i.exec(name);
  if (digits !== null) return Math.min(TIER_MAX, Number(digits[1]));
  const roman = /\b([IVX]+)$/.exec(name.trim());
  if (roman === null) return 1;
  const letters = [...(roman[1] ?? "")].map((letter) => ROMAN[letter] ?? 0);
  let total = 0;
  letters.forEach((value, index) => {
    total += value < (letters[index + 1] ?? 0) ? -value : value;
  });
  return Math.max(1, Math.min(TIER_MAX, total));
}

function wordIn(lower: string, table: readonly (readonly [string, string])[]): string | null {
  for (const [word, kind] of table) if (lower.includes(word)) return kind;
  return null;
}

function wordsHave(lower: string, word: string): boolean {
  return new RegExp(`(^|[^a-z])${word}([^a-z]|$)`).test(lower);
}

/** R3142002: the word that makes a fleet card the golem and ship hybrid. */
const GOLEM_NAME = "golem";

function fleetKind(lower: string): string {
  const piece = wordIn(lower, PIECE_WORDS);
  if (piece !== null) return piece;
  if (lower.includes(GOLEM_NAME)) return "golem";
  if (FIGHTER_NAMES.some((ship) => lower.includes(ship))) return "fighter";
  if (BATTLESHIP_NAMES.some((ship) => lower.includes(ship))) return "battleship";
  return "cruiser";
}

/** The family a Stinkyscape card draws from, and the detail its name picks inside it. */
export function stinkySubject(defId: string, name: string | undefined, tags: readonly Tag[], type: CardType): StinkySubject {
  const lower = (name ?? "").toLowerCase();
  const tier = tierOf(name ?? "");
  const weapon = wordIn(lower, WEAPON_WORDS);
  const has = (tag: Tag): boolean => tags.includes(tag);
  const terminusKind = Object.hasOwn(TERMINUS_KINDS, defId) ? TERMINUS_KINDS[defId] : undefined;
  if (terminusKind !== undefined) return { family: "terminus", kind: terminusKind, tier };
  if (has("AI")) return { family: "ai", kind: type === "Unit" ? "unit" : "chip", tier };
  if (has("Terminus") || lower.includes("olivian")) return { family: "terminus", kind: "hole", tier };
  if (wordsHave(lower, "doctrine") || lower.includes("firststrike")) {
    const doctrine = DOCTRINE_WORDS.find(([word]) => wordsHave(lower, word))?.[1] ?? "strike";
    return { family: "doctrine", kind: doctrine, tier };
  }
  // R3142002: a Human Unit is a person whatever its name holds, so the Drone Commander is an officer with a
  // drone hovering behind her and not a drone ship; a Drone Interceptor or Corvette (no Human) stays a drone.
  if (type === "Unit" && has("Human") && wordsHave(lower, "drone")) return { family: "crew", kind: "commander", tier };
  if (has("Drone Core") || wordsHave(lower, "drone")) {
    const kind = has("Drone Core")
      ? "core"
      : lower.includes("interceptor")
        ? "interceptor"
        : lower.includes("corvette")
          ? "corvette"
          : lower.includes("battleship")
            ? lower.includes("shield")
              ? "shield"
              : lower.includes("propagation")
                ? "propagation"
                : "meltdown"
            : "hive";
    return { family: "drone", kind, tier };
  }
  // R6216006: bugs are the Swarm's, so only a Swarm card draws them, whatever its name holds (Crawler Swarm, a
  // Mindustrial machine, draws no wasps); R7619000: a former Swarm card still does.
  if (has("Swarm") || FORMER_SWARM.has(defId)) {
    const kind = lower.includes("hornet") ? "hornet" : lower.includes("wasp") ? "wasp" : "swarm";
    return { family: "swarm", kind, tier };
  }
  if (has("Acclaimed")) return { family: "acclaimed", kind: has("Felinor") ? "felinor" : "pilot", tier };
  if (has("Jlockeed")) return { family: "jlockeed", kind: weapon ?? "blueprint", tier };
  if (weapon !== null || has("Weapon")) return { family: "weapon", kind: weapon ?? "cannon", tier };
  if (MINER_NAMES.some((miner) => lower.includes(miner))) {
    return { family: "miner", kind: lower.includes("miner") ? "drill" : "ship", tier };
  }
  const resource = wordIn(lower, RESOURCE_WORDS);
  if (resource !== null) return { family: "resource", kind: resource, tier };
  const anomaly = wordIn(lower, ANOMALY_WORDS);
  if (anomaly !== null) return { family: "anomaly", kind: anomaly, tier };
  if (STARSHIP_PIECES.has(defId) || FORMER_STARSHIP_PIECES.has(defId) || FLEET_NAMES.some((ship) => lower.includes(ship))) {
    return { family: "fleet", kind: fleetKind(lower), tier };
  }
  if (type === "Unit") return { family: "crew", kind: has("Felinor") ? "felinor" : "pilot", tier };
  return { family: "space", kind: type === "Spell" ? "planet" : type === "Field Spell" ? "horizon" : "reticle", tier };
}

// R3336000: the Drone Battleship's three layers, bottom to top, and the drones its Propagation layer launches.

/** The Battleship's layers, the bottom of its pile first (R1842000). */
export const SHIP_LAYERS = ["meltdown", "propagation", "shield"] as const;
export type ShipLayer = (typeof SHIP_LAYERS)[number];
/** The layers' token ids, by layer. */
export const SHIP_LAYER_IDS: Readonly<Record<ShipLayer, string>> = {
  meltdown: "stinkyscape-t-meltdown-layer",
  propagation: "stinkyscape-t-propagation-layer",
  shield: "stinkyscape-t-shield-layer",
};
/** The drones its bays launch: Activate 2 shoots an Interceptor out, Activate rolls a Corvette. */
export const SHIP_DRONE_IDS = { interceptor: "stinkyscape-t-drone-interceptor", corvette: "stinkyscape-t-drone-corvette" } as const;

/** R3336000: the Battleship layer a card is, or null for any other card. */
export function shipLayerOf(defId: string): ShipLayer | null {
  return SHIP_LAYERS.find((layer) => SHIP_LAYER_IDS[layer] === defId) ?? null;
}

/**
 * R3336000: what a layer on the board knows of its ship: `buried` cards lie beneath it (its decks below), `heat` is how
 * far the reactor has melted in `SHIP_HEAT_STEPS` steps, `brittle` its Brittle count, `bays` how many of its bays still
 * hold drones. A printed card (no ship) draws its deck large with the others faint.
 */
export type ShipArt = { buried: number; heat?: number; brittle?: number; bays?: number };

/** The reactor's heat in steps. */
export const SHIP_HEAT_STEPS = 6;
/** The hangar's bays. */
export const SHIP_BAYS = 2;

/** The decks drawn for `layer` on a board, bottom first: its own and what lies beneath it; the count is `n`. */
export function shipDecks(layer: ShipLayer, buried: number): readonly ShipLayer[] {
  const own = SHIP_LAYERS.indexOf(layer);
  return SHIP_LAYERS.slice(Math.max(0, own - Math.max(0, buried)), own + 1);
}

/** R3336000: how many decks `defId`'s picture draws given its ship (a printed card draws all three), or null for any other card. */
export function shipDecksOf(defId: string, ship: ShipArt | null): number | null {
  const layer = shipLayerOf(defId);
  if (layer === null) return null;
  return ship === null ? SHIP_LAYERS.length : shipDecks(layer, ship.buried).length;
}

/** R3336000: what a layer unit on the board draws of its ship, quantised so the art caches; null for any other card. */
export function shipArtOf(defId: string, unit: Pick<UnitView, "buried" | "health" | "maxHealth" | "brittle" | "activations">): ShipArt | null {
  if (shipLayerOf(defId) === null) return null;
  const melted = unit.maxHealth > 0 ? Math.round(SHIP_HEAT_STEPS * (1 - unit.health / unit.maxHealth)) : 0;
  return {
    buried: unit.buried,
    heat: Math.min(SHIP_HEAT_STEPS, Math.max(0, melted)),
    brittle: unit.brittle,
    bays: unit.activations === undefined ? SHIP_BAYS : unit.activations.filter((activation) => activation.usesLeft !== 0).length,
  };
}

// Anomaly Found!

/** R3337001: what a board's art grows from, before its code, so a board keeps one look on every card that holds it. */
export const ANOMALY_SEED_PREFIX = "anomaly-";

// Stinkyscape+

export const STINKYSCAPE_PLUS_PREFIX = "stinkyscapeplus-";

/** Whether an id draws the set's own art: every entry of the held set, its tokens included. */
export function isStinkyscapePlusArt(defId: string): boolean {
  return defId.startsWith(STINKYSCAPE_PLUS_PREFIX);
}

/** What a face of the set carries as its `data-art-family`: all of them draw one family of art. */
export const STINKYSCAPE_PLUS_FAMILY = "stinkyscapeplus";
