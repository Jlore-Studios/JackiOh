// The scene recipe reads and the face render the art tests share (cards/art/*Scenes.test.ts).

import { render } from "@testing-library/react";
import type { CardDef } from "@jackioh/shared";

import { motifFor } from "../cards/art/motifs.ts";
import type { FULL_ART_MOTION } from "../cards/art/motion.ts";
import { artSeedOf } from "../cards/art/pictures.ts";
import { artSpec, type ArtSpec } from "../cards/art/procedural.ts";
import { SCENE_LAYERS, sceneRecipeOf, type SceneRecipe } from "../cards/art/scene.ts";
import { ALT_SCENE_RECIPES, SCENE_RECIPES } from "../cards/art/sceneRecipes.ts";
import { proceduralArtUri } from "../cards/art/svg.ts";
import { compositionOf, themeFor } from "../cards/art/themes.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { faceModel } from "../cards/model.ts";
import { def } from "./catalog.ts";

export const SVG_PREFIX = "data:image/svg+xml,";

/** A data URI's SVG text. */
export function svgOf(uri: string): string {
  return decodeURIComponent(uri.slice(SVG_PREFIX.length));
}

/** `id`'s scene recipe, as its own seed reads it. */
export function recipe(id: string): SceneRecipe {
  const found = sceneRecipeOf(id);
  if (found === null) throw new Error(`no recipe for ${id}`);
  return found;
}

/** `id`'s Alt art recipe. */
export function alt(id: string): SceneRecipe {
  const found = ALT_SCENE_RECIPES[id];
  if (found === undefined) throw new Error(`no alt recipe for ${id}`);
  return found;
}

/** `id`'s normal recipe. */
export function normal(id: string): SceneRecipe {
  const found = SCENE_RECIPES[id];
  if (found === undefined) throw new Error(`no recipe for ${id}`);
  return found;
}

/** Where a picture's subject stands and how big: its figure, else its subject layer's first placement. */
export function anchorOf(scene: SceneRecipe): { x: number; y: number; scale: number } | null {
  if (scene.figure !== undefined) return { x: scene.figure.x, y: scene.figure.y, scale: scene.figure.scale };
  const first = scene.layers.subject?.[0];
  return first === undefined ? null : { x: first.x, y: first.y, scale: first.scale ?? 1 };
}

/** Every part a recipe places, in any layer. */
export function partsOf(scene: SceneRecipe): Set<string> {
  return new Set(SCENE_LAYERS.flatMap((layer) => (scene.layers[layer] ?? []).map((placed) => placed.part)));
}

/** The picture `seedId` draws on `card`'s face, as its window's painter draws it (CardArt): the procedural painter's. */
export function uriOf(card: CardDef, seedId: string, radiant: boolean, motion: (typeof FULL_ART_MOTION)[string] | null = null): string {
  const theme = themeFor(card.tags, card.type);
  return proceduralArtUri(seedId, theme, compositionOf(card.id, card.type), radiant, motifFor(card.name, theme), motion);
}

/** `card`'s art spec as the procedural painter draws it. */
export function specOf(card: CardDef, radiant: boolean): ArtSpec {
  const theme = themeFor(card.tags, card.type);
  return artSpec(card.id, theme, compositionOf(card.id, card.type), radiant, motifFor(card.name, theme));
}

/** `card`'s Alt art spec as its painter draws it, its recipe read from its Alt art seed. */
export function altSpecOf(card: CardDef, radiant: boolean): ArtSpec {
  const theme = themeFor(card.tags, card.type);
  return artSpec(artSeedOf(card.id, "alt"), theme, compositionOf(card.id, card.type), radiant, motifFor(card.name, theme));
}

/** `id`'s full face, worn, as `.cf`. */
export function faceIn(id: string, radiant: boolean): HTMLElement {
  const { container } = render(<CardFace face={faceModel({ defId: id, def: def(id), radiant })} layout="full" worn />);
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error(`no face for ${id}`);
  return cf;
}

export function median(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? (sorted[mid] ?? 0) : ((sorted[mid - 1] ?? 0) + (sorted[mid] ?? 0)) / 2;
}
