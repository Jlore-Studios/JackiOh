// #9230, R9230000: what the home page says the game is, the one source of the static page's words and links
// (`apps/web/static-pages.ts`, `index.html`'s description). The client draws none of it (R9367000), so it is
// plain English with no `t()`. No React, no DOM, no CSS, and relative imports: the Vite config loads this and
// cannot resolve `@jackioh/*`.

import { paths } from "../net/navigate.ts";
import { DECK_SIZE, HERO_HEALTH, MAX_MANA, SHIPPED_SETS } from "../wire/engineConfig.ts";

export type LandingAbout = {
  /** The home page's description, its meta description too (`index.html`, `PUBLIC_PAGES`). */
  readonly description: string;
  readonly sections: readonly { readonly heading: string; readonly paragraphs: readonly string[] }[];
  readonly links: readonly { readonly path: string; readonly label: string }[];
};

export function landingDescription(): string {
  return "JackiOh is a 1v1 card game where you summon Units into lanes and set Traps face down. Play the AI in your browser with no account, or play friends online with an invite code.";
}

export function landingAbout(): LandingAbout {
  return {
    description: landingDescription(),
    sections: [
      {
        heading: "How it plays",
        paragraphs: [
          `Each player brings a ${String(DECK_SIZE)}-card deck and a hero with ${String(HERO_HEALTH)} Health. Mana grows each turn, up to ${String(MAX_MANA)}, and pays for Units that fight in shared lanes, Spells, and Traps set face down in the backrow, hidden from the opponent until they spring. Every card also has a Radiant face.`,
          `The cards come in ${String(SHIPPED_SETS.length)} sets: ${SHIPPED_SETS.join(", ")}.`,
        ],
      },
      {
        heading: "Ways to play",
        paragraphs: [
          "Play the AI in your browser with no account, at the difficulty you choose, or learn the game in the tutorial. Create an account and redeem an invite code to build decks and play friends online. Look up any card in the almanac, and read what each patch changed in the patch notes.",
        ],
      },
    ],
    links: [
      { path: paths.practice, label: "Practice" },
      { path: paths.tutorial, label: "Tutorial" },
      { path: paths.almanac, label: "Almanac" },
      { path: paths.patchNotes, label: "Patch notes" },
    ],
  };
}
