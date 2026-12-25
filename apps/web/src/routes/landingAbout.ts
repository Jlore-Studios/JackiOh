// #9230, R9230000: what the home page says the game is, the one source of the static page (`apps/web/static-pages.ts`) and of a signed-out
// visitor's About section (`routes/landing.tsx`), so the two cannot drift. No React, no DOM, no CSS, and relative imports: the Vite config
// loads this and cannot resolve `@jackioh/*`. Every sentence goes through `t()` inside a function, so it is worded when drawn and a
// language switch rewords it (R711000).

import { t } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { DECK_SIZE, HERO_HEALTH, MAX_MANA, SHIPPED_SETS } from "../wire/engineConfig.ts";

export type LandingAbout = {
  /** The home page's description, its meta description too (`index.html`, `PUBLIC_PAGES`). */
  readonly description: string;
  readonly sections: readonly { readonly heading: string; readonly paragraphs: readonly string[] }[];
  readonly links: readonly { readonly path: string; readonly label: string }[];
};

export function landingDescription(): string {
  return t(
    "JackiOh is a 1v1 card game where you summon Units into lanes and set Traps face down. Play the AI in your browser with no account, or play friends online with an invite code.",
  );
}

export function landingAbout(): LandingAbout {
  return {
    description: landingDescription(),
    sections: [
      {
        heading: t("How it plays"),
        paragraphs: [
          t(
            "Each player brings a {deck}-card deck and a hero with {health} Health. Mana grows each turn, up to {mana}, and pays for Units that fight in shared lanes, Spells, and Traps set face down in the backrow, hidden from the opponent until they spring. Every card also has a Radiant face.",
            { deck: DECK_SIZE, health: HERO_HEALTH, mana: MAX_MANA },
          ),
          t("The cards come in {count} sets: {sets}.", {
            count: SHIPPED_SETS.length,
            sets: SHIPPED_SETS.map((set) => t(set)).join(t(", ")),
          }),
        ],
      },
      {
        heading: t("Ways to play"),
        paragraphs: [
          t(
            "Play the AI in your browser with no account, at the difficulty you choose, or learn the game in the tutorial. Create an account and redeem an invite code to build decks and play friends online. Look up any card in the almanac, and read what each patch changed in the patch notes.",
          ),
        ],
      },
    ],
    links: [
      { path: paths.practice, label: t("Practice") },
      { path: paths.tutorial, label: t("Tutorial") },
      { path: paths.almanac, label: t("Almanac") },
      { path: paths.patchNotes, label: t("Patch notes") },
    ],
  };
}
