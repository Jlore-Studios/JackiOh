// #9230, R9230000: what the home page says the game is, the one source of the static page's words and links
// (`apps/web/static-pages.ts`, `index.html`'s description). The client draws none of it (R9367000), so it
// calls no `t()`: the build passes `say`, which words the Chinese twin of `/` (R9232000). No React, no DOM, no
// CSS, and relative imports: the Vite config loads this and cannot resolve `@jackioh/*`.

import { paths } from "../net/navigate.ts";
import { fillWords, type Say } from "./say.ts";
import { DECK_SIZE, HERO_HEALTH, MAX_MANA, SHIPPED_SETS } from "../wire/engineConfig.ts";

export type LandingAbout = {
  /** The home page's description, its meta description too (`index.html`, `PUBLIC_PAGES`). */
  readonly description: string;
  readonly sections: readonly { readonly heading: string; readonly paragraphs: readonly string[] }[];
  /** R9506000: the way straight into a game against the AI, a link and the line after it. */
  readonly practice: { readonly path: string; readonly label: string; readonly note: string };
  readonly links: readonly { readonly path: string; readonly label: string }[];
};

export function landingDescription(): string {
  return "JackiOh is a 1v1 card game where you summon Units into lanes and set Traps face down. Play the AI in your browser with no account, or play friends online with an invite code.";
}

export function landingAbout(say: Say = fillWords): LandingAbout {
  return {
    description: say(landingDescription()),
    sections: [
      {
        heading: say("How it plays"),
        paragraphs: [
          say(
            "Each player brings a {deck}-card deck and a hero with {health} Health. Mana grows each turn, up to {mana}, and pays for Units that fight in shared lanes, Spells, and Traps set face down in the backrow, hidden from the opponent until they spring. Every card also has a Radiant face.",
            { deck: DECK_SIZE, health: HERO_HEALTH, mana: MAX_MANA },
          ),
          say("The cards come in {count} sets: {sets}.", {
            count: SHIPPED_SETS.length,
            sets: SHIPPED_SETS.map((set) => say(set)).join(say(", ")),
          }),
        ],
      },
      {
        heading: say("Ways to play"),
        paragraphs: [
          say(
            "Play the AI in your browser with no account, at the difficulty you choose, or learn the game in the tutorial. Create an account and redeem an invite code to build decks and play friends online. Look up any card in the almanac, and read what each patch changed in the patch notes.",
          ),
        ],
      },
    ],
    practice: {
      path: paths.practice,
      label: say("Play against the AI"),
      note: say("No account needed. Pick a difficulty and play."),
    },
    links: [
      { path: paths.practice, label: say("Practice") },
      { path: paths.tutorial, label: say("Tutorial") },
      { path: paths.almanac, label: say("Almanac") },
      { path: paths.patchNotes, label: say("Patch notes") },
    ],
  };
}
