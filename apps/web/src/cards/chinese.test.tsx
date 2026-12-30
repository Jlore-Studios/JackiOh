// ME-CN: a card the view marks Chinese (`CardView.chinese`) is drawn in the Chinese tables' words
// (R1301, R1303). The flag itself is the engine's to prove (crates/engine, R1300); here every view is
// a fixture shaped as `viewFor` builds it.

import { cleanup, render } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { GLITCH_DEF_ID } from "@jackioh/engine/config";
import type { CardView, UnitView } from "@jackioh/shared";

import { lookupFromDefs, type CardInfo } from "../game/catalog.ts";
import { liveFace } from "../game/faces.ts";
import { card, docked, fusedDef, fusedInto, unit } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";
import { CardFace } from "./CardFace.tsx";
import {
  CHINESE,
  CHINESE_TERMS,
  addCardTable,
  cardTablesReady,
  chineseDef,
  chineseName,
  loadCardTables,
  readerKeyword,
  readerName,
  readerTerms,
  resetCardTablesForTests,
} from "./chinese.ts";
import { LOCALE_STORAGE_KEY, getLocale, inLanguage, initLocale, resetLocaleForTests, setLocale, setLocaleForTests, t } from "../i18n/i18n.ts";
import { resetCosmeticsForTests, writeCardLevel } from "./cosmetics.ts";
import { DORMANT_STARSHIP_ID } from "./fused.ts";
import { Glossary } from "./inspect/Glossary.tsx";
import { MARK_WORDS } from "./marks.ts";
import { MinionFace } from "./MinionFace.tsx";
import { faceModel, type FaceModel } from "./model.ts";
import { CardDefsProvider } from "./refContext.tsx";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "./settings.ts";
import { VERSION_IMMERSIVE_ID, VERSION_OUT_OF_FRAME_ID } from "./versions.ts";
import { GLOSSARY, legacyText, markedText } from "../test/faceData.ts";
import { def } from "../test/catalog.ts";

/** The glossary entries a face names (jackioh-shared `face/glossary.rs`). */
const glossaryOf = (face: FaceModel): FaceModel["glossary"] => face.glossary;

// R1017001: a full-art face prints none of its words, so full art is off here (fullArt.test.tsx).
beforeEach(async () => {
  writeCardSettings({ fullArt: false });
  resetLocaleForTests();
  // #4180: the tables load on demand; every test below starts with them in, English reading.
  await loadCardTables();
});

afterEach(() => {
  cleanup();
  resetCosmeticsForTests();
  resetLocaleForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

const lookup = lookupFromDefs(CATALOG);

function zh(id: string): { name: string; base: string; radiant: string } {
  const entry = CHINESE[id];
  if (entry === undefined) throw new Error(`the Chinese table has no ${id}`);
  return entry;
}

function info(id: string, radiant = false): CardInfo {
  const found = lookup(id, radiant);
  if (found === undefined) throw new Error(`the lookup has no ${id}`);
  return found;
}

/** The face in play the board draws for `view`, as faces.ts builds it. */
function inPlay(view: CardView): FaceModel {
  return liveFace(info(view.defId, view.radiant), view);
}

function draw(face: FaceModel): HTMLElement {
  return render(<CardFace face={face} layout="full" />).container;
}

function withDefs(node: ReactElement): ReactElement {
  return <CardDefsProvider defs={CATALOG}>{node}</CardDefsProvider>;
}

function text(root: Element, selector: string): string {
  return root.querySelector(selector)?.textContent ?? "";
}

describe("R9598000 the language a face names", () => {
  it("R9598000 R1301 a flagged card is marked zh-CN for a reader of any language, and an English one is not", () => {
    const langOf = (root: Element): string | null | undefined => root.querySelector(".cf")?.getAttribute("lang");
    const flagged = card({ defId: "core-002", cost: 3, chinese: true });
    const minion = unit("p1", { defId: "core-002", attack: 2, maxHealth: 2, health: 2, chinese: true });
    const drawUnit = (view: UnitView): HTMLElement => render(<MinionFace face={inPlay(view)} unit={view} />).container;
    for (const reader of ["en", "th", "zh-TW"] as const) {
      setLocaleForTests(reader, {});
      expect(langOf(draw(inPlay(flagged))), reader).toBe("zh-CN");
      expect(langOf(drawUnit(minion)), reader).toBe("zh-CN");
      const { chinese: _card, ...plain } = flagged;
      const { chinese: _unit, ...plainUnit } = minion;
      expect(langOf(draw(inPlay(plain))), reader).toBeNull();
      expect(langOf(drawUnit(plainUnit)), reader).toBeNull();
    }
    expect(render(<Glossary entries={glossaryOf(inPlay(flagged))} chinese />).container.querySelector("ul")).toHaveAttribute("lang", "zh-CN");
    expect(render(<Glossary entries={glossaryOf(inPlay(flagged))} />).container.querySelector("ul")).not.toHaveAttribute("lang");
  });
});

describe("R1303 the frame's words", () => {
  it("R1303 the terms' glossary names exactly GLOSSARY's entries", () => {
    expect(Object.keys(CHINESE_TERMS.glossary).sort()).toEqual(Object.keys(GLOSSARY).sort());
    for (const [id, entry] of Object.entries(CHINESE_TERMS.glossary)) {
      expect(entry.label.trim(), id).not.toBe("");
      expect(entry.rule.trim(), id).not.toBe("");
    }
  });

  it("R1303 a mark named after a glossary term has that term's Chinese label", async () => {
    await setLocale("zh-CN");
    const terms = Object.values(MARK_WORDS)
      .map((words) => words.name)
      .filter((name) => Object.hasOwn(CHINESE_TERMS.glossary, name));
    expect(terms).toEqual(expect.arrayContaining(["Allure", "Steal", "Frozen", "Berserk"]));
    for (const name of terms) {
      expect(t(name), name).toBe(must(CHINESE_TERMS.glossary[name], name).label);
    }
  });
});

describe("#4180 the card tables on demand", () => {
  it("R711000 before the tables arrive a lookup falls back to English", async () => {
    resetCardTablesForTests();
    expect(cardTablesReady()).toBe(false);
    const target = def("core-002");
    // No entry and no terms: the card reads exactly as given, as `t()` does for a missing entry.
    expect(chineseName(target.id, target.name)).toBe(target.name);
    expect(chineseDef(target)).toBe(target);
    expect(readerTerms()).toBeUndefined();
    await loadCardTables();
    expect(cardTablesReady()).toBe(true);
    expect(chineseName(target.id, target.name)).toBe(must(CHINESE[target.id], target.id).name);
  });

  it("R711000 initLocale with stored Chinese paints Chinese names on the first render", async () => {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    await initLocale();
    expect(getLocale()).toBe("zh-CN");
    expect(readerName(def("core-002"))).toBe(must(CHINESE["core-002"], "core-002").name);
    expect(readerTerms()).toBe(CHINESE_TERMS);
  });

  it("R711000 setLocale to Chinese paints Chinese names once it resolves", async () => {
    await setLocale("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(readerName(def("core-002"))).toBe(must(CHINESE["core-002"], "core-002").name);
    expect(readerTerms()).toBe(CHINESE_TERMS);
  });

  it("R1301 an English reader's gated screen names a flagged view's card in Chinese", () => {
    // `main.tsx`'s EngineGate loads `loadCardTables()` best-effort beside the module, so a gated
    // screen draws with the tables in whatever the reader reads: English here, the flag's Chinese on the face.
    expect(getLocale()).toBe("en");
    expect(cardTablesReady()).toBe(true);
    const root = draw(inPlay(card({ defId: "core-002", cost: 3, chinese: true })));
    expect(text(root, ".card-name")).toBe(zh("core-002").name);
  });
});

describe("R711000 a keyword in a tuning change", () => {
  it("R711000 an exact term reads as its label: every keyword's as the frame's own word for it, and a glossary term's", async () => {
    await setLocale("zh-CN");
    expect(readerKeyword("Taunt")).toBe("嘲讽");
    expect(readerKeyword("Discover")).toBe("发现");
    for (const [keyword, word] of Object.entries(CHINESE_TERMS.keywords)) expect(readerKeyword(keyword), keyword).toBe(word);
  });

  it("R711000 a term with a number keeps the number, with no space before it", async () => {
    await setLocale("zh-CN");
    expect(readerKeyword("Armor 2")).toBe("护甲2");
  });

  it("R711000 the longest of two matching terms is the one read, whichever the table lists first", async () => {
    await setLocale("zh-CN");
    const listed = Object.keys(CHINESE_TERMS.glossary);
    expect(listed.indexOf("Animated")).toBeLessThan(listed.indexOf("Animated on your turn"));
    expect(readerKeyword("Animated on your turn")).toBe("你的回合活化");
    expect(listed.indexOf("Starship Piece")).toBeLessThan(listed.indexOf("Starship"));
    expect(readerKeyword("Starship Piece")).toBe("星舰部件");
  });

  it("R711000 a text that names no term comes back as given, one that only starts with a term's letters among them", async () => {
    await setLocale("zh-CN");
    for (const text of ["Nonesuch 2", "Rushing", "2 Armor"]) expect(readerKeyword(text)).toBe(text);
  });

  it("R9596000 a language whose glossary lacks a keyword reads it from its keywords, the number spaced as in English", () => {
    addCardTable("pt-BR", { terms: { keywords: { Armor: "Armaĵo" }, glossary: { Discover: "Malkovri" } } });
    inLanguage("pt-BR", {}, () => {
      expect(readerKeyword("Armor 2")).toBe("Armaĵo 2");
      expect(readerKeyword("Discover")).toBe("Malkovri");
      expect(readerKeyword("Taunt"), "a keyword it lacks").toBe("Taunt");
    });
  });

  it("#9608 a keyword's number follows its Traditional word with no space", async () => {
    await setLocale("zh-TW");
    expect(readerKeyword("Armor 2")).toBe("護甲2");
    expect(readerKeyword("Taunt")).toBe("嘲諷");
    await setLocale("es");
    expect(readerKeyword("Armor 2")).toBe("Armadura 2");
  });

  it("R711000 a reader of English reads the English", () => {
    expect(getLocale()).toBe("en");
    expect(cardTablesReady()).toBe(true);
    for (const text of ["Taunt", "Armor 2"]) expect(readerKeyword(text)).toBe(text);
  });
});

describe("R1301 a Chinese card in a match", () => {
  it("R1301 a Chinese card in play draws its Chinese name, text, type line and tags", () => {
    const root = draw(inPlay(card({ defId: "core-002", cost: 3, chinese: true })));
    expect(text(root, ".card-name")).toBe(zh("core-002").name);
    // Its {mana} prints the card's 1 (#4353), as each face fills its numbers (B3.4 rule 5).
    expect(text(root, ".cf-text-base")).toBe(zh("core-002").base.replace("{mana}", "1"));
    expect(text(root, ".card-type")).toBe(CHINESE_TERMS.types.Unit);
    expect([...root.querySelectorAll(".cf-tag")].map((tag) => tag.textContent)).toEqual([CHINESE_TERMS.tags.Human]);
    // No English shows; the machine-read attributes keep the catalog's words.
    expect(root.textContent).not.toContain(def("core-002").name);
    expect(root.textContent).not.toContain("Unit");
    expect(root.querySelector(".cf-tag")).toHaveAttribute("data-tag", "Human");
    // The Radiant face's gold marks are read off the two Chinese faces (R1302).
    const radiant = inPlay(card({ defId: "core-002", cost: 3, radiant: true, chinese: true }));
    expect(radiant.text.full).toBe(zh("core-002").radiant.replace("{mana}", "1"));
    expect(markedText(radiant.text.full, legacyText(radiant.text).marks)).toEqual(["所有"]);
  });

  it("R1301 the same card outside a match is English", () => {
    // The collection's face, and the card in play without the flag.
    for (const face of [faceModel({ defId: "core-002", def: def("core-002"), radiant: false }), inPlay(card({ defId: "core-002", cost: 3 }))]) {
      const root = draw(face);
      expect(face.chinese).toBeUndefined();
      expect(text(root, ".card-name")).toBe(def("core-002").name);
      expect(text(root, ".cf-text-base")).toBe(def("core-002").base.text.replace("{mana}", "1"));
      expect(text(root, ".card-type")).toBe("Unit");
      expect(text(root, ".cf-tag")).toBe("Human");
      cleanup();
    }
  });

  it("R1301 its params are the view's numbers", () => {
    // Core #1 Big D-fender prints +{armor} Armor, 2 on its base face; the view says 5.
    const face = inPlay(card({ defId: "core-001", cost: 2, chinese: true, params: { armor: 5 } }));
    // Since issue #8566 it prints +{attack} Attack too, its printed 2 where the view says nothing.
    expect(face.text.full).toBe(zh("core-001").base.replace("{attack}", "2").replace("{armor}", "5"));
    expect(face.text.full).not.toContain("{");
    // R386: the moved number is marked where the Chinese text prints it.
    const root = draw(face);
    expect(text(root, ".cf-tuned")).toBe("5");
  });

  it("R1301 its glossary entries are Chinese", () => {
    const english = glossaryOf(inPlay(card({ defId: "core-003", cost: 4, radiant: true })));
    const chinese = glossaryOf(inPlay(card({ defId: "core-003", cost: 4, radiant: true, chinese: true })));
    // The terms are found in the English text.
    expect(chinese.map((entry) => entry.id)).toEqual(english.map((entry) => entry.id));
    // R5722000: Can't attack and Can't Defend print bold and have no line, in both locales.
    expect(chinese.map((entry) => entry.id)).toEqual(["Taunt", "Divine Shield", "Reborn", "Death"]);
    for (const entry of chinese) {
      expect({ label: entry.label, rule: entry.rule }, entry.id).toEqual(CHINESE_TERMS.glossary[entry.id]);
    }
    const root = render(<Glossary entries={chinese} />).container;
    expect(text(root, '[data-glossary-term="Taunt"] .inspect-glossary-label')).toBe("嘲讽");
    expect(root.textContent).not.toContain(GLOSSARY.Taunt.rule);
  });

  it("R1384 R1301 a Meditative card in Chinese: its words, its ensō and its new glossary rows", () => {
    // Meditative #78 Occidentless Mandate: a CN Spell.
    const mandate = inPlay(card({ defId: "meditative-078", cost: 4, chinese: true }));
    const root = draw(mandate);
    expect(text(root, ".card-name")).toBe(zh("meditative-078").name);
    expect([...root.querySelectorAll(".cf-tag")].map((tag) => tag.textContent)).toEqual([CHINESE_TERMS.tags.CN]);
    expect(root.querySelector(".cf-set")).toHaveAttribute("data-set-mark", "meditative");
    // #48 Tranquility Exiles itself (#78 Destroys since issue #4154).
    const exile = inPlay(card({ defId: "meditative-048", cost: 2, chinese: true }));
    expect(glossaryOf(exile).find((entry) => entry.id === "Exile")).toMatchObject(must(CHINESE_TERMS.glossary.Exile, "Exile"));
    // #76 Do or Die marks cards in a hand.
    const mark = glossaryOf(inPlay(card({ defId: "meditative-076", cost: 1, chinese: true })));
    expect(mark.find((entry) => entry.id === "Mark in a hand")?.label).toBe(must(CHINESE_TERMS.glossary["Mark in a hand"], "Mark in a hand").label);
  });

  it("R1301 its refs are marked by their Chinese names", () => {
    // Core #90 Super-Virus Injection names Super-Virus; its Radiant face names the Radiant one ("光辉超级病毒").
    for (const radiant of [false, true]) {
      const root = render(withDefs(<CardFace face={inPlay(card({ defId: "core-090", cost: 2, radiant, chinese: true }))} layout="full" />)).container;
      const refs = [...root.querySelectorAll(".cf-ref")];
      expect(refs.map((ref) => [ref.getAttribute("data-ref"), ref.getAttribute("data-ref-face"), ref.textContent])).toEqual([
        ["core-090-1", radiant ? "radiant" : "base", zh("core-090-1").name],
      ]);
      cleanup();
    }
  });

  it("R1301 a preview label shows in Chinese with its live number", () => {
    // Core #91 Fed Fauci on the field: "+{mana} mana per Plague Counter", 1 as printed and 3 tuned.
    for (const [mana, params] of [
      [1, undefined],
      [3, { mana: 3 }],
    ] as const) {
      const view: UnitView = unit("p1", {
        defId: "core-091",
        attack: 1,
        maxHealth: 6,
        health: 4,
        counters: { plague: 2 },
        chinese: true,
        preview: [{ label: `+${String(mana)} mana per Plague Counter`, value: 2 * mana }],
        ...(params === undefined ? {} : { params }),
      });
      const face = inPlay(view);
      const label = `每有一个瘟疫指示物，便+${String(mana)}点法力值`;
      expect(face.values).toEqual([{ label, value: 2 * mana }]);
      const root = draw(face);
      const value = root.querySelector(".cf-value");
      expect(value).toHaveAttribute("data-label", label);
      expect(text(root, ".cf-text-base")).toContain(`${label} {${String(2 * mana)}}`);
      cleanup();
    }
  });

  it("R1301 R3941002 a fused Chinese card joins its ingredients' Chinese", () => {
    // R468: Core #11 Tempo Timmy fused with Core #89 Corpse Eater, as the engine joins the English.
    const fused = fusedDef([def("core-011"), def("core-089")]);
    const base = faceModel({ defId: fused.id, def: fused, radiant: false, chinese: true, inPlay: {} });
    expect(base.name).toBe("融合单位"); // R9157001: they share no tag, so their type
    expect(base.text.full).toBe(`${zh("core-011").base}\n${zh("core-089").base}`);
    const radiant = faceModel({ defId: fused.id, def: fused, radiant: true, chinese: true, inPlay: {} });
    // R8854001: the Radiant Corpse Eater's `multiple` is a declared number, filled as the face prints it.
    expect(radiant.text.full).toBe(`${zh("core-011").radiant}\n${zh("core-089").radiant.replace("{multiple}", "2")}`);
    // R102, R1302: each Chinese Radiant line is marked against its own Chinese base line (the Corpse Eater's
    // 暴怒, issue #10232, among them). Since issue #5038 (R5038000) its hand trigger reads "这张牌获得其2倍的攻击力和生命值" against "这张牌获得其攻击力和生命值".
    expect(markedText(radiant.text.full, legacyText(radiant.text).marks)).toEqual(["冲锋", "暴怒", "2倍的"]);
    // R469: an ingredient fused on its Radiant face puts that face into the base form too.
    const forced = { ...fused, ingredients: [{ defId: "core-011", radiant: true as const }, { defId: "core-089" }] };
    expect(chineseDef(forced).base.text).toBe(`${zh("core-011").radiant}\n${zh("core-089").base}`);
    // The English of the same fusion, its keyword lines as one (R3941002) in the fixed line order
    // (R4747000), is what the glossary reads.
    const [, ...corpseEater] = def("core-089").base.text.split("\n");
    expect(base.englishText).toBe(["Rush, First Strike", ...corpseEater].join("\n"));
  });

  it("R1301 Glitch keeps the words it is given, though the table names it", () => {
    const glitch = def(GLITCH_DEF_ID);
    expect(zh(GLITCH_DEF_ID).name).not.toBe(glitch.name);
    expect(chineseDef(glitch)).toBe(glitch);
    expect(chineseName(GLITCH_DEF_ID, "as given")).toBe("as given");
  });

  it("R468 a fused Chinese card's Radiant face joins its ingredients' Radiant texts and keeps the rest of the face", () => {
    const fused = fusedDef([def("core-011"), def("core-089")]);
    expect(chineseDef(fused).radiant).toEqual({ ...fused.radiant, text: `${zh("core-011").radiant}\n${zh("core-089").radiant}` });
  });

  it("R3045000 a fused Dormant Starship is named for the hull in Chinese, a launched one for its drawn name", () => {
    const hull = def(DORMANT_STARSHIP_ID);
    const once = docked([hull, def("stinkyscape-062")], 1);
    const twice = docked([once, def("stinkyscape-050")], 2);
    expect(chineseDef(once).name).toBe(zh(DORMANT_STARSHIP_ID).name);
    expect(chineseName(once.id, once.name, once)).toBe(zh(DORMANT_STARSHIP_ID).name);
    // A fusion of fusions has no table entry for its inner id, so it stays English but for the name.
    expect(chineseDef(twice)).toEqual({ ...twice, name: zh(DORMANT_STARSHIP_ID).name });
    expect(chineseName(twice.id, twice.name, twice)).toBe(zh(DORMANT_STARSHIP_ID).name);
    // The ingredients' Chinese words still join in its text, as they did.
    expect(chineseDef(once).base.text).toBe(`${zh(DORMANT_STARSHIP_ID).base}\n${zh("stinkyscape-062").base}`);
    for (const fused of [once, twice]) {
      const dormant = faceModel({ defId: fused.id, def: fused, radiant: false, chinese: true, inPlay: { starship: { pieces: 2, name: null } } });
      expect(dormant.name).toBe(zh(DORMANT_STARSHIP_ID).name);
      expect(dormant.englishName).toBe("Dormant Starship");
      const launched = faceModel({ defId: fused.id, def: fused, radiant: false, chinese: true, inPlay: { starship: { pieces: 2, name: "Ember of Departure" } } });
      expect(launched.name).toBe("Ember of Departure");
      expect(faceModel({ defId: fused.id, def: fused, radiant: false, chinese: true, inPlay: {} }).name).toBe(zh(DORMANT_STARSHIP_ID).name);
    }
    // R9157000: any card something is fused into is named as itself.
    const equipped = fusedInto([def("stinkyscape-050"), def("core-020")]);
    expect(chineseDef(equipped).name).toBe(zh("core-020").name);
  });

  it("R1301 keywords read in Chinese", () => {
    // Core #2 Speciesist, which has gained Taunt and Armor 3.
    const view = unit("p1", { defId: "core-002", attack: 2, maxHealth: 2, health: 2, keywords: [{ kind: "Taunt" }, { kind: "Armor", n: 3 }], chinese: true });
    const face = inPlay(view);
    const root = draw(face);
    expect(text(root, ".cf-text-gained")).toBe("嘲讽，护甲3");
    cleanup();
    const minion = render(<MinionFace face={face} unit={view} />).container;
    expect([...minion.querySelectorAll(".keyword[data-keyword]")].map((chip) => chip.getAttribute("title"))).toEqual(["嘲讽", "护甲3"]);
    // Its name plate is Chinese, and its art keeps the English name's motif.
    expect(text(minion, ".card-name")).toBe(zh("core-002").name);
    expect(face.englishName).toBe(def("core-002").name);
  });

  it("R1301 R2943001 R2944001 a Chinese face's cut-out subject and near layer keep the English name's motif too", () => {
    const id = "classic-080"; // BOOM! Big Max: its English name draws a bomb (R503), and it is offered both looks.
    const looks = [
      [VERSION_OUT_OF_FRAME_ID, ".cf-art-frame > .cf-art--cutout"],
      [VERSION_IMMERSIVE_ID, ".cf-art-frame > .cf-immersive > .cf-art--near"],
    ] as const;
    for (const [version, selector] of looks) {
      writeCardLevel(id, version);
      const face = faceModel({ defId: id, def: def(id), radiant: false, chinese: true, inPlay: {} });
      expect(face.name, version).toBe(zh(id).name);
      expect(face.englishName, version).toBe(def(id).name);
      const root = render(<CardFace face={face} layout="full" worn />).container;
      expect(root.querySelector(".cf")?.getAttribute("data-version"), version).toBe(version);
      expect(root.querySelector(selector)?.getAttribute("data-art-motif"), version).toBe("bomb");
      cleanup();
    }
  });
});
