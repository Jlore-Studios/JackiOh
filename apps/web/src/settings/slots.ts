// Feature-owned settings, each store mounted in its section (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S8).
// Hover and motion keep their panel-level switches.

import { createElement, type ReactNode } from "react";

import AudioControls from "../audio/AudioControls.tsx";
import { DEFAULT_AUDIO_SETTINGS, writeAudioSettings } from "../audio/settings.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import { writeEmoteSlots } from "../emotes/picked.ts";
import { DEFAULT_FX_SETTINGS, setFxSettings } from "../fx/settings.ts";
import { DEFAULT_HAPTICS_SETTINGS, writeHapticsSettings } from "../haptics/settings.ts";
import { resetLocale } from "../i18n/i18n.ts";
import {
  AnimatedFoilSwitch,
  DeviceTiltSwitch,
  BoardDefaultLooksSwitch,
  BoardNamesSelect,
  FullArtSwitch,
  FxControls,
  LanguageSelect,
  OpponentCosmeticsSwitch,
  RarityFoilSwitch,
  SetWatermarksSwitch,
  VibrationSwitch,
} from "./controls.tsx";
import { EmotesSection } from "./EmotesSection.tsx";

export type SettingsSectionId = "gameplay" | "visuals" | "audio" | "emotes";

export type SettingsSlot = {
  section: SettingsSectionId;
  /** Unique: the React key and the wrapper's `data-settings-slot`. */
  id: string;
  /** `active`: its tab is the open one. */
  render: (active: boolean) => ReactNode;
  reset?: () => void;
};

/** Settings slots (R669). */
export const SETTINGS_SLOTS: readonly SettingsSlot[] = [
  {
    section: "gameplay",
    id: "haptics",
    render: () => createElement(VibrationSwitch),
    reset: () => {
      writeHapticsSettings({ ...DEFAULT_HAPTICS_SETTINGS });
    },
  },
  {
    section: "visuals",
    id: "fx",
    render: () => createElement(FxControls),
    reset: () => {
      setFxSettings({ ...DEFAULT_FX_SETTINGS });
    },
  },
  {
    section: "visuals",
    id: "card-rarity-foil",
    render: () => createElement(RarityFoilSwitch),
    reset: () => {
      writeCardSettings({ rarityFoil: CARD_SETTINGS_DEFAULTS.rarityFoil });
    },
  },
  {
    section: "visuals",
    id: "card-foil",
    render: () => createElement(AnimatedFoilSwitch),
    reset: () => {
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
    },
  },
  {
    section: "visuals",
    id: "card-full-art",
    render: () => createElement(FullArtSwitch),
    reset: () => {
      writeCardSettings({ fullArt: CARD_SETTINGS_DEFAULTS.fullArt });
    },
  },
  {
    section: "visuals",
    id: "card-set-watermarks",
    render: () => createElement(SetWatermarksSwitch),
    reset: () => {
      writeCardSettings({ setWatermarks: CARD_SETTINGS_DEFAULTS.setWatermarks });
    },
  },
  {
    section: "visuals",
    id: "card-opponent-cosmetics",
    render: () => createElement(OpponentCosmeticsSwitch),
    reset: () => {
      writeCardSettings({ opponentCosmetics: CARD_SETTINGS_DEFAULTS.opponentCosmetics });
    },
  },
  {
    section: "visuals",
    id: "card-board-names",
    render: () => createElement(BoardNamesSelect),
    reset: () => {
      writeCardSettings({ boardNames: CARD_SETTINGS_DEFAULTS.boardNames });
    },
  },
  {
    section: "visuals",
    id: "card-board-default-looks",
    render: () => createElement(BoardDefaultLooksSwitch),
    reset: () => {
      writeCardSettings({ boardDefaultLooks: CARD_SETTINGS_DEFAULTS.boardDefaultLooks });
    },
  },
  {
    section: "visuals",
    id: "card-device-tilt",
    render: () => createElement(DeviceTiltSwitch),
    reset: () => {
      writeCardSettings({ deviceTilt: CARD_SETTINGS_DEFAULTS.deviceTilt });
    },
  },
  {
    section: "audio",
    id: "audio",
    render: () => createElement(AudioControls, { className: "settings-audio" }),
    reset: () => {
      writeAudioSettings({ ...DEFAULT_AUDIO_SETTINGS });
    },
  },
  {
    section: "gameplay",
    id: "language",
    render: () => createElement(LanguageSelect),
    reset: () => {
      void resetLocale();
    },
  },
  // R10041001: a reset is the pick given back, a hand dealt each game.
  {
    section: "emotes",
    id: "emotes",
    render: (active) => createElement(EmotesSection, { active }),
    reset: () => {
      writeEmoteSlots({});
    },
  },
];
