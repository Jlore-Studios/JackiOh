// R3400001, R3405001: signature Legendary and Mythic sounds, appended after the event's row by cues.ts
// `cuesFor`: a Spell's on `cardPlayed`, a Unit's on its face-up `summoned`. R3405000: a Field Spell reaching
// the field without a play (The Cane) sounds on its backrow `summoned`. Only the event's own `defId` is read,
// so a hidden play (R97), a face-down set (`formerId`, R227) and other cards sound nothing (R203).
// R3402001: Core's ten, on their first beat: a Trap's on `trapFired` (a face-up Field Trap firing again
// reveals nothing, R2657001), Core's two Field Spells' on `cardPlayed`.
// R3407001: Stinkyscape's 23; a Field Spell sounds on its backrow `summoned`, never also on `cardPlayed`
// (twice), under the R97 and R227 guards. R3395000: Stinkyscape 001 to 090's 24 on the same terms.

import type { GameEvent, Row } from "@jackioh/shared";

import { HIDDEN_DEF_ID } from "./constants.ts";
import type { SfxId, SoundCue } from "./types.ts";

/** A signature card's sound and the event it sounds on. */
export type SignatureSound =
  | { readonly sfx: SfxId; readonly on: "cardPlayed" }
  | { readonly sfx: SfxId; readonly on: "summoned"; readonly row: Row }
  | { readonly sfx: SfxId; readonly on: "trapFired" };

/** Each signature card's own sound, and the event it sounds on. */
export const SIGNATURE_SFX: Readonly<Record<string, SignatureSound>> = {
  // Bob's Plan.
  "meditativeplus-001": { sfx: "inkSummit", on: "cardPlayed" },
  // Bob, Wisconsin's Strongest Soldier.
  "meditativeplus-024": { sfx: "plowHeave", on: "summoned", row: "units" },
  // Scratch Pad.
  "meditativeplus-026": { sfx: "cursorTear", on: "cardPlayed" },
  // Seance.
  "traininggrounds-037": { sfx: "seanceChant", on: "cardPlayed" },
  // Tutorial Master.
  "traininggrounds-038": { sfx: "slateRap", on: "summoned", row: "units" },
  // Call to Chaos (Training-Grounds Edition).
  "traininggrounds-039": { sfx: "diceGong", on: "cardPlayed" },
  // The Training-Grounds Golem.
  "traininggrounds-039-1": { sfx: "timberLash", on: "summoned", row: "units" },
  // Goetzmann Game Design.
  "traininggrounds-040": { sfx: "pencilArpeggio", on: "cardPlayed" },
  // R3402001: Core's ten.
  "core-052": { sfx: "silasScratch", on: "summoned", row: "units" }, // Silly Silas
  "core-083": { sfx: "crucibleChoir", on: "cardPlayed" }, // Transmogulate
  "core-085": { sfx: "hatchWeld", on: "trapFired" }, // Unlicensed Experimentation
  "core-087": { sfx: "pocketZip", on: "cardPlayed" }, // Pocket Chaos
  "core-093": { sfx: "stadiumCheer", on: "cardPlayed" }, // Combo-Index
  "core-095": { sfx: "jackpotReels", on: "cardPlayed" }, // Call to Chaos (Core Edition)
  "core-096": { sfx: "pawnWaltz", on: "trapFired" }, // My Pawn
  "core-097": { sfx: "wishWind", on: "cardPlayed" }, // Zephrys
  "core-098": { sfx: "heroicFanfare", on: "cardPlayed" }, // Heroic Power
  "core-099": { sfx: "forgeAnvil", on: "cardPlayed" }, // Craft a Card
  // R3407001: Stinkyscape.
  // MELCHIOR.
  "stinkyscape-018-1": { sfx: "ballotBeep", on: "summoned", row: "backrow" },
  // BALTHASAR.
  "stinkyscape-018-2": { sfx: "lullabySigh", on: "summoned", row: "backrow" },
  // CASPER.
  "stinkyscape-018-3": { sfx: "compactTut", on: "summoned", row: "backrow" },
  // xxFreshJack.
  "stinkyscape-109": { sfx: "glitchDrop", on: "summoned", row: "units" },
  // iKwzki.
  "stinkyscape-110": { sfx: "levelUpArp", on: "summoned", row: "units" },
  // Shockwave447.
  "stinkyscape-111": { sfx: "markerThunder", on: "summoned", row: "units" },
  // Job Application.
  "stinkyscape-112": { sfx: "stampTrill", on: "summoned", row: "backrow" },
  // Paycheck.
  "stinkyscape-112-1": { sfx: "tillRattle", on: "cardPlayed" },
  // Scornboi.
  "stinkyscape-115": { sfx: "gavelSlam", on: "summoned", row: "units" },
  // Megabase.
  "stinkyscape-116": { sfx: "dockingChime", on: "summoned", row: "units" },
  // IN33DH3.
  "stinkyscape-147": { sfx: "keyboardPing", on: "summoned", row: "units" },
  // IN33DH3 Prime.
  "stinkyscape-147-1": { sfx: "synthSnap", on: "summoned", row: "units" },
  // Wardrum Blob.
  "stinkyscape-147-2": { sfx: "blobDrum", on: "summoned", row: "backrow" },
  // Alteran Reach.
  "stinkyscape-148": { sfx: "warpSparkle", on: "summoned", row: "backrow" },
  // Edge of the Universe.
  "stinkyscape-148-1": { sfx: "tearChoir", on: "cardPlayed" },
  // Wildar.
  "stinkyscape-149": { sfx: "cackleThunder", on: "cardPlayed" },
  // Call to Chaos (Stinky Edition).
  "stinkyscape-150": { sfx: "kazooRatchet", on: "cardPlayed" },
  // Stinkyscape Golem.
  "stinkyscape-150-1": { sfx: "thrusterSniff", on: "summoned", row: "units" },
  // Call to Chaos (Scape Edition).
  "stinkyscape-151": { sfx: "marbleGong", on: "cardPlayed" },
  // Sanctum.
  "stinkyscape-152": { sfx: "sanctumBell", on: "summoned", row: "backrow" },
  // Stimmycheck.
  "stinkyscape-153": { sfx: "cashWhistle", on: "cardPlayed" },
  // Narcor.
  "stinkyscape-t-narcor": { sfx: "whisperClink", on: "cardPlayed" },
  // Red Narcor.
  "stinkyscape-t-red-narcor": { sfx: "crystalRise", on: "cardPlayed" },
  // R3405001: Meditative's.
  // Introspection.
  "meditative-007": { sfx: "bowlBreath", on: "cardPlayed" },
  // Reach the Summit.
  "meditative-008": { sfx: "peakFlute", on: "cardPlayed" },
  // Double Header.
  "meditative-011": { sfx: "ticketHorn", on: "cardPlayed" },
  // True Craft a Card.
  "meditative-017": { sfx: "forgeQuench", on: "cardPlayed" },
  // Aestheticize the Game.
  "meditative-020": { sfx: "brushGuzheng", on: "cardPlayed" },
  // Alternate Fate.
  "meditative-026": { sfx: "wellGush", on: "cardPlayed" },
  // Red Jade.
  "meditative-039-4": { sfx: "minePick", on: "cardPlayed" },
  // Jade Beauty.
  "meditative-039-5": { sfx: "jadeZither", on: "summoned", row: "units" },
  // Feng Shui.
  "meditative-040": { sfx: "windChime", on: "cardPlayed" },
  // CN Flea Market.
  "meditative-042": { sfx: "marketGong", on: "cardPlayed" },
  // Knowledge Breaker.
  "meditative-045": { sfx: "chalkHush", on: "summoned", row: "units" },
  // Knowledge Breaker Prime.
  "meditative-045-1": { sfx: "porcelainRoar", on: "summoned", row: "units" },
  // 饕餮.
  "meditative-047": { sfx: "bronzeGulp", on: "summoned", row: "units" },
  // YileGPT.
  "meditative-049": { sfx: "modemGuqin", on: "summoned", row: "units" },
  // YileGPT Prime.
  "meditative-049-1": { sfx: "serverChoir", on: "summoned", row: "units" },
  // Yile's Virus.
  "meditative-049-2": { sfx: "dialupStutter", on: "summoned", row: "units" },
  // AI Girlfriend.
  "meditative-049-3": { sfx: "holoBow", on: "summoned", row: "units" },
  // Devin Bot.
  "meditative-051": { sfx: "synthPops", on: "summoned", row: "units" },
  // Skull of J'Nari.
  "meditative-063": { sfx: "skullMutter", on: "cardPlayed" },
  // Keymaster Keenus.
  "meditative-065": { sfx: "keyJangle", on: "summoned", row: "units" },
  // Pareto Optimality.
  "meditative-071": { sfx: "caneCrack", on: "cardPlayed" },
  // The Cane: on landing, since Pareto puts it there without a play.
  "meditative-071-1": { sfx: "caneThunder", on: "summoned", row: "backrow" },
  // Ever Growing Tree.
  "meditative-075": { sfx: "rootCreak", on: "cardPlayed" },
  // Touched by KY.
  "meditative-079": { sfx: "chalkGasp", on: "summoned", row: "units" },
  // Aluneth.
  "meditative-080": { sfx: "frostPages", on: "cardPlayed" },
  // Mayor Medinamogger.
  "meditative-086": { sfx: "coinCheer", on: "summoned", row: "units" },
  // Tatches the Totem.
  "meditative-087": { sfx: "totemDrums", on: "summoned", row: "units" },
  // Call to Chaos (Meditative Edition).
  "meditative-095": { sfx: "templeDie", on: "cardPlayed" },
  // CN Golem.
  "meditative-095-1": { sfx: "golemStomp", on: "summoned", row: "units" },
  // Jlockeed's Evil Blueprints.
  "meditative-097": { sfx: "klaxonSlam", on: "cardPlayed" },
  // Prison.
  "meditative-097-8": { sfx: "cellSlam", on: "summoned", row: "units" },
  // Jlockeed's Headquarters.
  "meditative-097-9": { sfx: "hangarRev", on: "summoned", row: "units" },
  // R3395000. Tylannt.
  "stinkyscape-006": { sfx: "vaultHiss", on: "summoned", row: "units" },
  // The Greatest Heist.
  "stinkyscape-007": { sfx: "safeChirp", on: "summoned", row: "backrow" },
  // Rod of Ages.
  "stinkyscape-016": { sfx: "stoneChime", on: "summoned", row: "backrow" },
  // Imitated Instrumentality.
  "stinkyscape-018": { sfx: "magiChord", on: "cardPlayed" },
  // ZolarKeth.
  "stinkyscape-026": { sfx: "lectureRumble", on: "summoned", row: "units" },
  // Drone Core VIII.
  "stinkyscape-034": { sfx: "pressStamp", on: "cardPlayed" },
  // Drone Core IX.
  "stinkyscape-035": { sfx: "corvetteRoar", on: "cardPlayed" },
  // Kwzka.
  "stinkyscape-037": { sfx: "popGasp", on: "summoned", row: "units" },
  // The Narcor Project.
  "stinkyscape-039": { sfx: "geigerHum", on: "summoned", row: "backrow" },
  // Great Paperclip Theory.
  "stinkyscape-044": { sfx: "wireRatchet", on: "cardPlayed" },
  // Beam mk5.
  "stinkyscape-058": { sfx: "beamWhine", on: "summoned", row: "units" },
  // Repeater mk5.
  "stinkyscape-059": { sfx: "rattleSteam", on: "summoned", row: "units" },
  // Cannon mk5.
  "stinkyscape-060": { sfx: "breechBoom", on: "summoned", row: "units" },
  // Flak mk5.
  "stinkyscape-061": { sfx: "flakWind", on: "summoned", row: "units" },
  // Miner mk5.
  "stinkyscape-066": { sfx: "crunchJackpot", on: "summoned", row: "units" },
  // Z'Zoth.
  "stinkyscape-070": { sfx: "choirHulls", on: "summoned", row: "units" },
  // A'Zoth.
  "stinkyscape-071": { sfx: "hornEcho", on: "summoned", row: "units" },
  // Paragon mk2.
  "stinkyscape-073": { sfx: "jetSnap", on: "summoned", row: "units" },
  // Paragon-X.
  "stinkyscape-074": { sfx: "whiteRing", on: "summoned", row: "units" },
  // Galaxy.
  "stinkyscape-080": { sfx: "hullDrills", on: "summoned", row: "units" },
  // Prototype-X1.
  "stinkyscape-085": { sfx: "klaxonSputter", on: "summoned", row: "units" },
  // Prototype-X2.
  "stinkyscape-086": { sfx: "moltenSnarl", on: "summoned", row: "units" },
  // Siva 1.
  "stinkyscape-087": { sfx: "shutterPurr", on: "summoned", row: "units" },
  // Siva 2.
  "stinkyscape-088": { sfx: "venomDrip", on: "summoned", row: "units" },
};

const NONE: readonly SoundCue[] = [];

/** R3400001, R3405000, R3407001: the signature sound `event` starts, or none. */
export function signatureCues(event: GameEvent): readonly SoundCue[] {
  // Stryker disable next-line ConditionalExpression: TypeScript's narrowing; every row's `on` is one of these three, so other types sound nothing anyway
  if (event.type !== "cardPlayed" && event.type !== "summoned" && event.type !== "trapFired") return NONE;
  // Stryker disable next-line ConditionalExpression: HIDDEN_DEF_ID names no row, so it sounds nothing anyway
  if (event.defId === HIDDEN_DEF_ID) return NONE;
  // R3402001: a firing again has sounded its signature already (R2657001); a set face down is a set (R227).
  if (event.type === "trapFired" ? event.again === true : event.formerId !== undefined) return NONE;
  // Stryker disable next-line ConditionalExpression: without it a missing id reads undefined or an Object.prototype member, neither with an `on`, so none anyway
  const own = Object.prototype.hasOwnProperty.call(SIGNATURE_SFX, event.defId) ? SIGNATURE_SFX[event.defId] : undefined;
  if (own === undefined || own.on !== event.type) return NONE;
  // Stryker disable next-line ConditionalExpression,LogicalOperator: `on` equals the event's type here, so the two "summoned" tests (each for TypeScript's narrowing) are one
  if (own.on === "summoned" && event.type === "summoned" && own.row !== event.row) return NONE;
  return [{ kind: "sfx", id: own.sfx, delayMs: 0 }];
}
