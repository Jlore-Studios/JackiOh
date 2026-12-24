// #9112: what the first load reads of the Starship painters (starshipHulls.ts, starshipModules.ts) without
// drawing: a Starship's picture's inputs and memo key, the design its name takes, its dock lamp's color and
// each piece's module. The painters load with the scene data (sceneData.ts), so this module imports only
// their types; each painter re-exports what it held.

import type { StarshipPieceRef } from "../../wire/generated/StarshipPieceRef.ts";
import { hashId } from "./hash.ts";
import type { Livery, StarshipDesignId } from "./starshipHulls.ts";
import { HULL_DESIGNS, LIVERIES, lookPick, PIECE_SKINS, TRAILS, type ModuleSkin, type StarshipLook, type StarshipTrail } from "./starshipLooks.ts";
import type { Hangar, Hardpoint, ModuleGroup, ModuleKind, StarshipModule } from "./starshipModules.ts";
import { OUTLINE } from "./stinkyDraw.ts";

// The designs

/** R1852004's seven names, each its design; starship.test.tsx holds the names to the engine's `STARSHIP_NAMES`. */
export const STARSHIP_DESIGN_NAMES: Readonly<Record<string, StarshipDesignId>> = {
  "The Ninth Life": "ninth-life",
  "Frontier's Promise": "frontiers-promise",
  "The Celestial Archive": "celestial-archive",
  "The Lantern Ferry": "lantern-ferry",
  "The Jlockeed Skylark": "jlockeed-skylark",
  "Ember of Departure": "ember-of-departure",
  "The Silent Choir": "silent-choir",
};

export const LAUNCHED_DESIGNS: readonly StarshipDesignId[] = Object.values(STARSHIP_DESIGN_NAMES);

/** The design a Starship wears: the shipyard's while Dormant, else its name's, a name no design has one by its hash. */
export function starshipDesignOf(launched: boolean, name: string | undefined): StarshipDesignId {
  if (!launched) return "shipyard";
  const named = name === undefined ? undefined : STARSHIP_DESIGN_NAMES[name];
  return named ?? LAUNCHED_DESIGNS[hashId(name ?? "") % LAUNCHED_DESIGNS.length] ?? "ember-of-departure";
}

/** The dock lamp's light; R3334000: the shipyard's idle sweeps it too (ShipyardIdle.tsx). */
export const SHIPYARD_LAMP = "#e8f4ff";

// The modules

const PREFIX = "stinkyscape-";

/**
 * Every piece definition's module, by its id: the 46 cards that print Starship Piece (stinkyscape.ts
 * `STARSHIP_PIECES`), the Orca (079), which #4154 took the keyword from and whose card still draws its
 * module, and the three Jlockeed weapons that are pieces only when Embiggened (#127 to #129). The tier is
 * the one the card's name marks (`tierOf`), 1 where it marks none.
 */
export const STARSHIP_MODULE_IDS: Readonly<Record<string, readonly [ModuleKind, number]>> = Object.fromEntries(
  (
    [
      ["038", "shield", 1], ["040", "poison", 1], ["043", "healing", 1], ["048", "chassis", 1], ["049", "spacemine", 1],
      ["050", "beam", 3], ["051", "repeater", 3], ["052", "cannon", 3], ["053", "flak", 3],
      ["054", "beam", 4], ["055", "repeater", 4], ["056", "cannon", 4], ["057", "flak", 4],
      ["058", "beam", 5], ["059", "repeater", 5], ["060", "cannon", 5], ["061", "flak", 5],
      ["062", "drill", 1], ["063", "drill", 2], ["064", "drill", 3], ["065", "drill", 4], ["066", "drill", 5],
      ["067", "tractor", 1], ["079", "orca", 1], ["090", "afterburner", 1], ["093", "nanobots", 1], ["098", "booster", 1],
      ["100", "ap-rounds", 1], ["101", "overdrive", 1], ["104", "plating", 1], ["105", "disintegrex", 1],
      ["106", "warpfield", 1], ["107", "rail", 1], ["108", "trila", 1], ["122", "vamp-rounds", 1],
      ["131", "stimulus", 1], ["132", "crystal", 1], ["133", "capacitor", 1], ["134", "felinor", 1], ["136", "magic", 1],
      ["140", "rush-launcher", 1], ["141", "fruit-launcher", 1], ["142", "jade-launcher", 1], ["143", "book-launcher", 1],
      ["175", "frost", 1], ["177", "cloaking", 1], ["t-ai-10", "salvage", 1],
      ["127", "siege-tank", 1], ["128", "yamato", 1], ["129", "missile-pod", 1],
    ] as const
  ).map(([suffix, kind, tier]) => [`${PREFIX}${suffix}`, [kind, tier] as const]),
);

type KindSpec = { group: ModuleGroup; mount: Hardpoint; hangar: Hangar; energy: string };

function kinds(group: ModuleGroup, mount: Hardpoint, hangar: Hangar, energies: Readonly<Partial<Record<ModuleKind, string>>>): [ModuleKind, KindSpec][] {
  return Object.entries(energies).map(([kind, energy]) => [kind as ModuleKind, { group, mount, hangar, energy: energy ?? OUTLINE }]);
}

/** Each kind's group, hardpoint, bay and energy (the color its glow, shot or fluid takes). */
export const MODULE_KINDS: Readonly<Record<ModuleKind, KindSpec>> = Object.fromEntries([
  ...kinds("weapon", "bow", "range", {
    beam: "#4ff0ff", repeater: "#ffa04a", cannon: "#ff5a2a", flak: "#ff8a3a", "ap-rounds": "#c0c8d0", "vamp-rounds": "#ff2a3a",
  }),
  ...kinds("miner", "keel", "orebay", { drill: "#4fa8ff" }),
  ...kinds("defense", "spine", "shieldlab", { shield: "#5ad8ff", plating: "#dfe8ff", crystal: "#7af0d0", capacitor: "#8ab8ff", booster: "#7fe8ff" }),
  ...kinds("engine", "stern", "teststand", { afterburner: "#ff7a2a", overdrive: "#ff4a3a", warpfield: "#8a6aff", stimulus: "#ff9a3a" }),
  ...kinds("launcher", "flank", "loading", { "rush-launcher": "#ff6a3a", "fruit-launcher": "#ff6a9a", "jade-launcher": "#2fbf7a", "book-launcher": "#c86aff" }),
  ...kinds("pod", "flank", "medbay", {
    healing: "#ff6a9a", poison: "#8aff3a", frost: "#9ae8ff", magic: "#c86aff", cloaking: "#9aa8c8", felinor: "#c08aff", nanobots: "#6aff9a", tractor: "#6ab8ff",
  }),
  ...kinds("odd", "bow", "hangar", { disintegrex: "#7aff5a", rail: "#b48aff", trila: "#ff8a5a" }),
  ...kinds("odd", "keel", "hangar", { orca: "#6ab8ff" }),
  ...kinds("odd", "stern", "hangar", { spacemine: "#ff3a2a" }),
  ...kinds("odd", "spine", "hangar", { chassis: "#bfe4ff", salvage: "#5affb0" }),
  ...kinds("weapon", "bow", "blueprint", { yamato: "#ff9ad8" }),
  ...kinds("odd", "keel", "blueprint", { "siege-tank": "#ff6a3a" }),
  ...kinds("launcher", "flank", "blueprint", { "missile-pod": "#ff6a3a" }),
  ...kinds("pod", "flank", "hangar", { spare: "#9aa8b8" }),
]) as Record<ModuleKind, KindSpec>;

/** A piece's module; an id that is no piece draws the spare plate, tier 1. */
export function starshipModuleOf(defId: string): StarshipModule {
  const [kind, tier] = STARSHIP_MODULE_IDS[defId] ?? (["spare", 1] as const);
  const { group, mount, hangar } = MODULE_KINDS[kind];
  return { defId, kind, tier, group, mount, hangar };
}

// What the painter draws

/**
 * A Starship's picture's inputs: its pieces oldest first, its launch, its design and its livery (`null`: the design's
 * own), and R3335000's engine trail and piece skin (`null` or none: the livery's glow, the modules' gunmetal).
 */
export type StarshipArt = {
  pieces: readonly StarshipPieceRef[];
  launched: boolean;
  design: StarshipDesignId;
  livery: Livery | null;
  radiant: boolean;
  trail?: StarshipTrail | null;
  skin?: ModuleSkin | null;
};

/**
 * R3335000: a Starship's picture's inputs, a launched one's in its seat's `look`: its hull pick's design in place of
 * its name's, its livery, trail and piece skin, each kind's standard (or an id no cosmetic has) keeping what it draws
 * without one. A Dormant one keeps its shipyard whatever the look.
 */
export function starshipArtOf(
  pieces: readonly StarshipPieceRef[],
  launched: boolean,
  name: string | undefined,
  radiant: boolean,
  look: StarshipLook | null = null,
): StarshipArt {
  const art: StarshipArt = { pieces, launched, design: starshipDesignOf(launched, name), livery: null, radiant };
  if (look === null || !launched) return art;
  return {
    ...art,
    design: lookPick(HULL_DESIGNS, look.starshipHull) ?? art.design,
    livery: lookPick(LIVERIES, look.starshipLivery),
    trail: lookPick(TRAILS, look.starshipTrail),
    skin: lookPick(PIECE_SKINS, look.starshipPieceSkin),
  };
}

function keyOf(value: object | null | undefined): string {
  return value === null || value === undefined ? "" : JSON.stringify(value);
}

/** A Starship's picture's memo key: everything it draws from, its pieces by id and face, oldest first. */
export function starshipArtKey(ship: StarshipArt): string {
  const pieces = ship.pieces.map((piece) => `${piece.defId}${piece.radiant ? "*" : ""}`).join(",");
  return `starship|${ship.design}|${keyOf(ship.livery)}|${keyOf(ship.trail)}|${keyOf(ship.skin)}|${ship.launched}|${ship.radiant}|${pieces}`;
}
