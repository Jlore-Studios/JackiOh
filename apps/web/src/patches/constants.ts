// The Patch notes page's numbers (rule 9). Sizes and spacing live in patches.css.

import { upTo } from "../breakpoints.ts";

/** R724000: the others show their name, span and count. */
export const RELEASES_OPEN_ON_LOAD = 1;

/** R507: the rest load their snapshots only when opened. */
export const PATCHES_OPEN_ON_LOAD = 1;

/** GitHub's limit on a release's notes; a longer patch lists its cards more briefly (github.ts). */
export const GITHUB_RELEASE_BODY_LIMIT = 125_000;

/** #2681: a 16:9 full-screen canvas, as a monitor shows it (releaseArt.ts). */
export const RELEASE_ART_WIDTH = 1920;
export const RELEASE_ART_HEIGHT = 1080;

/** #2681: a patch that changed more is sampled evenly, first and last included. */
export const RELEASE_ART_CARD_LIMIT = 7;

/** R3012001: a major's poster, picked by rarity. */
export const RELEASE_ART_MAJOR_CARD_LIMIT = 11;

/** R3012001: so the poster's fan holds more of them. */
export const RELEASE_ART_MAJOR_CARD_SCALE = 0.85;

/**
 * R3012001, rule 13: published releases and static pages link every micro's art up to and including this
 * one (in patches.json's order, never compared as a version: R105), so each keeps its file.
 */
export const RELEASE_ART_LEGACY_MICRO_LAST = "v0.5.11n";

/** R3012000: the legend collapses into a drawer; patches.css's phone block holds the same number. */
export const PATCH_LEGEND_PHONE_QUERY = upTo("narrow");

/** R3012000: an IntersectionObserver `rootMargin`: an entry in this top band counts as in view. */
export const PATCH_LEGEND_BAND_MARGIN = "0px 0px -80% 0px";
