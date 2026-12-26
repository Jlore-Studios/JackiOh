// Card presentation settings (B28). One localStorage key; every storage access sits in try/catch,
// because storage can be missing, full, or throw on access (private mode, sandboxed frames). When
// storage refuses a write the value lives on in memory, so the toggle still works for this page.
//
// R1834004: `opponentCosmetics` on, an opponent's cards and side wear the loadout their seat froze
// when the match began (game/wearer.ts); off, the defaults, on a live, watched or replayed board alike.
// R2721000: `rarityFoil`, off by default, gives a Mythic face its rarity foil (model.ts foilFor).
// R2718000, R2721000: `setWatermarks` (setMark.ts) and `rarityFoil` stay on the device
// (`DEVICE_CARD_SETTINGS`), never the account.
// R3344001: `deviceTilt`, off by default, lets a card in the card views tilt with the phone's orientation (tilt.ts); the
// switch asks the phone's leave once where it asks (settings/controls.tsx), and it stays on the device too.

import { useSyncExternalStore } from "react";
import { getStoredRaw, parseStoredJson, setStored } from "../net/storage.ts";
import { isRecord } from "../wire/json.ts";

export type BoardNamesOption = "artFirst" | "always" | "never";

export const BOARD_NAMES_DEFAULT: BoardNamesOption = "artFirst";
export const BOARD_NAMES_VALUES: readonly BoardNamesOption[] = ["artFirst", "always", "never"] as const;

/** R3339000: whether a stored or chosen value is one of the board-names options. */
export function isBoardNamesOption(value: unknown): value is BoardNamesOption {
  return BOARD_NAMES_VALUES.some((option) => option === value);
}

export type CardSettings = {
  hoverPreviews: boolean;
  animatedFoil: boolean;
  fullArt: boolean;
  opponentCosmetics: boolean;
  setWatermarks: boolean;
  rarityFoil: boolean;
  deviceTilt: boolean;
  boardNames: BoardNamesOption;
  /** R9235000: every card in play draws its Default look, with no foil, finish or border. */
  boardDefaultLooks: boolean;
};

export const CARD_SETTINGS_KEY = "jackioh.cards.settings.v1";

export const CARD_SETTINGS_DEFAULTS: Readonly<CardSettings> = Object.freeze({
  hoverPreviews: true,
  animatedFoil: true,
  fullArt: true,
  opponentCosmetics: true,
  setWatermarks: true,
  rarityFoil: false,
  deviceTilt: false,
  boardNames: BOARD_NAMES_DEFAULT,
  boardDefaultLooks: false,
});

type CardSettingsField = {
  key: keyof CardSettings;
  section: "gameplay" | "visuals";
  label: string;
  description: string;
};

export const CARD_SETTINGS_FIELDS: readonly CardSettingsField[] = [
  {
    key: "hoverPreviews",
    section: "gameplay",
    label: "Hover previews",
    description: "Rest the pointer on a card to see it enlarged, with its keywords explained.",
  },
  {
    key: "rarityFoil",
    section: "visuals",
    label: "Rarity foil",
    description: "Mythic cards shine with a rainbow foil and edge. Off, the crest at the top marks Legendary and Mythic cards.",
  },
  {
    key: "animatedFoil",
    section: "visuals",
    label: "Animated foil",
    description: "Radiant cards and foils shimmer. Off shows the foil standing still.",
  },
  {
    key: "fullArt",
    section: "visuals",
    label: "Full-art cards",
    // R3343001: every Mythic's Default prints full art while it is on.
    description: "The heroes' cards and every Mythic show only their art and name; hover or tap one to read it. Off shows their text like any card.",
  },
  {
    key: "setWatermarks",
    section: "visuals",
    label: "Set watermarks",
    description: "Each card shows its set's symbol, faint, behind its text. Off prints the text on a plain box.",
  },
  {
    key: "opponentCosmetics",
    section: "visuals",
    label: "Show opponents' cosmetics",
    description: "Your opponents' cards and side wear what they equipped. Off shows them plain.",
  },
  {
    key: "boardNames",
    section: "visuals",
    label: "Names on the board",
    description: "Full-art and Legendary/Mythic cards hide their name and words in play; hover or press to read. Always shows every name; Never hides all names.",
  },
  {
    key: "boardDefaultLooks",
    section: "visuals",
    label: "Default looks on the board",
    description: "Every card in play shows its Default look, with no foil, finish or border. Your hand, previews and Collection keep the looks.",
  },
  {
    key: "deviceTilt",
    section: "visuals",
    label: "Tilt with my phone",
    description: "Cards tilt as you tilt your phone, in the card view. Your phone asks once to allow it. Off: drag the card instead.",
  },
];

/** R2718000, R2721000: card settings that stay on the device; the account's settings (R633, settings/groups.ts) never carry them. */
export const DEVICE_CARD_SETTINGS: readonly (keyof CardSettings)[] = ["setWatermarks", "rarityFoil", "deviceTilt"];

const SETTING_KEYS: readonly (keyof CardSettings)[] = [
  "hoverPreviews",
  "animatedFoil",
  "fullArt",
  "opponentCosmetics",
  "setWatermarks",
  "rarityFoil",
  "boardNames",
  "boardDefaultLooks",
  "deviceTilt",
];

/**
 * The value of a write that storage refused, and what storage held at that moment (`undefined`
 * when it could not be read at all). Storage wins again as soon as it holds something else.
 */
let fallback: { value: CardSettings; raw: string | null | undefined } | null = null;

const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of [...listeners]) listener();
}

function onStorage(event: StorageEvent): void {
  // A null key is another tab's `localStorage.clear()`; any other key is not ours.
  if (typeof event.key === "string" && event.key !== CARD_SETTINGS_KEY) return;
  // `getSnapshot` re-reads storage on notify, which also drops a refused-write
  // fallback once storage holds something else (readCardSettings).
  notify();
}

/** Parsed settings with every missing or mistyped key taken from the defaults. */
function parse(raw: string): CardSettings {
  return parseStoredJson(raw, pickSettings, () => CARD_SETTINGS_DEFAULTS);
}

function pickSettings(record: Record<string, unknown>): CardSettings {
  if (!isRecord(record)) return CARD_SETTINGS_DEFAULTS;
  const settings: CardSettings = { ...CARD_SETTINGS_DEFAULTS };
  for (const key of SETTING_KEYS) {
    const value = record[key];
    if (typeof value === "boolean") (settings as Record<string, unknown>)[key] = value;
  }
  if (isBoardNamesOption(record.boardNames)) {
    settings.boardNames = record.boardNames;
  }
  return settings;
}

export function readCardSettings(): CardSettings {
  const raw = getStoredRaw(CARD_SETTINGS_KEY);
  if (fallback !== null) {
    if (raw === undefined || raw === fallback.raw) return fallback.value;
    fallback = null;
  }
  if (raw === undefined || raw === null) return CARD_SETTINGS_DEFAULTS;
  return parse(raw);
}

export function writeCardSettings(patch: Partial<CardSettings>): CardSettings {
  const next: CardSettings = { ...readCardSettings() };
  for (const key of SETTING_KEYS) {
    const value = patch[key];
    if (typeof value === "boolean") (next as Record<string, unknown>)[key] = value;
  }
  if (isBoardNamesOption(patch.boardNames)) {
    next.boardNames = patch.boardNames;
  }
  fallback = setStored(CARD_SETTINGS_KEY, JSON.stringify(next)) ? null : { value: next, raw: getStoredRaw(CARD_SETTINGS_KEY) };
  notify();
  return next;
}

export function subscribeCardSettings(listener: () => void): () => void {
  listeners.add(listener);
  // The DOM keeps one listener however many subscribe; it goes when the last one leaves.
  window.addEventListener("storage", onStorage);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.removeEventListener("storage", onStorage);
  };
}

/**
 * R6984000: whether the device refused to keep the in-memory settings (`fallback` holds
 * them). Reading heals a fallback storage has since replaced, as `readCardSettings` does.
 */
export function isCardSettingsUnsaved(): boolean {
  readCardSettings();
  return fallback !== null;
}

/**
 * R6984000: keeps the refused value again, never a reset to defaults; true when storage kept
 * it, so a refused write's Try again clears the notice, and false with storage still refusing.
 */
export function retryCardSettingsPersist(): boolean {
  if (!isCardSettingsUnsaved() || fallback === null) return true;
  const kept = setStored(CARD_SETTINGS_KEY, JSON.stringify(fallback.value));
  if (kept) fallback = null;
  notify();
  return kept;
}

/** R6984000: re-renders when the kept/refused state changes. */
export function useCardSettingsUnsaved(): boolean {
  return useSyncExternalStore(subscribeCardSettings, isCardSettingsUnsaved, isCardSettingsUnsaved);
}

/** The last snapshot handed to React: unchanged values keep the same object, as useSyncExternalStore needs. */
let snapshot: CardSettings = CARD_SETTINGS_DEFAULTS;

function getSnapshot(): CardSettings {
  const next = readCardSettings();
  if (SETTING_KEYS.some((key) => next[key] !== snapshot[key])) {
    snapshot = next;
  }
  return snapshot;
}

export function useCardSettings(): CardSettings {
  return useSyncExternalStore(subscribeCardSettings, getSnapshot);
}
