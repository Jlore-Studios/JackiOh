// R3342000: numbers that govern the tile aura (issue #3342, CLAUDE.md rule 9).
// A soft edge glow and motes for Legendary; a richer pattern for Mythic.

export const TILE_MOTES_LEGENDARY = 3;
export const TILE_MOTES_MYTHIC = 5;
export const TILE_PARTICLE_SHARE = 0.2;

export const TILE_HUE_SPREAD_DEG = 18;
export const TILE_VARIANTS = 12;

export const TILE_GLOW_PX = { Legendary: 8, Mythic: 12 } as const;
export const TILE_EDGE = { Legendary: 0.45, Mythic: 0.6 } as const;

export const TILE_PATTERN_OPACITY = 0.35;
export const TILE_DIM = 0.3;
export const TILE_LIT_BOOST = 0.4;

// R7602000: the tile aura rests at a low opacity and fires an occasional pulse at a jittered interval,
// the same rhythm as the layer auras. The edge and the Mythic pattern rest at TILE_EDGE_REST_OPACITY
// and TILE_PATTERN_REST_OPACITY and flare to TILE_EDGE and TILE_PATTERN_OPACITY while the pulse is on
// (TILE_PULSE_ACTIVE_MS); TILE_PULSE_MS, the old endless loop, is retired.
export const TILE_PULSE_MIN_MS = 4000;
export const TILE_PULSE_MAX_MS = 9000;
export const TILE_PULSE_ACTIVE_MS = 900;
export const TILE_EDGE_REST_OPACITY = 0.12;
export const TILE_PATTERN_REST_OPACITY = 0.12;

export const TILE_RIPPLE_MS = 700;
export const TILE_FLICKER_MS = 450;
export const TILE_FADE_OUT_MS = 350;

export const TILE_TOUCH_GAP_MS = 250;
export const TILE_MOTE_TRAVEL_PX = 24;
