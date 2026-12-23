// The art slice's public surface (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface A). Code inside `cards/` imports
// by path; code outside goes through `cards/index.ts`, which re-exports from here.

export type { ArtThemeId, Composition } from "./themes.ts";
export { compositionFor, compositionOf, themeFor } from "./themes.ts";
export { motifFor } from "./motifs.ts";
export type { ArtSpec } from "./procedural.ts";
export { artSpec } from "./procedural.ts";
export { hashId, seededRandom } from "./hash.ts";
export { artDataUri } from "./svg.ts";
export { ART_PLANES, type ArtPlane } from "./pictures.ts";
export { artPlaneBackground, artPlaneUri } from "./planes.ts";
export type { ArtManifest } from "./manifest.ts";
export { ART_MANIFEST, artLayers, artUrl } from "./manifest.ts";
export type { ArtShape, CardArtProps } from "./CardArt.tsx";
export { CardArt } from "./CardArt.tsx";
