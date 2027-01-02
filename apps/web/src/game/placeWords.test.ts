import { readFileSync } from "node:fs";
import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { describe, expect, it } from "vitest";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { files } from "../test/sourceFiles.ts";
import {
  backrowPlace,
  exilePlace,
  graveyardPlace,
  handPlace,
  heroPlace,
  lanePlace,
  rowGroup,
  unitPlace,
  zonePlace,
} from "./placeWords.ts";

describe("place words (#8028)", () => {
  it("names a unit place with side and lane", () => {
    expect(unitPlace("you", 1)).toBe("Your Unit, lane 1");
    expect(unitPlace("opponent", 3)).toBe("Enemy Unit, lane 3");
    expect(backrowPlace("you", 2)).toBe("Your backrow, lane 2");
    expect(backrowPlace("opponent", 4)).toBe("Enemy backrow, lane 4");
  });

  it("names a zone with side, row and lane", () => {
    expect(zonePlace("you", "units", 1)).toBe("Your Units, lane 1");
    expect(zonePlace("opponent", "units", 3)).toBe("Enemy Units, lane 3");
    expect(zonePlace("you", "backrow", 2)).toBe("Your backrow, lane 2");
    expect(zonePlace("opponent", "backrow", 5)).toBe("Enemy backrow, lane 5");
    expect(rowGroup("you", "units")).toBe("Your Units");
    expect(rowGroup("opponent", "units")).toBe("Enemy Units");
    expect(rowGroup("you", "backrow")).toBe("Your backrow");
    expect(rowGroup("opponent", "backrow")).toBe("Enemy backrow");
    expect(lanePlace(3)).toBe("Lane 3");
  });

  it("names piles, hand and hero with one side word", () => {
    expect(handPlace("you")).toBe("Your hand");
    expect(handPlace("opponent")).toBe("Enemy hand");
    expect(graveyardPlace("you")).toBe("Your graveyard");
    expect(graveyardPlace("opponent")).toBe("Enemy graveyard");
    expect(exilePlace("you")).toBe("Your exile");
    expect(exilePlace("opponent")).toBe("Enemy exile");
    expect(heroPlace("you")).toBe("Your hero");
    expect(heroPlace("opponent")).toBe("Enemy hero");
  });

  it("reads the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(unitPlace("you", 1)).toBe(`Your Unit, lane ${arabicDigits(1)}`);
      expect(zonePlace("opponent", "units", 12)).toBe(`Enemy Units, lane ${arabicDigits(12)}`);
      expect(backrowPlace("you", 2)).toBe(`Your backrow, lane ${arabicDigits(2)}`);
      expect(lanePlace(3)).toBe(`Lane ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });
});

// The hold on the rule above: a hand-rolled lane, pile, hand or hero wording outside `placeWords.ts`
// fails until it moves onto the helper or earns a line in ALLOW. The sources are parsed with the
// TypeScript compiler, as `touchTitles.test.ts` parses, once for both scans, and a file that holds no
// `t(` or no place word is never parsed.

const SRC = dirname(dirname(fileURLToPath(import.meta.url)));

/** A place-worded `t()` literal the helper does not own, and why it is not a place label. */
type Allowed = { file: string; text: string; why: string };

const ALLOW: readonly Allowed[] = [
  { file: "jlards/Door.tsx", text: "You both start with the same small deck and buy the rest from a shared shop as you play. First to {goal} Valor wins, or bring the enemy hero down.", why: "the mode's rules, said whole on its door and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "Reach {goal} Valor, or bring the enemy hero down to 0 Health.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "Each hero starts with {health} Health.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "When your deck runs out, your graveyard is shuffled into a new one. A card you buy or play comes back that way, again and again.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "Units, Spells, Traps and attacks work as in a normal game. In your turn you can also buy from the shop.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "Units, Spells and attacks work as in a normal game. In your turn you can also buy from the shop.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "When you end your turn, the rest of your hand goes to your graveyard and you draw {hand} new cards. Mana you didn't spend is lost.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "A card costs its mana cost and a Buy. You can buy {buys} card each turn, and some cards give you more Buys. What you buy goes to your graveyard, so you draw it later.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/HowToPlay.tsx", text: "The shop's {piles} Prophet piles are paid with Prophet alone: no mana, no Buy. The card goes straight to your hand.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "jlards/JlardsSetup.tsx", text: "You both start with the same small deck and buy the rest from a shared shop as you play. First to {goal} Valor wins, or bring the enemy hero down.", why: "the mode's rules, said whole before a game and never picked on the board" },
  { file: "puzzles/GoalPlacard.tsx", text: "Enemy Units left", why: "a count under a puzzle's goal, never picked on the board" },
  { file: "puzzles/words.ts", text: "Defeat the enemy hero", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "puzzles/words.ts", text: "Submit with your Units matching the enemy's, lane by lane.", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "puzzles/words.ts", text: "Submit with your hero at {health} Health or more.", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "puzzles/words.ts", text: "Win the fight with {units} or more Units left", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "puzzles/words.ts", text: "Win, tie, or lose with your hero still above 0 Health.", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "puzzles/words.ts", text: "If your hero dies, you lose.", why: "a puzzle's rule, said whole beside its goal and never picked on the board" },
  { file: "puzzles/PuzzleScreen.tsx", text: "Your hero died, so the try ended there. Try another line of play.", why: "the result dialog's line, not a place label" },
  { file: "puzzles/words.ts", text: "It plays no cards: its Units attack in turn, from lane 1 to lane 5, at your hero unless Taunt stops them.", why: "a puzzle's goal, said whole once and never picked on the board" },
  { file: "game/StarscapeMap.tsx", text: "Asteroids: add {amount} random Stinkyscape Resource to your hand", why: "a starscape node's reward words, the card's own text (R8566017)" },
  { file: "game/StarscapeMap.tsx", text: "Jade Comet: add an Auspicious Rock to your hand", why: "a starscape node's reward words, the card's own text (R8566017)" },
  { file: "game/StarscapeMap.tsx", text: "Spice Crate: add a Spice that costs (0) to your hand", why: "a starscape node's reward words, the card's own text (R8566017)" },
  { file: "game/StarscapeMap.tsx", text: "The Ancient Fleet: add a Map to the Ancient Fleet to your hand", why: "a starscape node's reward words, the card's own text (R8566017)" },
  { file: "routes/easterEggs.ts", text: "Each play of a “… in the System” card raises the chance that a card generated into a hand or a deck is Glitch instead; this is the chance per play.", why: "an easter egg's rule, as its ruling words it, in a dev account's Almanac (R8656000)" },
  { file: "routes/easterEggs.ts", text: "A Warhero Token added to a hand is a Warhero Token Tag instead.", why: "an easter egg's rule, as its ruling words it, in a dev account's Almanac (R8656000)" },
  { file: "assault/fight/UpgradeTray.tsx", text: "More cards in its opening hand.", why: "an upgrade's description, not a place the player picks" },
  { file: "assault/fight/UpgradeTray.tsx", text: "More Health on its hero.", why: "an upgrade's description, not a place the player picks" },
  { file: "assault/fight/UpgradeTray.tsx", text: "Its hero starts with Armor.", why: "an upgrade's description, not a place the player picks" },
  { file: "auth/TwoStepSettings.tsx", text: "Scan this code with an authenticator app (such as Google Authenticator, 1Password or Authy), or type the key into it by hand. Then type the {count}-digit code it shows.", why: "'by hand' is the idiom for typing, not the hand zone" },
  { file: "game/Hero.tsx", text: "Emotes for {name}, your hero; hold, or Shift+F10, to inspect", why: "the emote menu's own label, naming whose emotes they are" },
  { file: "game/Hero.tsx", text: "Mute emotes for {name}, the opponent's hero; hold, or Shift+F10, to inspect", why: "the mute menu's own label, naming whose emotes they are" },
  { file: "emotes/Portrait.tsx", text: "Hero armor", why: "the badge's title naming what its number counts" },
  { file: "emotes/PortraitPicker.tsx", text: "Hero portrait: {name}", why: "the portrait picker's own label, not a board place" },
  { file: "emotes/PortraitPicker.tsx", text: "Choose a hero portrait", why: "the portrait picker's dialog, not a board place" },
  { file: "emotes/PortraitPicker.tsx", text: "No hero picked ({name})", why: "the portrait picker's choice of none, not a board place" },
  { file: "collection/FaceTiles.tsx", text: "A hero you own can be your picture too.", why: "a collected hero as a profile picture, not a board place" },
  { file: "collection/Wardrobe.tsx", text: "Hero", why: "the wardrobe's tab of collected heroes, not a board place" },
  { file: "collection/Wardrobe.tsx", text: "Your favorite hero plays every deck with no hero picked. Star several to bring a random one of them to each game against other players.", why: "the Hero tab's explanation of a collected hero, not a board place" },
  { file: "game/Board.tsx", text: "Graveyard", why: "the pile's short name printed beside its count; its title reads the helper's words" },
  { file: "game/Board.tsx", text: "Exile", why: "the pile's short name printed beside its count; its title reads the helper's words" },
  { file: "game/Hand.tsx", text: "Hand", why: "the pile's short name printed beside its count; its label reads the helper's words" },
  { file: "game/Hand.tsx", text: "Hand size {cap} for the rest of the game", why: "the hand-size cap's words, not a place label" },
  { file: "battlegrounds/FindPick.tsx", text: "Pick a card for your hand", why: "the find's title: what the pick does, not a place the player picks" },
  { file: "battlegrounds/HeroPick.tsx", text: "Pick your hero", why: "the hero pick's title: a hero to play, not the board's" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Most Units cost {price} gold and sell for {sale}. A refresh costs {refresh} and shows you new cards. Freeze is free and keeps the shop for the next round.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Play the Radiant copy to pick 1 of {options} Units from the tier above yours.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "The backrow", why: "How to play's heading for the backrow's rules, not a place label" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Each shop has Units, one Tavern Spell and one backrow card, of your tavern's tier or lower. A Tavern Spell you've bought is free to cast.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Traps, Field Spells and Field Traps go behind your Units. At the start you can use {open} of the {slots} slots, and more as your tavern's tier goes up.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "A Unit with Flexible or Flying can also stand and fight in the backrow, where {units} Units fit at most.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "You start with {health} Health and your hero's Armor. Damage takes the Armor first.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Each hero has a power. Some work by themselves. The others you use in the shop, once a round unless the power says otherwise.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "The loser of a fight takes damage: the winner's tavern tier, plus the tier of each of their Units still standing. A tie hurts nobody.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/HowToPlay.tsx", text: "Your Units are back for the next round, whatever happened in the fight.", why: "How to play's rule, said whole once and never picked on the board" },
  { file: "battlegrounds/OwnHero.tsx", text: "Your {tribe} Units have +{attack}/+{health}.", why: "what lasts all game: Units is the card type, not the row" },
  { file: "battlegrounds/shop/hints.ts", text: "{name}: tap another lane to move it.", why: "the shop hint's verb, with no lane number in it" },
  { file: "battlegrounds/shop/hints.ts", text: "{name}: tap a lane to play it.", why: "the shop hint's verb, with no lane number in it" },
  { file: "battlegrounds/shop/hints.ts", text: "{name}: tap a lane or a backrow lane to play it.", why: "the shop hint's verb, with no lane number in it" },
  { file: "battlegrounds/shop/hints.ts", text: "{name}: tap a lane to play it, or a Unit to Equip it to.", why: "the shop hint's verb, with no lane number in it" },
  { file: "battlegrounds/shop/hints.ts", text: "{name}: tap a backrow lane to set it.", why: "the shop hint's verb, with no lane number in it" },
  { file: "battlegrounds/shop/HeroSeat.tsx", text: "Your hero", why: "the button that opens the hero's power and augments, not a place the player picks" },
  { file: "battlegrounds/shop/HandRow.tsx", text: "Your hand is empty.", why: "the empty hand's words, not a place label" },
  { file: "battlegrounds/WatchedShop.tsx", text: "{name}'s hand is empty.", why: "the watched empty hand's heard line, naming whose hand it is beside the outline" },
  { file: "battlegrounds/statsRows.ts", text: "Backrow", why: "the statistics' and the Almanac's tab of backrow cards, a card's kind and not a place label" },
  { file: "battlegrounds/statsRows.ts", text: "Units", why: "the statistics' and the Almanac's tab of Units, the card type and not the row" },
  { file: "battlegrounds/terms.ts", text: "Only Units with Flying or Ranged can attack it, until nothing else is left to attack. It can also stand in your backrow", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "It can also stand in your backrow, where {units} Units fit at most", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Its attack also hits the Units adjacent to its target", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Pick 1 of {options} for your hand. None is above your tavern's tier, unless the card says so", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "A keyword Units fight with: {keywords}", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "When you play this from your hand. Never in a fight", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Takes up its lane but stays out of fights until its rounds are over", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Play it onto one of your Units to join it for good, or onto an empty lane as a Unit of its own", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "A Unit under another in its lane stays out of the fight until the one over it is gone", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Goes face down in your backrow for your next fight, even if nothing sets it off", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Goes in your backrow until you replace it. It springs once in a fight and is set again for the next", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/terms.ts", text: "Goes in your backrow until you replace it", why: "a keyword's meaning on a card, not a place label" },
  { file: "battlegrounds/WatchedShop.tsx", text: "{name} is picking a hero", why: "the watched player's hero pick: a hero to play, not the board's" },
  { file: "battlegrounds/YourStatistics.tsx", text: "No hero", why: "a finished game left before its hero was picked, not the board's hero" },
  { file: "routes/purchases.tsx", text: "Hero", why: "a cosmetic's kind, not the board's hero" },
  { file: "routes/purchases.tsx", text: "In a hero bundle, each piece costs {percent} of its price, and a piece you own costs nothing. Cosmetics that are only earned are never sold.", why: "the hero a player buys, not the board's" },
  { file: "shop/Bundles.tsx", text: "{hero} bundle", why: "a bundle's name, by the hero a player buys, not the board's" },
  { file: "shop/Bundles.tsx", text: "Hero bundles", why: "a Shop section of heroes to buy, not the board's hero" },
  { file: "shop/shop.ts", text: "Hero", why: "a cosmetic's kind, not the board's hero" },
  { file: "game/Hand.tsx", text: "{count} marked: at the start of the caster's next turn, steal each marked card still in the hand", why: "the marked-count's words, not a place label" },
  { file: "game/MarketPrompt.tsx", text: "Barter from your hand", why: "the barter section's heading, not a place the player picks" },
  { file: "game/OverflowNotices.tsx", text: "Hand full", why: "the burn tag's words, not a place label" },
  { file: "game/Prompt.tsx", text: "Choose a card in your hand", why: "the hand picker's title; the hand itself reads the helper's words" },
  { file: "game/Prompt.tsx", text: "You're ready and keeping your whole hand.", why: "the mulligan's readiness line, not a place label" },
  { file: "game/Prompt.tsx", text: "Tap a highlighted lane.", why: "the board hint's verb, with no lane number in it" },
  { file: "game/StarscapeMap.tsx", text: "Heal your hero by {amount}", why: "a map node's effect line, not a place the player picks" },
  { file: "game/StarscapeMap.tsx", text: "Deal {amount} damage to the enemy hero", why: "a map node's effect line, not a place the player picks" },
  { file: "game/Zone.tsx", text: "Bulwark: Units here are Vanilla until it fades", why: "a bulwark's description: Units is the card type, not the row" },
  { file: "game/Zone.tsx", text: "Sigil: hurts enemies and heals allies in this lane at each turn's end", why: "a lane sigil's description, with no lane number in it" },
  { file: "game/countWords.ts", text: "{count} card in hand", why: "the singular/plural count rule's words (#7903), not a place label" },
  { file: "game/countWords.ts", text: "{count} cards in hand", why: "the singular/plural count rule's words (#7903), not a place label" },
  { file: "practice/PracticeSetup.tsx", text: "Opening hand", why: "a handicap preset's label in the practice setup, not a board place" },
  { file: "practice/SandboxPanel.tsx", text: "Hero", why: "the sandbox tool's hero-setup heading, not a board place" },
  { file: "practice/SandboxPanel.tsx", text: "Hand", why: "the spawn picker's short pile name, as the board's piles print beside their counts" },
  { file: "practice/SandboxPanel.tsx", text: "Graveyard", why: "the spawn picker's short pile name, as the board's piles print beside their counts" },
  { file: "practice/SandboxPanel.tsx", text: "hand", why: "the sandbox target picker's terse zone shorthand, not the board's place words" },
  { file: "practice/SandboxPanel.tsx", text: "graveyard", why: "the sandbox target picker's terse zone shorthand, not the board's place words" },
  { file: "practice/decks.ts", text: "A fresh {count}-card deck every game, dealt with a sensible mana curve. You meet it in your opening hand.", why: "a deck's description, not a place the player picks" },
  { file: "stats/showcase.ts", text: "Fallen hero", why: "a tally's title in the stats showcase, not a place the player picks" },
  { file: "stats/showcase.ts", text: "played from the graveyard {n}×", why: "a tally's line in the stats showcase, not a place the player picks" },
  { file: "stats/showcase.ts", text: "burned from a full hand {n}×", why: "a tally's line in the stats showcase, not a place the player picks" },
  { file: "stats/showcase.ts", text: "bounced back to hand {n}×", why: "a tally's line in the stats showcase, not a place the player picks" },
  { file: "tutorial/TutorialResult.tsx", text: "Your hero has fallen this time.", why: "the result screen's line, not a place label" },
];

/** Every whole word that only a place label, or an entry above, may use inside a `t()` literal. */
const WORDS = "(lane|backrow|units|graveyard|exile|hero|hand)";
const PLACE_WORDS = new RegExp(`\\b${WORDS}\\b`, "i");

/** Whether `text` could hold a site. No `\b` before the word: in the source, an escape such as `\n` ends in a letter. */
const WORD_END = new RegExp(`${WORDS}\\b`, "i");
const mayHoldSite = (text: string): boolean => text.includes("t(") && WORD_END.test(text);

type Site = {
  /** Relative to `src/`, with forward slashes. */
  file: string;
  line: number;
  text: string;
};

/** The string literals a `t()` call's first argument holds, through parentheses and `?:`/`??`/`||`. */
function literals(node: ts.Expression): (ts.StringLiteral | ts.NoSubstitutionTemplateLiteral)[] {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node];
  if (ts.isParenthesizedExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
  if (
    ts.isBinaryExpression(node) &&
    (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
  ) {
    return [...literals(node.left), ...literals(node.right)];
  }
  return [];
}

/** Every place-worded `t()` literal `text` of `file` holds. */
function sitesIn(file: string, text: string): Site[] {
  // No doc comments and no parent pointers, as writing.test.ts parses: the walk goes down only.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const parsed = ts.createSourceFile(file, text, options, false, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: Site[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      const first = node.arguments[0];
      for (const literal of first === undefined ? [] : literals(first)) {
        if (!PLACE_WORDS.test(literal.text)) continue;
        const line = parsed.getLineAndCharacterOfPosition(literal.getStart(parsed)).line + 1;
        out.push({ file, line, text: literal.text });
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(parsed);
  return out;
}

const keyOf = (file: string, text: string): string => `${file}\0${text}`;

/** Every non-test source but the helper: the helper owns these words, so it cannot hold them to itself. */
function sources(): string[] {
  const options = { excludeTests: true, excludeWireGenerated: true };
  return files(SRC, ".ts", options)
    .concat(files(SRC, ".tsx", options))
    .filter((path) => relative(SRC, path).split("\\").join("/") !== "game/placeWords.ts");
}

let found: Site[] | undefined;

/** Every site of every source, parsed once for the two scans below. */
function allSites(): Site[] {
  found ??= sources().flatMap((path) => {
    const text = readFileSync(path, "utf8");
    return mayHoldSite(text) ? sitesIn(relative(SRC, path).split("\\").join("/"), text) : [];
  });
  return found;
}

/** The message a stray site fails with: its file and line, and the ALLOW line that would bless it. */
function report(site: Site): string {
  return (
    `${site.file}:${String(site.line)}: t(${JSON.stringify(site.text)}) names a board place outside placeWords.ts; ` +
    `move it onto the helper, or bless it in ALLOW in game/placeWords.test.ts: ` +
    `{ file: ${JSON.stringify(site.file)}, text: ${JSON.stringify(site.text)}, why: "…" },`
  );
}

describe("the place-words scan (#8028)", () => {
  it("every place-worded t() literal lives in the helper or its allowlist", () => {
    const allowed = new Set(ALLOW.map((entry) => keyOf(entry.file, entry.text)));
    const stray = allSites().filter((site) => !allowed.has(keyOf(site.file, site.text)));
    expect(stray.map(report)).toEqual([]);
  });

  it("every allowlist entry still matches a site", () => {
    const seen = new Set(allSites().map((site) => keyOf(site.file, site.text)));
    expect(ALLOW.filter((entry) => !seen.has(keyOf(entry.file, entry.text))).map((entry) => `${entry.file}: t(${JSON.stringify(entry.text)}) matches no site any more`)).toEqual([]);
  });

  it("parses a source whose place word follows an escape", () => {
    expect(mayHoldSite(String.raw`t("Pick one:\nlane {lane}")`)).toBe(true);
  });

  it("fails a hand-rolled place literal outside the helper", () => {
    const planted = sitesIn("game/Probe.tsx", 'const label = t("Lane {lane}", { lane: formatNumber(lane) });');
    expect(planted.map((site) => `${site.file}:${String(site.line)}`)).toEqual(["game/Probe.tsx:1"]);
    expect(planted.map(report)).toEqual([
      'game/Probe.tsx:1: t("Lane {lane}") names a board place outside placeWords.ts; move it onto the helper, or bless it in ALLOW in game/placeWords.test.ts: { file: "game/Probe.tsx", text: "Lane {lane}", why: "…" },',
    ]);
  });
});
