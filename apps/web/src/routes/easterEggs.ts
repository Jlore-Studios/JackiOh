// R8656000: the game's easter eggs as a dev account's Almanac lists them (`EasterEggs.tsx`): every card only a rule
// makes (`RULE_MADE_DEF_IDS`) and each rare roll that puts an unusual card in play (#8190). The engine decides each
// (CLAUDE.md rule 7); this table only names them. Every card and every chance is the engine's constant, read from
// `@jackioh/engine/config` (rule 9), and the words are the dictionary's (`zh-CN.json`).

import {
  ANCIENT_FLEET_MAP_DEF_ID,
  COSMIC_JADE_DEF_ID,
  COSMIC_JADE_ODDS_DENOMINATOR,
  DORMANT_STARSHIP_DEF_ID,
  DRONE_CORE_XXX_DEF_ID,
  DRONE_CORE_XXX_ODDS_DENOMINATOR,
  EDGE_OF_THE_UNIVERSE_DEF_ID,
  FELINOR_COMPANION_ODDS_DENOMINATOR,
  FELINOR_COMPANION_RARE_DEF_IDS,
  GIGA_RUSH_ODDS_DENOMINATOR,
  GLITCH_DEF_ID,
  GLITCH_ODDS_DENOMINATOR,
  GLITCH_ODDS_PER_SYSTEM_PLAY,
  MARKET_GLITCH_ODDS_DENOMINATOR,
  RUSH_TOKEN_DEF_ID,
  STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR,
  WARDRUM_ESCAPE_ODDS_DENOMINATOR,
  WARHERO_TAG_DEF_ID,
  WARHERO_TAG_ODDS_DENOMINATOR,
} from "@jackioh/engine/config";

import { t } from "../i18n/i18n.ts";

/** A chance as the engine rolls it: `chances` in `outOf`. */
export type EggOdds = { readonly chances: number; readonly outOf: number };

/** One easter egg: its own key, the cards it brings, how it comes into play (in the reader's words), its chance (none for a card a rule always makes) and the rulings that make it. */
export type EasterEgg = {
  readonly key: string;
  readonly defIds: readonly string[];
  readonly how: () => string;
  readonly odds: EggOdds | null;
  readonly rulings: readonly string[];
};

const [GIGA_FELINOR_DEF_ID = "", FELINOR_TOKEN_DEF_ID = ""] = FELINOR_COMPANION_RARE_DEF_IDS;

/** R8656000: the list, rule-made cards first, then the rare rolls, each in its ruling's order. */
export const EASTER_EGGS: readonly EasterEgg[] = [
  {
    key: "glitch",
    defIds: [GLITCH_DEF_ID],
    how: () => t("Each play of a \"… in the System\" card raises the chance that a card generated into a hand or a deck is Glitch instead; this is the chance per play."),
    odds: { chances: GLITCH_ODDS_PER_SYSTEM_PLAY, outOf: GLITCH_ODDS_DENOMINATOR },
    rulings: ["R673", "R674"],
  },
  {
    key: "dormant-starship",
    defIds: [DORMANT_STARSHIP_DEF_ID],
    how: () => t("Only a Starship Piece's death summons it: it is in no pool and no deck."),
    odds: null,
    rulings: ["R1857001", "R1852000"],
  },
  {
    key: "cosmic-jade",
    defIds: [COSMIC_JADE_DEF_ID],
    how: () => t("An Auspicious Rock adds Cosmic Jade in its place."),
    odds: { chances: 1, outOf: COSMIC_JADE_ODDS_DENOMINATOR },
    rulings: ["R8190006", "R8190008"],
  },
  {
    key: "warhero-token-tag",
    defIds: [WARHERO_TAG_DEF_ID],
    how: () => t("A Warhero Token added to a hand is a Warhero Token Tag instead."),
    odds: { chances: 1, outOf: WARHERO_TAG_ODDS_DENOMINATOR },
    rulings: ["R8190005", "R8190008"],
  },
  {
    key: "drone-core-xxx",
    defIds: [DRONE_CORE_XXX_DEF_ID],
    how: () => t("A card that adds a Drone Core adds Drone Core XXX in its place."),
    odds: { chances: 1, outOf: DRONE_CORE_XXX_ODDS_DENOMINATOR },
    rulings: ["R8566018", "R8566019"],
  },
  {
    key: "ancient-fleet-map",
    defIds: [ANCIENT_FLEET_MAP_DEF_ID],
    how: () => t("Each node dealt before the edge of an Alteran Reach map is the Map to the Ancient Fleet in its place."),
    odds: { chances: 1, outOf: STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR },
    rulings: ["R8566017", "R8566018"],
  },
  {
    key: "felinor-companion",
    defIds: [GIGA_FELINOR_DEF_ID, FELINOR_TOKEN_DEF_ID],
    how: () => t("Felinor Companion summons GIGA Felinor, or a Felinor Token, in place of its pick: this is the chance of each."),
    odds: { chances: 1, outOf: FELINOR_COMPANION_ODDS_DENOMINATOR },
    rulings: ["R8190001"],
  },
  {
    key: "wardrum-escape",
    defIds: [EDGE_OF_THE_UNIVERSE_DEF_ID],
    how: () => t("Wardrum Blob casts Edge of the Universe."),
    odds: { chances: 1, outOf: WARDRUM_ESCAPE_ODDS_DENOMINATOR },
    rulings: ["R8190002"],
  },
  {
    key: "giga-rush",
    defIds: [RUSH_TOKEN_DEF_ID],
    how: () => t("A Rush Token is summoned GIGA, while a four-zone space is open for it."),
    odds: { chances: 1, outOf: GIGA_RUSH_ODDS_DENOMINATOR },
    rulings: ["R8190003"],
  },
  {
    key: "market-glitch",
    defIds: [GLITCH_DEF_ID],
    how: () => t("A Marketplace offering shows a free Glitch over every lot until one is bought or the next roll."),
    odds: { chances: 1, outOf: MARKET_GLITCH_ODDS_DENOMINATOR },
    rulings: ["R8190004"],
  },
];
