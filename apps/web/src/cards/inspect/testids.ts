// Test ids of the inspect overlays. Every id starts with `inspect-`, never `card-` or `hand-card-`,
// so `cy.fieldCardByName` and `cy.handCardByName` cannot resolve to an overlay (B20).
// e2e/support/testids.ts block A14 mirrors these name for name.

export const INSPECT_HOVER = "inspect-hover";
export const INSPECT_SHEET = "inspect-sheet";
export const INSPECT_DETAIL = "inspect-detail";
export const INSPECT_SCRIM = "inspect-scrim";
/** R10929000: the card's class. */
export const INSPECT_CLASS = "inspect-class";
export const INSPECT_CLOSE = "inspect-close";
export const INSPECT_FACE = "inspect-face";
export const INSPECT_FACE_BASE = "inspect-face-base";
export const INSPECT_FACE_RADIANT = "inspect-face-radiant";
export const INSPECT_GLOSSARY = "inspect-glossary";
/** A face in play's printed text, where the two differ (SPEC §10.10). */
export const INSPECT_PRINTED = "inspect-printed";
/** #1017: a face's whole text, on its left in the preview, where the face prints less of it. */
export const INSPECT_EXTENDED = "inspect-extended";
/** R8685000: a touch hold's preview's line that holding on pins the card. */
export const INSPECT_PIN = "inspect-pin";
/** R279: the hover preview's column of the cards a face's text names. */
export const INSPECT_REFS = "inspect-refs";
/** R660: a card's flavour line and artist credit. */
export const INSPECT_FLAVOUR = "inspect-flavour";
/** R660: the artist credit inside it, where the sidecar names one. */
export const INSPECT_ARTIST = "inspect-artist";

// A list of cards (a graveyard or an exile pile).
export const INSPECT_LIST_HOVER = "inspect-list-hover";
export const INSPECT_LIST_SHEET = "inspect-list-sheet";
export const INSPECT_LIST_COUNT = "inspect-list-count";
export const INSPECT_LIST_CARD = "inspect-list-card";
export const INSPECT_LIST_MORE = "inspect-list-more";
export const INSPECT_LIST_DETAIL = "inspect-list-detail";
export const INSPECT_LIST_BACK = "inspect-list-back";

// R370, R371: a face-down backrow card's overlay (FaceDown.tsx), its cost, and its owner's note.
export const INSPECT_FACE_DOWN = "inspect-face-down";
export const INSPECT_FACE_DOWN_COST = "inspect-face-down-cost";
export const INSPECT_FACE_DOWN_MARKS = "inspect-face-down-marks";
export const INSPECT_NOTE = "inspect-note";

// SPEC §10.8: a face in play's states beside it (StateNotes.tsx): the tuned ribbon (R386), the other
// states (Brittle R385, enchantments E39, animated R383) and the lines-of-code line (E36).
export const INSPECT_TUNED = "inspect-tuned";
export const INSPECT_STATES = "inspect-states";
export const INSPECT_LOC = "inspect-loc";
/** R5558000: a card's complexity level beside its lines of code. */
export const INSPECT_COMPLEXITY = "inspect-complexity";
export const INSPECT_STATS = "inspect-stats";

/** R5693000: a card's long description in its detail view, its rules in whole sentences. */
export const INSPECT_LONG = "inspect-long";
