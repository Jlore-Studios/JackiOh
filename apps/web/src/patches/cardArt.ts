// #2681: a card window's art as one data URI, with no React, so the release artwork (releaseArt.ts) builds
// in Node too. It changes no card's look: it reads cards/art/svg.ts's builders and adds nothing.
//
// It makes `CardArt`'s choices, in its order (R503, R2170000, R2202000, R2511000, R2724000, R3572001), with
// a card's composition its own where it has one (R3338001's `compositionOf`).

import type { CardDef } from "@jackioh/shared";

import { motifFor } from "../cards/art/motifs.ts";
import { isStinkyscapeArt } from "../cards/art/stinkyscape.ts";
import { isStinkyscapePlusArt } from "../cards/art/stinkyscapeplus.ts";
import { legacyArtUri, proceduralArtUri, stinkyscapeArtUri, stinkyscapePlusArtUri, trainingGroundsArtUri } from "../cards/art/svg.ts";
import { compositionOf, themeFor } from "../cards/art/themes.ts";
import { isTrainingGroundsArt, LEGACY_PREFIX, snapshotArtOf } from "../cards/art/traininggrounds.ts";

export function proceduralCardArtUri(def: Pick<CardDef, "id" | "name" | "tags" | "type">, radiant: boolean): string {
  const theme = themeFor(def.tags, def.type);
  const coreId = snapshotArtOf(def.id);
  const name = coreId === null ? def.name : def.name.replace(LEGACY_PREFIX, "");
  if (isStinkyscapeArt(def.id)) return stinkyscapeArtUri(def.id, name, def.tags, def.type, radiant);
  if (isStinkyscapePlusArt(def.id)) return stinkyscapePlusArtUri(def.id, name, def.tags, def.type, radiant);
  if (isTrainingGroundsArt(def.id)) return trainingGroundsArtUri(def.id, name, def.tags, def.type, radiant);
  if (coreId !== null) return legacyArtUri(def.id, coreId, name, def.tags, def.type, radiant);
  return proceduralArtUri(def.id, theme, compositionOf(def.id, def.type), radiant, motifFor(name, theme));
}
