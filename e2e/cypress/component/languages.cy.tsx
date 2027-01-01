// R9598000: the screens have room for languages longer than English, taller than it, and with no spaces between their words.
// jsdom has no layout, so this measures in Chrome, before any such language ships: the longest cards, the board, the settings
// and the top bar in a stretched language (apps/web/src/test/stretched.ts), a card each in Thai, Japanese, Korean and
// Vietnamese, and which web font files each reader's page asks for.
// The deck builder and the shop are held to the same in deckbuilder-layout.cy.tsx and shop-screen.cy.tsx, on their own stubs.
// A runner has no Thai, Japanese or Korean font, so their letters draw as boxes or blanks here: lines and heights are
// measured, not shapes.

import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { DECK_SIZE } from "@jackioh/engine/config";
import { DECK_NAME_MAX_LENGTH, MAX_SAVED_DECKS, MAX_SAVED_TRIOS } from "@jackioh/server-config";
import type { CardDef } from "@jackioh/shared";
import type { ReactElement } from "react";
import type { DecksResponse } from "../../../apps/web/src/net/api.ts";
import { CardFace, faceModel, faceText } from "../../../apps/web/src/cards/index.ts";
import { loadCardTables, readerDef } from "../../../apps/web/src/cards/chinese.ts";
import { FIT_FLOOR_PX } from "../../../apps/web/src/cards/constants.ts";
import { showsFullArt } from "../../../apps/web/src/cards/fullArt.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import LanguageButton from "../../../apps/web/src/i18n/LanguageButton.tsx";
import {
  LOCALES,
  SHOWN_LOCALES,
  resetLocaleForTests,
  setLocaleForTests,
  t,
  useLocale,
  type Locale,
} from "../../../apps/web/src/i18n/i18n.ts";
import chinese from "../../../apps/web/src/i18n/zh-CN.json";
import { loadLanguage } from "../../../apps/web/src/i18n/languages.ts";
import { BackLink } from "../../../apps/web/src/routes/nav.tsx";
import { SettingsPanel, type SettingsSectionId } from "../../../apps/web/src/settings/index.ts";
import { baseView, card, emptySide, faceUpBackrow, fullBoardView, unit } from "../../../apps/web/src/test/fixtures.ts";
import { speakStretched, stretch } from "../../../apps/web/src/test/stretched.ts";
import DeckWorkshop from "../../../apps/web/src/game/deckbuilder/DeckWorkshop.tsx";
import { DB_RESULT_COUNT } from "../../../apps/web/src/game/deckbuilder/testids.ts";
import indonesian from "../../../apps/web/src/i18n/id.json";
import traditional from "../../../apps/web/src/i18n/zh-TW.json";
import japanese from "../../../apps/web/src/i18n/ja.json";
import korean from "../../../apps/web/src/i18n/ko.json";
import russian from "../../../apps/web/src/i18n/ru.json";
import vietnamese from "../../../apps/web/src/i18n/vi.json";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import frenchCards from "../../../crates/cards/languages/fr.json";
import indonesianCards from "../../../crates/cards/languages/id.json";
import traditionalCards from "../../../crates/cards/languages/zh-TW.json";
import japaneseCards from "../../../crates/cards/languages/ja.json";
import koreanCards from "../../../crates/cards/languages/ko.json";
import russianCards from "../../../crates/cards/languages/ru.json";
import vietnameseCards from "../../../crates/cards/languages/vi.json";
import { heightFor } from "../../support/artPages.tsx";
import { evidenceShot, SHOTS } from "../../support/evidence.ts";
import { FIT_BOXES, FIT_SETTLE_TIMEOUT_MS, expectNoHorizontalOverflow, must } from "../../support/layout.ts";
import { leftInEnglishForPortuguese, speakPortuguese } from "../../support/portuguese.ts";
import { poolSettled } from "../../support/pool.ts";
import { leftInEnglish, speakFrench } from "../../support/french.ts";
import { expectRoomInStretched, roomProblems } from "../../support/room.ts";
import { englishInTurkish, speakTurkish } from "../../support/turkish.ts";
import { ts } from "../../support/testids.ts";

const BOARD = ".game-board, [data-testid=board]";

const VIEWPORTS = [
  { label: "phone", width: 390, height: 844 },
  { label: "desktop", width: 1280, height: 720 },
] as const;

// Full art prints no rules, so it is off: every face prints its words.
beforeEach(() => {
  resetLocaleForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: false });
});

after(() => {
  resetLocaleForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

const TYPES = ["Unit", "Spell", "Field Spell", "Trap", "Field Trap"] as const;

const DEFS: readonly CardDef[] = Object.values(CATALOG);

/** Whether `def` prints an attack and a health though it is no Unit: they stand beside its type line. */
const statsOf = (def: CardDef): boolean => faceModel({ defId: def.id, def, radiant: false }).stats !== null;

const typeLineOf = (def: CardDef): string => faceModel({ defId: def.id, def, radiant: false }).typeLine;

/**
 * The cards with the longest type line, with stats beside it and without, and those with the widest tags, a Unit and not:
 * the parts `longest()`'s cards print short.
 */
function longestFrames(): CardDef[] {
  const by = (what: string, size: (def: CardDef) => number, among: (def: CardDef) => boolean): CardDef =>
    must(DEFS.filter(among).sort((a, b) => size(b) - size(a))[0], what);
  const typeLine = (def: CardDef): number => typeLineOf(def).length;
  const tags = (def: CardDef): number => def.tags.join("").length;
  const cards = [
    by("a type line", typeLine, (def) => !statsOf(def)),
    by("a type line beside stats", typeLine, (def) => def.type !== "Unit" && statsOf(def)),
    by("a Unit's type line", typeLine, (def) => def.type === "Unit"),
    by("a Unit's tags", tags, (def) => def.type === "Unit"),
    by("another card's tags", tags, (def) => def.type !== "Unit"),
  ];
  expect(cards.slice(0, 2).map(typeLineOf)).to.deep.eq(["Token Field Spell", "Token Field Spell"]);
  return [...new Set(cards)];
}

/** For each type, the card whose text is the longest of those a face prints whole, and the one whose name is. */
function longest(): CardDef[] {
  const by = (type: string, size: (def: CardDef) => number): CardDef =>
    must(
      DEFS.filter((def) => def.type === type && !faceText(faceModel({ defId: def.id, def, radiant: false })).less).sort((a, b) => size(b) - size(a))[0],
      `a ${type}`,
    );
  return [...new Set(TYPES.flatMap((type) => [by(type, (def) => def.base.text.length), by(type, (def) => def.name.length)]))];
}

// A card's words in each script, of my own writing: about as long as a full rules box, to measure and not to ship.
const SAMPLES = {
  th: {
    name: "นักรบผู้แข็งแกร่งแห่งป้อมปราการ",
    text: "เมื่อเล่นการ์ดใบนี้ ให้สร้างความเสียหาย 3 แต้มแก่ยูนิตศัตรูทุกตัว จากนั้นจั่วการ์ด 2 ใบ และฟื้นฟูพลังชีวิตให้ฮีโร่ของคุณ 4 แต้ม หากคุณควบคุมยูนิตอื่นอยู่ ยูนิตนี้จะได้รับ +2/+2 จนจบเทิร์น",
  },
  ja: {
    name: "不屈の城塞を守る老兵",
    text: "このカードを使用したとき、すべての敵ユニットに3ダメージを与える。その後、カードを2枚引き、あなたのヒーローの体力を4回復する。あなたが他のユニットをコントロールしているなら、ターン終了時まで+2/+2を得る。",
  },
  ko: {
    name: "요새를 지키는 불굴의 용사",
    text: "이 카드를 내면 모든 적 유닛에게 피해를 3 줍니다. 그런 다음 카드를 2장 뽑고 내 영웅의 생명력을 4 회복시킵니다. 내가 다른 유닛을 조종하고 있으면 이 유닛은 턴이 끝날 때까지 +2/+2를 얻습니다.",
  },
  vi: {
    name: "Chiến binh bất khuất giữ thành",
    text: "Khi bạn chơi lá bài này, gây 3 sát thương cho tất cả đơn vị địch. Sau đó rút 2 lá bài và hồi 4 máu cho anh hùng của bạn. Nếu bạn điều khiển một đơn vị khác, đơn vị này nhận +2/+2 đến hết lượt.",
  },
} as const;
type Sample = keyof typeof SAMPLES;

function Faces({ defs, width }: { defs: readonly CardDef[]; width: number }): ReactElement {
  useLocale();
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 8, padding: 8 }}>
      {defs.map((def) => (
        <div key={def.id} data-fit-box={def.id} style={{ width, height: heightFor(width), flex: "none" }}>
          <CardFace face={faceModel({ defId: def.id, def, radiant: false })} layout="full" />
        </div>
      ))}
    </div>
  );
}

function TopBar(): ReactElement {
  useLocale();
  return (
    <div className="app-shell">
      <BackLink title={t("Decks")}>
        <button type="button" className="top-bar-button top-bar-button--text">
          {t("Sign out")}
        </button>
      </BackLink>
    </div>
  );
}

/** How `part` of `cell`'s face fails to print whole. */
function partProblems(cell: Element, part: string, where: string, clampAllowed: boolean): string[] {
  const element = cell.querySelector<HTMLElement>(part);
  if (element === null || element.textContent === "") return [`${where}: no ${part}`];
  const problems: string[] = [];
  const px = Number.parseFloat(getComputedStyle(element).fontSize);
  if (element.getAttribute("data-clamped") === "true") {
    if (!clampAllowed) problems.push(`${where}: ${part} is clamped at ${px.toFixed(1)}px`);
    return problems;
  }
  if (element.scrollHeight > element.clientHeight + 1) problems.push(`${where}: ${part} is ${element.scrollHeight}px tall in ${element.clientHeight}px`);
  if (element.scrollWidth > element.clientWidth + 1) problems.push(`${where}: ${part} is ${element.scrollWidth}px wide in ${element.clientWidth}px`);
  if (part === ".card-text" && px < FIT_FLOOR_PX - 0.05) problems.push(`${where}: ${part} prints at ${px.toFixed(1)}px`);
  return problems;
}

/** How the tags of `cell`'s face fail to print whole, or stand on the rules above them or the type line below. */
function tagProblems(cell: Element, def: CardDef, where: string): string[] {
  const chips = [...cell.querySelectorAll<HTMLElement>(".cf-tag")];
  const printed = faceModel({ defId: def.id, def, radiant: false }).tagChips.length;
  if (chips.length !== printed) return [`${where}: ${String(chips.length)} of ${String(printed)} tags`];
  if (printed === 0) return [];
  const edge = (part: string): DOMRect => must(cell.querySelector(part) ?? undefined, part).getBoundingClientRect();
  const row = edge(".cf-tags");
  return [
    ...chips
      .filter((chip) => chip.scrollWidth > chip.clientWidth || chip.getBoundingClientRect().top < row.top - 1)
      .map((chip) => `${where}: tag "${chip.textContent}" is cut`),
    ...(row.top < edge(".card-text").bottom - 1 ? [`${where}: the tags stand on the rules`] : []),
    ...(row.bottom > edge(".card-type").top + 1 ? [`${where}: the tags stand on the type line`] : []),
  ];
}

/** R9598000: at 270 px a face prints its name and its text whole; at 170 px the text may end in "…", since the preview prints it. */
function expectFacesFit(defs: readonly CardDef[], width: number, clampAllowed: boolean): void {
  cy.document({ timeout: FIT_SETTLE_TIMEOUT_MS }).should((doc) => {
    const problems = defs.flatMap((def) => {
      const cell = doc.querySelector(`[data-fit-box="${def.id}"]`);
      const where = `${def.id} (${def.type}) at ${String(width)}px`;
      if (cell === null) return [`${where}: not drawn`];
      return [
        ...partProblems(cell, ".card-name", where, false),
        ...partProblems(cell, ".card-text", where, clampAllowed),
        ...partProblems(cell, ".card-type", where, false),
        ...tagProblems(cell, def, where),
      ];
    });
    expect(problems.join("\n")).to.eq("");
  });
}

// First in the file: a font stays loaded for as long as the page does, and every test here shares one page.
describe("R9598000 which fonts a reader downloads", () => {
  /** The web font files the page has asked for, by subset: a face is "unloaded" until some text needs it. */
  const asked = (doc: Document): string[] => {
    const subset = (range: string): string =>
      /^U\+0*400-/i.test(range) ? "cyrillic" : /^U\+0*102-/i.test(range) ? "vietnamese" : /^U\+0*100-/i.test(range) ? "latin-ext" : "latin";
    const faces = [...doc.fonts].filter(({ family, status }) => /^"?(Alegreya|Inter)"?$/.test(family) && status !== "unloaded");
    return [...new Set(faces.map(({ family, unicodeRange }) => `${family.replaceAll('"', "")} ${subset(unicodeRange)}`))].sort();
  };
  const LATIN = ["Alegreya latin", "Inter latin"];

  it("R9598000 English and Chinese faces and the open picker load no new font, and Vietnamese and Russian text load their own", () => {
    // This server serves a lazy `.json` as a script, which Chrome refuses (dungeon-tiles.cy.tsx): the same words, imported.
    cy.stub(LOCALES["zh-CN"], "load").callsFake(async () => {
      await loadCardTables();
      return chinese;
    });
    const defs = longest();
    cy.viewport(1280, 1200);
    cy.mount(
      <>
        <div style={{ display: "flex", justifyContent: "flex-end" }}>
          <LanguageButton placement="nav" />
        </div>
        <Faces defs={defs} width={270} />
        <p id="picker-name" className="language-menu__item" lang="vi">
          {LOCALES.vi.name}
        </p>
      </>,
    );
    cy.get("[data-testid=language-nav]").click();
    cy.get("[data-testid=language-menu-nav]").should("be.visible");
    cy.document().should((doc) => {
      expect(asked(doc), "an English reader's fonts").to.deep.eq(LATIN);
    });
    cy.get("[data-testid=language-option-zh-CN]").click();
    cy.get("html").should("have.attr", "lang", "zh-CN");
    cy.get(`[data-fit-box="${must(defs[0], "a card").id}"] .card-name`).should(($name) => {
      expect($name.text()).to.match(/\p{Script=Han}/u);
    });
    cy.get("[data-testid=language-nav]").click();
    cy.get("[data-testid=language-menu-nav]").should("be.visible");
    cy.document().then(async (doc) => {
      await doc.fonts.ready;
      expect(asked(doc), "a Chinese reader's fonts").to.deep.eq(LATIN);
    });
    cy.mount(
      <div lang="vi">
        <h2>{SAMPLES.vi.name}</h2>
        <p>{SAMPLES.vi.text}</p>
      </div>,
    );
    cy.document().should((doc) => {
      expect(asked(doc), "a Vietnamese reader's fonts").to.deep.eq(["Alegreya latin", "Alegreya vietnamese", "Inter latin", "Inter vietnamese"]);
    });
    cy.mount(
      <div lang="ru">
        <h2>Несокрушимый страж крепости</h2>
        <p>Боевой клич: наносит 3 ед. урона всем вражеским бойцам. Затем вы берете карты: 2.</p>
      </div>,
    );
    cy.document().should((doc) => {
      expect(asked(doc), "a Russian reader's fonts").to.deep.eq([
        "Alegreya cyrillic",
        "Alegreya latin",
        "Alegreya vietnamese",
        "Inter cyrillic",
        "Inter latin",
        "Inter vietnamese",
      ]);
    });
  });
});

describe("R9598000 the longest card of each type", () => {
  for (const { width, clampAllowed } of FIT_BOXES) {
    it(`R9598000 the longest card of each type fits in the stretched language at ${String(width)} px`, () => {
      const defs = longest();
      cy.viewport(1280, 1200);
      cy.wrap(null).then(() => speakStretched());
      cy.mount(<Faces defs={defs} width={width} />);
      cy.get(`[data-fit-box="${must(defs[0], "a card").id}"] .card-name`).should("have.text", stretch(must(defs[0], "a card").name));
      expectFacesFit(defs, width, clampAllowed);
      evidenceShot(`languages/stretched-cards-${String(width)}`);
    });

    it(`R9598000 the longest type lines and the widest tags fit in the stretched language at ${String(width)} px`, () => {
      const defs = longestFrames();
      cy.viewport(1280, 1200);
      cy.wrap(null).then(() => speakStretched());
      cy.mount(<Faces defs={defs} width={width} />);
      cy.get(`[data-fit-box="${must(defs[0], "a card").id}"] .card-type`).should("have.text", stretch("Token Field Spell"));
      expectFacesFit(defs, width, clampAllowed);
      evidenceShot(`languages/stretched-frames-${String(width)}`);
    });
  }

  it("R9598000 a face whose full art is turned off fits the words it then prints", () => {
    const width = 270;
    // The full arts with the longest type lines: a full-art face draws no type line, so each mounts after its face.
    const defs = DEFS.filter((def) => showsFullArt(faceModel({ defId: def.id, def, radiant: false }), true))
      .sort((a, b) => typeLineOf(b).length - typeLineOf(a).length)
      .slice(0, 6);
    cy.viewport(1280, 1200);
    cy.wrap(null).then(() => {
      speakStretched();
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: true });
    });
    cy.mount(<Faces defs={defs} width={width} />);
    cy.get(".cf[data-full-art]").should("have.length", defs.length);
    cy.get(".card-type").should("not.exist");
    cy.wrap(null).then(() => {
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: false });
    });
    cy.get(".card-type").should("have.length", defs.length);
    expectFacesFit(defs, width, false);
  });
});

describe("R9598000 the screens hold the stretched language", () => {
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;

    it(`R9598000 the board holds the stretched language on a ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      cy.get(BOARD).should("be.visible");
      expectRoomInStretched(BOARD, speakStretched);
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/stretched-board-${viewport.label}`, { capture: "viewport" });
    });

    for (const tab of ["gameplay", "visuals", "audio"] as const satisfies readonly SettingsSectionId[]) {
      it(`R9598000 the settings' ${tab} tab holds the stretched language on a ${where}`, () => {
        cy.viewport(viewport.width, viewport.height);
        cy.mount(<SettingsPanel onClose={() => undefined} initialTab={tab} />);
        expectRoomInStretched('[role="dialog"]', speakStretched);
        expectNoHorizontalOverflow(viewport);
      });
    }

    it(`R9598000 the top bar holds the stretched language on a ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<TopBar />);
      expectRoomInStretched(".screen-nav", speakStretched);
      expectNoHorizontalOverflow(viewport);
    });
  }
});

describe("R9596000 the language players read: Portuguese", () => {
  /** For each type, the cards with the longest text a face prints whole, the longest name, and the longest text of all. */
  function longestInPortuguese(): CardDef[] {
    const face = (def: CardDef): ReturnType<typeof faceModel> => faceModel({ defId: def.id, def, radiant: false });
    const by = (among: readonly CardDef[], size: (def: CardDef) => number): CardDef =>
      must([...among].sort((a, b) => size(b) - size(a))[0], "a card");
    return [
      ...new Set(
        TYPES.flatMap((type) => {
          const ofType = DEFS.filter((def) => def.type === type);
          const whole = ofType.filter((def) => !faceText(face(def)).less);
          const text = (def: CardDef): number => face(def).text.full.length;
          return [by(whole, text), by(whole, (def) => face(def).name.length), by(ofType, text)];
        }),
      ),
    ];
  }

  for (const { width, clampAllowed } of FIT_BOXES) {
    it(`R9596000 the longest Portuguese cards fit at ${String(width)} px`, () => {
      cy.viewport(1280, 1200);
      cy.wrap(null)
        .then(() => speakPortuguese())
        .then(() => {
          const defs = longestInPortuguese();
          cy.mount(<Faces defs={defs} width={width} />);
          expectFacesFit(defs, width, clampAllowed);
          evidenceShot(`languages/portuguese-cards-${String(width)}`);
        });
    });
  }

  /** A band centers its name, so a line too many cuts the first one's top by less than the room's measure allows for. */
  function expectNamesInTheirBands(): void {
    cy.get('.cf[data-layout="compact"] .card-name').should(($names) => {
      const read = $names.toArray().map((name) => {
        const words = name.ownerDocument.createRange();
        words.selectNodeContents(name);
        const lines = new Set([...words.getClientRects()].map((line) => Math.round(line.top))).size;
        const lineHeight = Number.parseFloat(must(name.ownerDocument.defaultView, "a window").getComputedStyle(name).lineHeight);
        return { name: name.textContent, lines, spills: lines * lineHeight > name.getBoundingClientRect().height };
      });
      expect(Math.max(...read.map(({ lines }) => lines)), "the lines of the longest name").to.be.greaterThan(2);
      expect(read.filter(({ spills }) => spills), "the names taller than their band").to.deep.eq([]);
    });
  }

  for (const viewport of VIEWPORTS) {
    it(`R9596000 the board and the settings hold Portuguese on a ${viewport.label}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      cy.get(BOARD).should("be.visible");
      expectRoomInStretched(BOARD, speakPortuguese, leftInEnglishForPortuguese);
      expectNamesInTheirBands();
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/portuguese-board-${viewport.label}`, { capture: "viewport" });
      for (const tab of ["gameplay", "visuals", "audio"] as const satisfies readonly SettingsSectionId[]) {
        cy.wrap(null).then(() => {
          resetLocaleForTests();
        });
        cy.mount(<SettingsPanel key={tab} onClose={() => undefined} initialTab={tab} />);
        expectRoomInStretched('[role="dialog"]', speakPortuguese, leftInEnglishForPortuguese);
        expectNoHorizontalOverflow(viewport);
        evidenceShot(`languages/portuguese-settings-${tab}-${viewport.label}`, { capture: "viewport" });
      }
    });
  }
});

describe("R9596000 Turkish as it ships", () => {
  /** For each type, the cards with the longest Turkish names and, of those a face prints whole, the longest Turkish texts. */
  function longestTurkish(perType: number): CardDef[] {
    const own = DEFS.map((def) => ({ def, words: readerDef(def), whole: !faceText(faceModel({ defId: def.id, def, radiant: false })).less }));
    const top = (type: string, size: (entry: (typeof own)[number]) => number): CardDef[] =>
      own
        .filter(({ def }) => def.type === type)
        .sort((a, b) => size(b) - size(a))
        .slice(0, perType)
        .map(({ def }) => def);
    return [
      ...new Set(TYPES.flatMap((type) => [...top(type, ({ words, whole }) => (whole ? words.base.text.length : 0)), ...top(type, ({ words }) => words.name.length)])),
    ];
  }

  for (const { width, clampAllowed } of FIT_BOXES) {
    it(`R9596000 the longest Turkish cards fit at ${String(width)} px`, () => {
      cy.viewport(1280, 1200);
      cy.wrap(null).then(() => speakTurkish());
      cy.then(() => {
        const defs = longestTurkish(3);
        const first = must(defs[0], "a card");
        expect(readerDef(first).base.text, "PREMISE: the cards are Turkish").not.to.eq(first.base.text);
        cy.mount(<Faces defs={defs} width={width} />);
        cy.get(`[data-fit-box="${first.id}"] .card-name`).should("have.text", readerDef(first).name);
        expectFacesFit(defs, width, clampAllowed);
        evidenceShot(`languages/tr-cards-${String(width)}`);
      });
    });
  }

  for (const viewport of VIEWPORTS) {
    it(`R9596000 the board and the settings have room for Turkish on a ${viewport.label}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      expectRoomInStretched(BOARD, speakTurkish, englishInTurkish);
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/tr-board-${viewport.label}`, { capture: "viewport" });
      for (const tab of ["gameplay", "visuals", "audio"] as const satisfies readonly SettingsSectionId[]) {
        cy.wrap(null).then(() => {
          resetLocaleForTests();
        });
        cy.mount(<SettingsPanel key={tab} onClose={() => undefined} initialTab={tab} />);
        expectRoomInStretched('[role="dialog"]', speakTurkish, englishInTurkish);
        expectNoHorizontalOverflow(viewport);
        evidenceShot(`languages/tr-settings-${tab}-${viewport.label}`, { capture: "viewport" });
      }
    });
  }
});

describe("R9598000 the longest cards in a match", () => {
  /** How a card's name fails its face: past the card's sides, or cut with no "…" to say so. */
  const nameProblems = (cell: Element): string[] => {
    const name = must(cell.querySelector<HTMLElement>(".card-name") ?? undefined, "a name");
    const words = name.textContent ?? "";
    const face = cell.getBoundingClientRect();
    const box = name.getBoundingClientRect();
    const past = box.left < face.left - 1 || box.right > face.right + 1 || box.top < face.top - 1 || box.bottom > face.bottom + 1;
    const over = name.scrollWidth > name.clientWidth + 1 || name.scrollHeight > name.clientHeight + 1;
    return [...(past ? [`"${words}" passes its card`] : []), ...(over && name.dataset["clamped"] !== "true" ? [`"${words}" is cut with no ellipsis`] : [])];
  };

  for (const viewport of VIEWPORTS) {
    it(`R9598000 the longest cards fit in hand and on the board in the stretched language on a ${viewport.label}`, () => {
      const defs = longest();
      const units = defs.filter(({ type }) => type === "Unit");
      const rows = defs.filter(({ type }) => type !== "Unit" && type !== "Spell").slice(0, 5);
      const row = <T,>(cells: readonly T[]): (T | null)[] => Array.from({ length: 5 }, (_, at) => cells[at] ?? null);
      const view = baseView({
        you: emptySide("p1", {
          hand: defs.slice(0, 7).map(({ id }) => card({ defId: id })),
          units: row(units.map(({ id }) => unit("p1", { defId: id }))),
          backrow: row(rows.map(({ id, type }) => faceUpBackrow("p1", { defId: id, type }))),
        }),
      });
      cy.viewport(viewport.width, viewport.height);
      cy.wrap(null).then(() => speakStretched());
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={view} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      cy.document({ timeout: FIT_SETTLE_TIMEOUT_MS }).should((doc) => {
        const faces = [...doc.querySelectorAll(".cf")].filter((face) => face.querySelector(".card-name") !== null);
        expect(faces, "faces with a name").to.have.length.at.least(defs.slice(0, 7).length + units.length + rows.length);
        expect(faces.flatMap(nameProblems).join("\n")).to.eq("");
      });
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/stretched-match-${viewport.label}`, { capture: "viewport" });
    });
  }
});

describe("R9598000 the scripts English does not share", () => {
  /** The least line height each language's marks need, over the font's size: `--line-floor` in fonts.css. */
  const LINE_FLOOR: Partial<Record<Sample, number>> = { th: 1.5, vi: 1.3 };

  /** The letters a line of `element` ends on in the middle of a word. */
  function brokenWords(element: Element): string[] {
    const broken: string[] = [];
    const walker = element.ownerDocument.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    const range = element.ownerDocument.createRange();
    const topOf = (node: Node, at: number): number => {
      range.setStart(node, at);
      range.setEnd(node, at + 1);
      return range.getBoundingClientRect().top;
    };
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      const words = node.textContent ?? "";
      for (let at = 1; at < words.length; at += 1) {
        const pair = words.slice(at - 1, at + 1);
        if (/^\p{L}{2}$/u.test(pair) && topOf(node, at) > topOf(node, at - 1) + 1) broken.push(words.slice(Math.max(0, at - 6), at + 6));
      }
    }
    return broken;
  }

  const plainUnit = (): CardDef =>
    must(
      DEFS.find(({ type, base }) => type === "Unit" && base.text !== "" && !base.text.includes("{") && base.text.length < 60),
      "a plain unit",
    );

  /** Has the page speak `locale`, with `tag`'s sample as `def`'s words. */
  async function speakSample(tag: Sample, locale: Locale, def: CardDef): Promise<void> {
    const { name, text } = SAMPLES[tag];
    const cards = { locale, cards: { [def.id]: { name, base: text, radiant: text } } };
    await loadLanguage(locale, { sentences: {}, cards: { [locale]: () => Promise.resolve(cards) } });
    setLocaleForTests(locale, {});
    document.documentElement.lang = tag;
  }

  it("R9598000 a Thai, a Japanese, a Korean and a Vietnamese card fit", () => {
    const def = plainUnit();
    cy.viewport(1280, 700);
    for (const tag of ["th", "ja", "ko", "vi"] as const) {
      const { name } = SAMPLES[tag];
      cy.wrap(null).then(() => speakSample(tag, tag, def));
      for (const { width, clampAllowed } of FIT_BOXES) {
        cy.mount(<Faces key={`${tag}-${String(width)}`} defs={[def]} width={width} />);
        cy.get(".card-name").should("have.text", name);
        expectFacesFit([def], width, clampAllowed);
        cy.get(".card-name, .card-text").each(($part) => {
          const part = must($part[0], "a part");
          const style = getComputedStyle(part);
          const floor = LINE_FLOOR[tag] ?? 1;
          const what = `${tag} ${part.className} at ${String(width)}px`;
          expect(Number.parseFloat(style.lineHeight) / Number.parseFloat(style.fontSize), `${what}: line height`).to.be.at.least(floor - 0.01);
          if (tag === "ko") expect(brokenWords(part), `${what}: words broken over two lines`).to.deep.eq([]);
        });
        evidenceShot(`languages/${tag}-${String(width)}`);
      }
    }
  });

  for (const viewport of VIEWPORTS) {
    it(`R9598000 a dragged Thai or Vietnamese card's ghost gives each line its marks' room on a ${viewport.label}`, () => {
      const def = plainUnit();
      cy.viewport(viewport.width, viewport.height);
      for (const tag of ["th", "vi"] as const) {
        cy.wrap(null).then(() => speakSample(tag, tag, def));
        cy.mount(
          <CatalogContext.Provider key={tag} value={lookupFromDefs(CATALOG)}>
            <div className="app-shell app-shell--wide">
              <Game
                view={baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: def.id })] }) })}
                legal={[{ type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } }]}
                onAction={() => undefined}
              />
            </div>
          </CatalogContext.Provider>,
        );
        cy.get('[data-testid="hand-card-h1"]').then(($card) => {
          const held = must($card[0], "the card");
          const { left, top, width, height } = held.getBoundingClientRect();
          const [x, y] = [left + width / 2, top + height / 2];
          const at = { pointerId: 1, button: 0, bubbles: true, cancelable: true };
          held.dispatchEvent(new PointerEvent("pointerdown", { ...at, clientX: x, clientY: y }));
          window.dispatchEvent(new PointerEvent("pointermove", { ...at, clientX: x, clientY: y - 60 }));
        });
        cy.get(".drag-ghost-name").should("have.text", SAMPLES[tag].name);
        cy.get(".drag-ghost-name, .drag-ghost-text").should(($parts) => {
          expect($parts).to.have.length(2);
          for (const part of $parts.get()) {
            const style = getComputedStyle(part);
            const line = Number.parseFloat(style.lineHeight);
            const room = part.clientHeight - Number.parseFloat(style.paddingTop) - Number.parseFloat(style.paddingBottom);
            const what = `${tag} ${part.className}`;
            expect(line / Number.parseFloat(style.fontSize), `${what}: line height`).to.be.at.least(must(LINE_FLOOR[tag], tag) - 0.01);
            // It ends on a whole line: the last one is not cut through its marks.
            expect(Math.abs(room / line - Math.round(room / line)) * line, `${what}: ${String(room)}px of ${String(line)}px lines`).to.be.lessThan(1);
          }
        });
        evidenceShot(`languages/ghost-${tag}-${viewport.label}`, { capture: "viewport" });
        cy.window().then((win) => win.dispatchEvent(new PointerEvent("pointercancel", { pointerId: 1 })));
      }
    });
  }
});

describe("R9598000 the picker's list and the measure itself", () => {
  it("R9598000 the list stands inside a phone's window, each language as tall as a finger", () => {
    cy.viewport(390, 844);
    cy.mount(<TopBar />);
    cy.get("[data-testid=language-nav]").click();
    cy.get('[role="menuitemradio"]').should(($rows) => {
      expect($rows).to.have.length(SHOWN_LOCALES.length);
      for (const row of $rows.get()) {
        const box = row.getBoundingClientRect();
        expect(box.height, row.textContent ?? "").to.be.at.least(44);
        expect(box.left).to.be.at.least(0);
        expect(box.right).to.be.at.most(390);
        expect(box.bottom).to.be.at.most(844);
      }
    });
    evidenceShot("languages/picker-phone", { capture: "viewport" });
  });

  // The control: were the measure blind, every test above would pass.
  it("R9598000 the measure finds a cut word, a word past its button and one word over another", () => {
    cy.mount(
      <div id="cramped">
        <p style={{ width: 60, overflow: "hidden", whiteSpace: "nowrap" }}>A sentence with no room</p>
        <button type="button" style={{ width: 60, padding: 0, whiteSpace: "nowrap", display: "block" }}>
          A label with no room
        </button>
        <div style={{ position: "relative", height: 40 }}>
          <span style={{ position: "absolute", left: 0 }}>One word</span>
          <b style={{ position: "absolute", left: 10 }}>Another</b>
        </div>
      </div>,
    );
    cy.get("#cramped").then(($root) => {
      const found = [...roomProblems(must($root[0], "the box")).keys()];
      expect(found).to.deep.eq(["cut p", "spills button", "over span + b"]);
    });
  });
});

/** For each type, the cards whose text in a finished language is the longest of those a face prints whole, the longest name and the widest tags. */
function longestIn(words: Readonly<Record<string, { readonly name?: string; readonly base?: string }>>): CardDef[] {
  const top = (defs: readonly CardDef[], size: (def: CardDef) => number, count: number): CardDef[] =>
    [...defs].sort((a, b) => size(b) - size(a)).slice(0, count);
  const model = (def: CardDef): ReturnType<typeof faceModel> => faceModel({ defId: def.id, def, radiant: false });
  return [
    ...new Set(
      TYPES.flatMap((type) => {
        const defs = DEFS.filter((def) => def.type === type && faceText(model(def)).less !== true);
        return [
          ...top(defs, ({ id }) => words[id]?.base?.length ?? 0, 2),
          ...top(defs, ({ id, name }) => (words[id]?.name ?? name).length, 1),
          ...top(defs, (def) => model(def).tagChips.length, 1),
        ];
      }),
    ),
  ];
}

// The shipped French files, not a stretched stand-in: French runs longer than English and is on.
describe("#9673 the screens in French", () => {
  before(() => {
    cy.wrap(loadWasm(), { timeout: 30_000 });
  });

  for (const { width, clampAllowed } of FIT_BOXES) {
    it(`#9673 the longest French card of each type fits at ${String(width)} px`, () => {
      cy.viewport(1280, 1200);
      cy.wrap(null).then(() => speakFrench());
      cy.then(() => {
        const defs = longestIn(frenchCards.cards);
        const first = must(defs[0], "a card");
        const names: Readonly<Record<string, { readonly name?: string }>> = frenchCards.cards;
        cy.mount(<Faces defs={defs} width={width} />);
        cy.get(`[data-fit-box="${first.id}"] .card-name`).should("have.text", must(names[first.id]?.name, "its French name"));
        expectFacesFit(defs, width, clampAllowed);
        evidenceShot(`languages/fr-cards-${String(width)}`);
      });
    });
  }

  for (const viewport of VIEWPORTS) {
    it(`#9673 the board and the settings hold French on a ${viewport.label}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      cy.get(BOARD).should("be.visible");
      expectRoomInStretched(BOARD, speakFrench, leftInEnglish);
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/fr-board-${viewport.label}`, { capture: "viewport" });

      for (const tab of ["gameplay", "visuals", "audio"] as const satisfies readonly SettingsSectionId[]) {
        cy.wrap(null).then(() => {
          resetLocaleForTests();
        });
        cy.mount(<SettingsPanel key={tab} onClose={() => undefined} initialTab={tab} />);
        expectRoomInStretched('[role="dialog"]', speakFrench, leftInEnglish);
        expectNoHorizontalOverflow(viewport);
        evidenceShot(`languages/fr-settings-${tab}-${viewport.label}`, { capture: "viewport" });
      }
    });
  }
});

/** The finished languages whose own words are drawn below. */
const FINISHED = [
  { tag: "id", called: "Indonesian", words: indonesian, table: indonesianCards },
  { tag: "zh-TW", called: "Traditional Chinese", words: traditional, table: traditionalCards },
  { tag: "ja", called: "Japanese", words: japanese, table: japaneseCards },
  { tag: "ko", called: "Korean", words: korean, table: koreanCards },
  { tag: "vi", called: "Vietnamese", words: vietnamese, table: vietnameseCards },
  { tag: "ru", called: "Russian", words: russian, table: russianCards },
] as const;

// #9606, #9608, #9610, #9614, #9671, #10603: the finished languages' own words, for a person to look at. Only a run asked for its pictures plays these.
for (const { tag, called, words, table } of SHOTS ? FINISHED : []) {
  describe(`R9596000 the screens in ${called}`, () => {
    before(() => {
      cy.wrap(loadWasm(), { timeout: 30_000 });
    });

    // Imported whole: this server serves a lazy `.json` as a script, which Chrome refuses.
    const speak = async (): Promise<void> => {
      await loadLanguage(tag, { sentences: {}, cards: { [tag]: () => Promise.resolve(table) } });
      setLocaleForTests(tag, words);
    };

    const said: Readonly<Record<string, string>> = words;

    /** That the screen just mounted in English has as much room in `tag`; the next one is mounted in English again. */
    const expectRoom = (selector: string, viewport: (typeof VIEWPORTS)[number], shot: string): void => {
      expectRoomInStretched(selector, speak, (sentence) => (said[sentence] ?? sentence) !== sentence);
      expectNoHorizontalOverflow(viewport);
      evidenceShot(`languages/${tag}-${shot}-${viewport.label}`, { capture: "viewport" });
      cy.then(resetLocaleForTests);
    };

    const DECK_ID = "00000000-0000-4000-8000-000000000001";
    const workshopData = (cards: string[]): DecksResponse => ({
      catalogVersion: CATALOG_VERSION,
      decks: [{ id: DECK_ID, name: "Deck 1", cards, portrait: null, catalogVersion: CATALOG_VERSION, createdAt: 0, updatedAt: 0 }],
      trios: [],
      limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
    });

    for (const viewport of VIEWPORTS) {
      it(`R9596000 the board, the deck builder and the settings on a ${viewport.label}`, () => {
        cy.viewport(viewport.width, viewport.height);
        cy.mount(
          <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
            <div className="app-shell app-shell--wide">
              <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
            </div>
          </CatalogContext.Provider>,
        );
        expectRoom(BOARD, viewport, "board");

        cy.mount(
          <DeckWorkshop
            catalog={{ version: CATALOG_VERSION, cards: CATALOG }}
            collection={Object.fromEntries(DEFS.map(({ id }) => [id, 1]))}
            data={workshopData(DEFS.filter(({ set, token }) => set === "Vainglorious" && !token).slice(0, DECK_SIZE).map(({ id }) => id))}
            profileId="component-spec"
            api={{
              syncDecks: cy.stub().resolves({ decks: [], trios: [], deletedTrios: [], deletedDecks: [] }),
              importTrio: cy.stub().resolves({}),
              getDeckVersions: cy.stub().resolves({ versions: [] }),
              restoreDeckVersion: cy.stub().resolves({}),
            }}
            storage={null}
            initialOpen={{ kind: "deck", id: DECK_ID }}
          />,
        );
        cy.get(ts(DB_RESULT_COUNT)).should("be.visible");
        cy.wrap(null).then(speak);
        poolSettled();
        expectNoHorizontalOverflow(viewport);
        evidenceShot(`languages/${tag}-deckbuilder-${viewport.label}`, { capture: "viewport" });
        cy.then(resetLocaleForTests);

        for (const tab of ["gameplay", "visuals", "audio"] as const satisfies readonly SettingsSectionId[]) {
          cy.mount(<SettingsPanel key={tab} onClose={() => undefined} initialTab={tab} />);
          expectRoom('[role="dialog"]', viewport, `settings-${tab}`);
        }
      });
    }

    for (const { width, clampAllowed } of FIT_BOXES) {
      it(`R9596000 the longest cards at ${String(width)} px`, () => {
        cy.viewport(1280, 1200);
        cy.wrap(null)
          .then(speak)
          .then(() => {
            const defs = longestIn(table.cards);
            cy.mount(<Faces defs={defs} width={width} />);
            expectFacesFit(defs, width, clampAllowed);
          });
        evidenceShot(`languages/${tag}-cards-${String(width)}`);
      });
    }
  });
}
