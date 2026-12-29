// The profile picture's sizes and timings (#10039). `profileFace.css` draws at `--face-size`.

/** The box a picture and its frame fill, in CSS px, by where it stands: a list's rows (the smallest), a friend's row, a seat of a match, and the account screen (the largest). */
export const FACE_SIZE_PX = { list: 24, row: 32, seat: 40, tile: 56, header: 72 } as const;

export type FaceSize = keyof typeof FACE_SIZE_PX;

/** One turn of a Legendary or Mythic picture's or frame's moving layer. */
export const FACE_TURN_MS = 14_000;
/** One breath of its light, there and back. */
export const FACE_BREATH_MS = 3_600;
