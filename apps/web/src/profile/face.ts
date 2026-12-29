// A player's profile picture and frame (#10039, R10039000): the client's half. The server says what a player
// wears (`face`, left out for the default) and takes a pick; this only names what to draw, and an id this build
// does not know, or anything that is no id, draws as its kind's default (R10039002).

import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import type { ProfileFace } from "../wire/generated/ProfileFace.ts";

export type { ProfileFace };

/** The two slots of a face, by their registry kinds. */
export const FACE_SLOT_KINDS = ["profilePicture", "profileFrame"] as const;
export type FaceSlotKind = (typeof FACE_SLOT_KINDS)[number];

const KIND_OF: ReadonlyMap<string, string> = new Map(COSMETICS.map((cosmetic) => [cosmetic.id, cosmetic.kind]));

export const DEFAULT_PICTURE_ID = "picture-standard";
export const DEFAULT_FRAME_ID = "frame-plain";

/** What `GET /api/profile` says the account picked: null, never picked. */
export type FacePicks = { picture: string | null; frame: string | null };

/** The registry id `raw` draws as in the slot `kind`: itself where this build knows it, an owned hero portrait too as a picture, else the default. */
export function faceIdOf(kind: FaceSlotKind, raw: unknown): string {
  if (typeof raw === "string") {
    if (KIND_OF.get(raw) === kind) return raw;
    if (kind === "profilePicture" && portraitOfCosmetic(raw) !== null) return raw;
  }
  return kind === "profilePicture" ? DEFAULT_PICTURE_ID : DEFAULT_FRAME_ID;
}

/** `face` as an answer read as untrusted holds it, ready to draw. */
export function drawnFace(face: unknown): ProfileFace {
  const { picture, frame } = (typeof face === "object" && face !== null ? face : {}) as { picture?: unknown; frame?: unknown };
  return { picture: faceIdOf("profilePicture", picture), frame: faceIdOf("profileFrame", frame) };
}
