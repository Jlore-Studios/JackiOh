// R9964000, R9964001: every finished sentence of the mode, in English and Chinese, and what stands beside a card.
// Its words are held in English by `crates/run/src/battlegrounds/wording_tests.rs` too, as they are written.

import { afterEach, describe, expect, it } from "vitest";

import { loadCardTables } from "../cards/chinese.ts";
import { resetLocaleForTests, setLocale, t, type Locale } from "../i18n/i18n.ts";
import { bgContent, bgEntry } from "./content.ts";
import { bgFace, type BgFaceCard } from "./face.ts";
import { modeWords } from "./terms.ts";

afterEach(() => {
  resetLocaleForTests();
});

const MOST: Readonly<Record<"en" | "zh-CN", { card: number; pick: number }>> = {
  en: { card: 100, pick: 125 },
  "zh-CN": { card: 50, pick: 60 },
};

const NO_WORDS: Readonly<Record<"en" | "zh-CN", RegExp>> = {
  en: /\b(?:Costs? [A-Z]|Tributes?|graveyard|turns?|mana|deck|draws?|Aura|Reveals?|Created|Crater|Crit|Exiled?|Vanilla|Stack|Burns?|Dormant|Immune|friendly|permanently|additional|X|tavern(?:'s)? tier or lower|your hand from|to your hand|lane \d|1 random|When launched)\b|\(\d+\)|\{/iu,
  "zh-CN": /法力|费用|献祭|坟场|墓地|回合|牌库|抽牌|光环|揭示|放逐|白板|叠放|燃烧|休眠|免疫|额外|第\d条战线|1个随机|置入你的手牌|X|\{/u,
};

type Said = { id: string; text: string; most: number };

/** A card as the shop shows it, and one the shop has added a line to. */
function faces(id: string): BgFaceCard[] {
  return [false, true].map((radiant) => ({ id, radiant }));
}

function everyCard(): string[] {
  const { units, spells, backrow } = bgContent();
  return [units, spells, backrow].flatMap((kind) => Object.keys(kind));
}

function said(locale: "en" | "zh-CN"): Said[] {
  const { heroes, augments } = bgContent();
  const most = MOST[locale];
  const cards = everyCard().flatMap((id) => faces(id).map((card) => ({ id, text: bgFace(card, locale)?.text.full ?? "", most: most.card })));
  const powers = Object.values(heroes).map(({ id, power }) => ({ id, text: t(power.text), most: most.pick }));
  const picks = Object.values(augments).flatMap(({ id, text, scale }) =>
    (scale?.n ?? [0]).map((n) => ({ id, text: t(text, { n: String(n) }), most: most.pick })),
  );
  return [...cards, ...powers, ...picks];
}

describe.each(["en", "zh-CN"] as const satisfies readonly Locale[])("R9964000 the words of the mode in %s", (locale) => {
  it("R9964000 no finished text says a word that means nothing here", async () => {
    await setLocale(locale);
    expect(said(locale).filter(({ text }) => NO_WORDS[locale].test(text))).toEqual([]);
  });

  it("R9964000 each fits on two short lines", async () => {
    await setLocale(locale);
    const texts = said(locale);
    expect(texts.length).toBeGreaterThan(400);
    expect(texts.filter(({ text, most }) => [...text].length > most)).toEqual([]);
  });

  it("R9964000 a Field Trap's number per tavern tier is told as it stands", async () => {
    await setLocale(locale);
    const last = (id: string, radiant: boolean): string | undefined =>
      bgFace({ id, radiant, grown: { tavernTier: 3 } }, locale)?.text.full.split("\n").at(-1);
    expect(last("bg-motion-sensor", false)).toMatch(/(?<!\d)6(?!\d)/u);
    expect(last("bg-motion-sensor", true)).toMatch(/(?<!\d)12(?!\d)/u);
    expect(last("bg-intern-stimmy", false)).toContain("+3/+3");
  });
});

const names = (text: string | undefined, name: string): boolean => {
  const at = (text ?? "").indexOf(name);
  return at >= 0 && !/\p{L}/u.test((text ?? "").charAt(at - 1)) && !/[a-rt-z]/u.test((text ?? "").charAt(at + name.length));
};

describe("R9964001 what stands beside a card", () => {
  it("R9964001 each card a text names is explained by its own words in this mode", () => {
    const beside = (id: string, radiant = false): Map<string, string> =>
      new Map(bgFace({ id, radiant })?.glossary.map(({ id: term, rule }) => [term, rule]));
    expect(beside("bg-paltry-felinor").get("bg-felinor-token")).toBe("1/1");
    expect(beside("bg-paltry-felinor", true).get("bg-felinor-token-radiant")).toBe("2/2");
    const prime = beside("bg-human-harbinger").get("bg-human-harbinger-prime");
    expect(prime).toContain(bgEntry("bg-human-harbinger-prime")?.entry.text.split("\n")[0]);
    // "A Worker with +1/+1 per tavern tier" is added up from what the Worker is.
    expect(beside("bg-intern-stimmy").get("bg-worker")).toBe("1/2");
    const tokens = Object.values(bgContent().units).filter((unit) => unit.token === true);
    expect(tokens.length).toBeGreaterThan(10);
    const unsaid = everyCard().flatMap((id) => {
      const text = bgFace({ id, radiant: false })?.text.full;
      const said = tokens.filter(({ name }) => names(text, name));
      return said
        .filter(({ name }) => !said.some((longer) => longer.name !== name && longer.name.includes(name)))
        .filter((token) => !(beside(id).get(token.id) ?? "").startsWith(`${String(token.attack)}/${String(token.health)}`))
        .map(({ name }) => `${id} names ${name}`);
    });
    expect(unsaid).toEqual([]);
    for (const id of everyCard()) {
      for (const { mentions, glossary } of faces(id).flatMap((card) => bgFace(card) ?? [])) {
        const named = glossary.filter((entry) => entry.id.startsWith("bg-"));
        expect(named.length, `${id} names ${mentions.map((mention) => mention.defId).join()}`).toBeGreaterThanOrEqual(mentions.length);
      }
    }
  });

  it.each([
    ["zh-CN", "普通葡萄", "亡语"],
    ["es", "Uva Normal", "Estertor"],
    ["pt-BR", "Uva Comum", "Último Suspiro"],
    ["ko", "보통 포도", "죽음의 메아리"],
    ["vi", "Nho Thường", "Trăng Trối"],
  ] as const)("R9964001 a reader of %s has the same words and cards explained as one of English", async (locale, normalGrape, dying) => {
    const explained = (): string[] =>
      everyCard().flatMap((id) => faces(id).map((card) => `${id} ${String(card.radiant)}: ${(bgFace(card)?.glossary ?? []).map((entry) => entry.id).sort().join()}`));
    const english = explained();
    await loadCardTables();
    await setLocale(locale);
    expect(explained()).toEqual(english);
    const grape = bgFace({ id: "bg-felinor-forager", radiant: false })?.glossary.find((entry) => entry.id === "bg-normal-grape");
    expect(grape?.label).toBe(normalGrape);
    const death = bgFace({ id: "bg-felinor-forager", radiant: false })?.glossary.find((entry) => entry.id === "Death");
    expect([death?.label, death?.rule]).toEqual([dying, t("When this dies in a fight")]);
    expect(death?.rule).not.toBe("When this dies in a fight");
  });

  it("R9964001 no flavor line, artist or set", () => {
    for (const id of everyCard()) expect(bgFace({ id, radiant: false }), id).toMatchObject({ known: false, set: null });
  });

  it("R9964001 no explanation is longer than a player reads in a shop", () => {
    expect(modeWords().filter(({ rule }) => rule.length > 170)).toEqual([]);
  });
});
