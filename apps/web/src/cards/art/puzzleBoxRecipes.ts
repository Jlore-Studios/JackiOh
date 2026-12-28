// R8363000: the Puzzle Box set's scenes, one recipe per entry. Every card stands in the same puzzle hall (a checkered
// floor, tall shelves, one lamp) and `hashId(id)` varies it; what the card is, its `subject`, is its own. The set is met
// in puzzles alone, so it has no brief pass of its own. Presentation only (CLAUDE.md rule 7).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";

export const PUZZLE_BOX_PREFIX = "puzzlebox-";

/** Every entry of the Puzzle Box set with what it draws in the hall, in card order. */
export const PUZZLE_BOX_SCENE_CARDS: readonly (readonly [string, readonly ScenePlacement[]])[] = [
  ["puzzlebox-001", [{ part: "scrap-golem", x: 50, y: 82, scale: 1.3 }]], // Practice Golem
  ["puzzlebox-002", [{ part: "chess-piece", x: 50, y: 80, scale: 1.5, paint: "cyan-400" }]], // Glass Pawn
  [
    "puzzlebox-003",
    [
      { part: "mirror", x: 50, y: 78, scale: 1.4 },
      { part: "crystal", x: 34, y: 84, scale: 0.9 },
      { part: "crystal", x: 68, y: 86, scale: 0.8, flip: -1 },
    ],
  ], // Mirror Shard
  ["puzzlebox-004", [{ part: "key", x: 50, y: 54, scale: 1.6, paint: "blue-200" }]], // Mana Key
  ["puzzlebox-005", [{ part: "reset-lever", x: 50, y: 80, scale: 1.5 }]], // Lever
  [
    "puzzlebox-006",
    [
      { part: "standing-stone", x: 30, y: 82, scale: 1 },
      { part: "standing-stone", x: 50, y: 82, scale: 1 },
      { part: "standing-stone", x: 70, y: 82, scale: 1 },
    ],
  ], // Domino
  ["puzzlebox-007", [{ part: "spike-trap", x: 50, y: 82, scale: 1.4 }]], // Tripwire Tile
  ["puzzlebox-008", [{ part: "scales", x: 50, y: 78, scale: 1.4 }]], // Counterweight
  ["puzzlebox-009", [{ part: "chest", x: 50, y: 82, scale: 1.3 }, { part: "lightning", x: 50, y: 44, scale: 1.1 }]], // Fuse Box
  ["puzzlebox-010", [{ part: "rune-circle", x: 50, y: 86, scale: 1.3 }, { part: "standing-stone", x: 50, y: 82, scale: 1.2 }]], // Sigil Stone
  ["puzzlebox-011", [{ part: "card-fan", x: 50, y: 66, scale: 1.5 }]], // Double Take
  ["puzzlebox-012", [{ part: "gear", x: 50, y: 76, scale: 1.8 }]], // Rotator
  ["puzzlebox-013", [{ part: "fountain", x: 50, y: 80, scale: 1.5 }]], // Healing Fountain
  ["puzzlebox-014", [{ part: "totem", x: 50, y: 82, scale: 1.4 }]], // Bulwark Totem
  ["puzzlebox-015", [{ part: "robot", x: 38, y: 82, scale: 1.1 }, { part: "robot", x: 64, y: 82, scale: 1.1, flip: -1 }]], // Copycat Construct
  [
    "puzzlebox-016",
    [
      { part: "rune-circle", x: 50, y: 86, scale: 1.7 },
      { part: "light-ring", x: 50, y: 58, scale: 1.5, paint: "violet-300" },
      { part: "card-ring", x: 50, y: 48, scale: 1.4 },
      { part: "gear", x: 26, y: 62, scale: 1.1 },
      { part: "gear", x: 74, y: 60, scale: 1.3 },
      { part: "chest", x: 50, y: 80, scale: 1.7 },
      { part: "crystal", x: 30, y: 88, scale: 0.8 },
      { part: "crystal", x: 71, y: 89, scale: 0.9, flip: -1 },
      { part: "crystal", x: 62, y: 92, scale: 0.6 },
      { part: "rune-circle", x: 50, y: 44, scale: 0.8 },
      { part: "key", x: 50, y: 42, scale: 0.9, paint: "blue-200" },
      { part: "motes", x: 50, y: 52, scale: 1, count: 5, spread: [16, 12], paint: "blue-200" },
      { part: "chess-piece", x: 18, y: 88, scale: 0.7, paint: "cyan-400" },
      { part: "chess-piece", x: 84, y: 88, scale: 0.7, flip: -1 },
    ],
  ], // The Puzzle Box
  ["puzzlebox-017", [{ part: "barrel", x: 50, y: 82, scale: 1.7 }, { part: "sparks", x: 50, y: 44, scale: 1.2, paint: "orange-400" }]], // Powder Keg
  [
    "puzzlebox-018",
    [
      { part: "tank", x: 50, y: 82, scale: 1.5 },
      { part: "smoke", x: 32, y: 52, scale: 0.9 },
      { part: "smoke", x: 68, y: 50, scale: 0.9, flip: -1 },
    ],
  ], // Pressure Vessel
  ["puzzlebox-019", [{ part: "statue", x: 50, y: 82, scale: 1.3 }, { part: "drops", x: 50, y: 40, scale: 0.8, paint: "red-500" }]], // Blood Idol
  [
    "puzzlebox-020",
    [
      { part: "candle", x: 50, y: 82, scale: 1.4 },
      { part: "sparks", x: 50, y: 42, scale: 1.4, paint: "orange-400" },
      { part: "embers", x: 50, y: 58, scale: 1.1 },
    ],
  ], // Short Fuse
  ["puzzlebox-021", [{ part: "lava", x: 50, y: 88, scale: 1.5 }, { part: "dust-cloud", x: 50, y: 62, scale: 1.3 }]], // Fault Line
  ["puzzlebox-022", [{ part: "door", x: 50, y: 82, scale: 1.5 }, { part: "axe-head", x: 50, y: 40, scale: 1.4 }]], // Guillotine
  ["puzzlebox-023", [{ part: "bell", x: 50, y: 56, scale: 1.8 }, { part: "echo-rings", x: 50, y: 56, scale: 1.4, paint: "blue-200" }]], // Death Toll
  ["puzzlebox-024", [{ part: "rails", x: 50, y: 80, scale: 1.3 }, { part: "lightning", x: 36, y: 50, scale: 1.3 }, { part: "lightning", x: 66, y: 52, scale: 1.1, flip: -1 }]], // Live Wire
  ["puzzlebox-025", [{ part: "hatch", x: 50, y: 80, scale: 1.8 }]], // Trapdoor
  ["puzzlebox-026", [{ part: "barrel", x: 50, y: 80, scale: 1.5 }, { part: "blast-rings", x: 50, y: 50, scale: 1.3 }]], // War Drum
  ["puzzlebox-027", [{ part: "coin", x: 50, y: 34, scale: 2.4 }, { part: "scales", x: 50, y: 92, scale: 1.2 }]], // Weighted Coin
  ["puzzlebox-028", [{ part: "chess-piece", x: 38, y: 82, scale: 1 }, { part: "chess-piece", x: 62, y: 82, scale: 1.6, flip: -1 }, { part: "coin", x: 50, y: 40, scale: 1 }]], // Double or Nothing
  ["puzzlebox-029", [{ part: "gust", x: 34, y: 78, scale: 1.4 }, { part: "gust", x: 66, y: 66, scale: 1.4, flip: -1 }, { part: "chess-piece", x: 50, y: 48, scale: 1.1 }]], // Updraft
  ["puzzlebox-030", [{ part: "lava-flats", x: 50, y: 80, scale: 1.6 }, { part: "flames", x: 26, y: 84, scale: 1.6 }, { part: "flames", x: 76, y: 82, scale: 2 }, { part: "chess-piece", x: 50, y: 40, scale: 1.1 }]], // The Floor Is Lava
  ["puzzlebox-031", [{ part: "boards", x: 50, y: 70, scale: 1.5 }, { part: "standing-stone", x: 50, y: 90, scale: 1 }, { part: "chess-piece", x: 24, y: 78, scale: 1.4 }, { part: "chess-piece", x: 76, y: 44, scale: 1.4 }]], // Seesaw
  ["puzzlebox-032", [{ part: "conveyor", x: 50, y: 80, scale: 1.6 }, { part: "chess-piece", x: 28, y: 76, scale: 1.2 }, { part: "chess-piece", x: 50, y: 40, scale: 0.8 }, { part: "chess-piece", x: 72, y: 76, scale: 1.2 }]], // Conveyor Belt
  ["puzzlebox-033", [{ part: "door", x: 50, y: 92, scale: 1.8 }, { part: "padlock", x: 50, y: 38, scale: 2 }]], // Deadbolt
  ["puzzlebox-034", [{ part: "house", x: 34, y: 82, scale: 1 }, { part: "house", x: 66, y: 82, scale: 1, flip: -1 }, { part: "padlock", x: 50, y: 48, scale: 1.2 }]], // Foreclosure
  ["puzzlebox-035", [{ part: "wrecking-ball", x: 68, y: 12, scale: 1.7 }, { part: "scrap-heap", x: 36, y: 90, scale: 1.2 }]], // Wrecking Ball
  ["puzzlebox-036", [{ part: "chess-piece", x: 64, y: 90, scale: 3 }, { part: "chess-piece", x: 26, y: 88, scale: 0.7 }]], // Growing Pains
  ["puzzlebox-037", [{ part: "chessboard", x: 50, y: 60, scale: 1.8 }, { part: "ring-arc", x: 50, y: 60, scale: 1.8 }]], // Flipside
  ["puzzlebox-038", [{ part: "drapes", x: 50, y: 70, scale: 1.4 }, { part: "ghost", x: 34, y: 80, scale: 0.9 }, { part: "ghost", x: 66, y: 80, scale: 0.9, flip: -1 }]], // Curtain Call
];

/** Salts the stream that varies a hall, so it shares no draw with the scene's own (scene.ts `SCENE_SALT`). */
const HALL_SALT = 0x83630001;
/** How far a placement strays from its place in the hall, in the box's 100 units, either way. */
const STRAY = 5;
/** Where the emblem stands: the box's upper corners, inside the band every face's window shows. */
const EMBLEM = { left: 18, right: 82, y: 28, size: 5 } as const;

function hall(id: string, subject: readonly ScenePlacement[]): Readonly<Record<SceneLayer, readonly ScenePlacement[]>> {
  const rng = seededRandom((hashId(id) ^ HALL_SALT) >>> 0);
  const near = (at: number): number => round2(at + (rng() * 2 - 1) * STRAY);
  const side = rng() < 0.5 ? 1 : -1;
  return {
    sky: [{ part: "ceiling-lights", x: 50, y: near(12), scale: 1.2 }],
    far: [
      { part: "bookshelf", x: near(16), y: 72, scale: 1.1 },
      { part: "bookshelf", x: near(84), y: 72, scale: 1.1, flip: -1 },
    ],
    mid: [
      { part: "checker-floor", x: 50, y: 92, scale: 1.3 },
      { part: "chess-piece", x: near(side === 1 ? 24 : 76), y: 80, scale: 0.8, flip: side, fade: 0.75 },
    ],
    subject,
    near: [{ part: "gear", x: near(side === 1 ? 82 : 18), y: 92, scale: 0.9 }],
    light: [
      { part: "halo", x: near(50), y: near(54), scale: 2, paint: "violet-300" },
      { part: "light-ring", x: near(50), y: 64, scale: 1, paint: "cyan-400" },
    ],
    particles: [
      { part: "motes", x: 50, y: 46, scale: 1.3, count: 2, spread: [18, 14], paint: "violet-300" },
      { part: "sparks", x: near(50), y: 50, scale: 1.1, spread: [16, 12], paint: "blue-200" },
    ],
  };
}

/** Every Puzzle Box entry's scene, by id. */
export const PUZZLE_BOX_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  PUZZLE_BOX_SCENE_CARDS.map(([id, subject]) => [
    id,
    {
      family: "classic",
      sky: ["slate-900", "blue-900"],
      light: { x: 50, y: 50, r: 36, paint: "violet-300", opacity: 0.32 },
      emblem: { x: hashId(id) % 2 === 0 ? EMBLEM.left : EMBLEM.right, y: EMBLEM.y, size: EMBLEM.size, rotate: 0 },
      layers: hall(id, subject),
    } satisfies SceneRecipe,
  ]),
);
