// R10929000: the class of each card a deck may hold, one of eight or Neutral, and the mark each class wears. A token,
// a card only a rule makes and a mode's own card have none. Presentation only: no rule reads a class (CLAUDE.md rule 7).
// The class is looked up by id and is on no definition, so a past version, a fusion (`identityOf`) and a replay's older
// catalog all read today's.

import classesJson from "../../../../crates/cards/classes.json";
import { identityOf } from "./fused.ts";
import { glyphUri } from "./setMark.ts";

/** Every class in the order the chips and the deck's counts show them, Neutral last. Each is a `t()` key. */
export const CARD_CLASSES = [
  "Engineer",
  "Beastmaster",
  "Scholar",
  "Warlord",
  "Occultist",
  "Cleric",
  "Hustler",
  "Trickster",
  "Neutral",
] as const;

export type CardClass = (typeof CARD_CLASSES)[number];

/** `cardClass.test.tsx` holds every value to `CARD_CLASSES`. */
const CLASSES = classesJson as Readonly<Record<string, CardClass>>;

/** The class of the card `id` is; null for a card that has none. */
export function classOf(id: string): CardClass | null {
  const card = identityOf(id);
  return Object.hasOwn(CLASSES, card) ? (CLASSES[card] ?? null) : null;
}

const INK = "#14161c";

const outlined = (body: string, fill: string): string =>
  `<g fill='${fill}' stroke='${INK}' stroke-width='1.3' stroke-linejoin='round'>${body}</g>`;

const TEETH = [0, 45, 90, 135, 180, 225, 270, 315]
  .map((turn) => `<rect x='9.8' y='1.4' width='4.4' height='5' rx='0.8' transform='rotate(${String(turn)} 12 12)'/>`)
  .join("");

/** Each class's glyph, a shape of its own, so no two differ by color alone. */
const GLYPHS: Readonly<Record<CardClass, string>> = {
  // A gear.
  Engineer: outlined(`${TEETH}<circle cx='12' cy='12' r='7'/>`, "#d0874f") + `<circle cx='12' cy='12' r='2.9' fill='${INK}'/>`,
  // A paw print.
  Beastmaster: outlined(
    `<ellipse cx='4.6' cy='10.4' rx='2.2' ry='2.9'/><ellipse cx='9.2' cy='5.4' rx='2.2' ry='3'/>` +
      `<ellipse cx='14.8' cy='5.4' rx='2.2' ry='3'/><ellipse cx='19.4' cy='10.4' rx='2.2' ry='2.9'/>` +
      `<path d='M12 10.6C15 10.6 18 15 18 18C18 20.4 16 21.4 14.4 20.8Q12 20 9.6 20.8C8 21.4 6 20.4 6 18C6 15 9 10.6 12 10.6Z'/>`,
    "#4ec98a",
  ),
  // An open book.
  Scholar:
    outlined("<path d='M12 6.2C9.4 4 5.6 3.6 1.8 4.2V18.6C5.6 18 9.4 18.4 12 20.6C14.6 18.4 18.4 18 22.2 18.6V4.2C18.4 3.6 14.6 4 12 6.2Z'/>", "#8fb3d4") +
    `<path d='M12 6.2V20.6M4.6 8.4Q7.4 8.2 9.6 9.4M4.6 12.2Q7.4 12 9.6 13.2M19.4 8.4Q16.6 8.2 14.4 9.4M19.4 12.2Q16.6 12 14.4 13.2' fill='none' stroke='${INK}' stroke-width='1.2' stroke-linecap='round'/>`,
  // A sword, point up.
  Warlord: outlined("<path d='M12 1.2L14.6 4.4V14.4H18.6V17.2H13.6V20H14.6V22.8H9.4V20H10.4V17.2H5.4V14.4H9.4V4.4Z'/>", "#e8664f"),
  // A skull.
  Occultist:
    outlined("<path d='M12 1.8C6.4 1.8 2.8 5.6 2.8 10.4C2.8 13.6 4.4 15.8 6.8 17V21.8H17.2V17C19.6 15.8 21.2 13.6 21.2 10.4C21.2 5.6 17.6 1.8 12 1.8Z'/>", "#c3afd6") +
    `<circle cx='8.2' cy='11' r='2.3' fill='${INK}'/><circle cx='15.8' cy='11' r='2.3' fill='${INK}'/><path d='M12 13.4L13.4 16H10.6ZM10.2 18.4V21.4M13.8 18.4V21.4' fill='${INK}' stroke='${INK}' stroke-width='1.1'/>`,
  // A broad cross.
  Cleric: outlined("<path d='M8.4 1.8H15.6V8.4H22.2V15.6H15.6V22.2H8.4V15.6H1.8V8.4H8.4Z'/>", "#f3c969"),
  // A die showing five.
  Hustler:
    outlined("<rect x='3' y='3' width='18' height='18' rx='3.6'/>", "#efe0bf") +
    `<g fill='${INK}'><circle cx='8' cy='8' r='1.8'/><circle cx='16' cy='8' r='1.8'/><circle cx='12' cy='12' r='1.8'/><circle cx='8' cy='16' r='1.8'/><circle cx='16' cy='16' r='1.8'/></g>`,
  // A masquerade mask.
  Trickster:
    outlined("<path d='M1.4 6.4C5 5.2 8.6 5.6 12 7.6C15.4 5.6 19 5.2 22.6 6.4C22.8 12.6 20.6 17.6 16.4 17.6C14 17.6 13 15 12 15C11 15 10 17.6 7.6 17.6C3.4 17.6 1.2 12.6 1.4 6.4Z'/>", "#3fb6a8") +
    `<path d='M4.8 10.6Q7.6 8.8 10 11.6Q7.4 13.8 4.8 10.6ZM19.2 10.6Q16.4 8.8 14 11.6Q16.6 13.8 19.2 10.6Z' fill='${INK}'/>`,
  // An open ring.
  Neutral:
    `<circle cx='12' cy='12' r='7.6' fill='none' stroke='${INK}' stroke-width='6'/>` +
    "<circle cx='12' cy='12' r='7.6' fill='none' stroke='#9aa1b8' stroke-width='3.6'/>",
};

const SRC: ReadonlyMap<CardClass, string> = new Map(CARD_CLASSES.map((cardClass) => [cardClass, glyphUri(GLYPHS[cardClass])]));

/** A class's glyph, as a `data:image/svg+xml` URI. */
export function classMarkSrc(cardClass: CardClass): string {
  return SRC.get(cardClass) ?? "";
}
