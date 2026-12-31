// R9260002: what a Battlegrounds face prints.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { CardFace } from "../cards/index.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { bgConstants, bgContent } from "./content.ts";
import { bgFace } from "./face.ts";
import { card } from "./test/fixtures.ts";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

const TRAINER = "bg-personal-trainer";
const PLAIN = "bg-spikey-steven";

function face(id: string, changes: Parameters<typeof card>[1] = {}) {
  const made = bgFace(card(id, changes));
  if (made === null) throw new Error(`${id} has no face`);
  return made;
}

describe("R9260002 a Battlegrounds face", () => {
  it("R9260002 prints the entry's words, stats and tier on its card's art", () => {
    const entry = bgContent().units[TRAINER];
    const made = face(TRAINER, { attack: 2, health: 2 });
    expect(made).toMatchObject({ defId: entry?.def, tier: entry?.tier, radiant: false });
    expect(made.text.full).toBe(entry?.text);
    expect(made.stats).toMatchObject({ attack: 2, health: 2 });
    // A Unit's portrait on the table prints the cost, so the tier is that too (tierGem.css).
    expect(made.cost).toEqual({ value: String(entry?.tier), text: String(entry?.tier), tone: "base", alt: null });
    expect(made.tagChips.map((chip) => chip.full)).toEqual(["Human"]);
    const { container } = render(<CardFace face={made} />);
    const gem = container.querySelector(".cost-gem");
    expect(gem?.getAttribute("data-tier")).toBe(String(entry?.tier));
    expect(gem?.getAttribute("data-cost")).toBeNull();
    expect(gem?.querySelector('[role="img"]')?.getAttribute("aria-label")).toBe(`Tier ${String(entry?.tier)}`);
  });

  it("R9260002 a Radiant copy wears the Radiant face: its words, and its entry's stats times the crate's factor", () => {
    const entry = bgContent().units[TRAINER];
    const made = bgFace({ id: TRAINER, radiant: true });
    expect(made).toMatchObject({ radiant: true });
    expect(made?.text.full).toBe(entry?.radiantText);
    expect(made?.stats).toMatchObject({ attack: (entry?.attack ?? 0) * bgConstants().radiantFactor });
  });

  it("R9260002 what a Unit gained shows over what it prints", () => {
    const made = face(TRAINER, { attack: 9, health: 9, keywords: [{ kind: "Taunt" }] });
    expect(made.stats).toMatchObject({ attack: 9, health: 9 });
    expect(made.gained).toContainEqual({ kind: "Taunt" });
  });

  it("R9255002 a Vanilla Unit prints that its text is gone, and keeps its tribes and what it gained", () => {
    const made = face("bg-ravager", { attack: 7, health: 8, vanilla: true, tribes: ["Human"], keywords: [{ kind: "Taunt" }] });
    expect(made.vanilla).toBe(true);
    expect(made.text.full).not.toContain("destroys");
    expect(made.keywords.map((keyword) => keyword.kind)).toEqual(["Taunt"]);
    expect(made.glossary.map((entry) => entry.id)).toEqual(["Vanilla", "Taunt", "Human"]);
    expect(made.glossary.find(({ id }) => id === "Vanilla")?.rule).toContain("all it gained");
    expect(made.tagChips.map((chip) => chip.full)).toEqual(["Human"]);
  });

  it("R9252000 a Unit prints what it was Equipped with, and the tribes that gave it", async () => {
    const host = { tribes: ["Human", "Felinor"] as const, worn: ["bg-sentient-cat-ears", "bg-keymaster-keenus"] };
    const made = face(PLAIN, { ...host, tribes: [...host.tribes] });
    expect(made.tagChips.map((chip) => chip.full)).toEqual(["Human", "Felinor"]);
    expect(made.text.full).toBe("Equipped with Sentient Cat Ears, Keymaster Keenus.");
    await setLocale("zh-CN");
    expect(face(PLAIN, { ...host, tribes: [...host.tribes] }).text.full).toBe("已装备通灵猫耳，钥匙大师。");
  });

  it("R9254006 a Unit prints the Death a tavern spell gave it", async () => {
    const hat = { will: "bg-scandalous-top-hat" };
    expect(face(PLAIN, hat).text.full).toBe("Death: Get a Scandalous Top Hat.");
    await setLocale("zh-CN");
    expect(face(PLAIN, hat).text.full).toBe("亡语：获得一张出格高礼帽。");
  });

  it("R9252001 a number the shop has raised is printed as it stands", () => {
    const words = (radiant: boolean, grown?: number): string =>
      face("bg-gatling-pea", { radiant, ...(grown === undefined ? {} : { grown: { damage: grown } }) }).text.full;
    expect(words(false)).not.toContain("now");
    expect(words(false, 3)).toMatch(/\nIts damage is now 4\.$/u);
    expect(words(true, 4)).toMatch(/\nIts damage is now 6\.$/u);
  });

  it("R9965002 a card that grows the Starship prints what that has by now, in both languages", async () => {
    const grown = { starshipAttack: 4, starshipHealth: 0 };
    expect(face(PLAIN, { grown }).text.full).toBe("Your Starship has +4/+0.");
    await setLocale("zh-CN");
    expect(face(PLAIN, { grown }).text.full).toBe("你的星舰拥有+4/+0。");
  });

  it("R9948000 a Unit says it is Flexible on its line of keywords, in both languages", async () => {
    const lines = (id: string): string[] => face(id).text.full.split("\n");
    const flexible = Object.values(bgContent().units).filter((unit) => unit.extraKeywords?.some(({ kind }) => kind === "Flexible") === true);
    expect(flexible.length).toBeGreaterThan(10);
    for (const { id } of flexible) expect(lines(id)[0]?.split(", "), id).toContain("Flexible");
    await setLocale("zh-CN");
    for (const { id } of flexible) {
      expect(lines(id)[0]?.split("，"), id).toContain("灵活");
      expect(face(id).text.full, id).not.toMatch(/[a-z]{3}/u);
    }
  });

  it("R9944001 Charge says what it does in this mode, in both languages", async () => {
    const rule = (): string | undefined => face("bg-ravager").glossary.find((entry) => entry.id === "Charge")?.rule;
    expect(rule()).toBe("Attacks at the start of combat");
    await setLocale("zh-CN");
    expect(rule()).toBe("在战斗开始时攻击");
  });

  it("R9264002 a Starship Piece is explained as the mode plays it, in both languages", async () => {
    const rule = (): string | undefined => face("bg-more-padding").glossary.find((entry) => entry.id === "Starship Piece")?.rule;
    expect(rule()).toContain(`${String(bgConstants().starshipPieces)} or more launch as your Starship`);
    expect(rule()).not.toContain("Dormant");
    await setLocale("zh-CN");
    expect(rule()).toContain("一半的攻击力和生命值");
  });

  it("R9947000 a Field Trap and a Trap each say how long they last, in both languages", async () => {
    const said = (id: string, term: string): string | undefined => face(id).glossary.find((entry) => entry.id === term)?.rule;
    for (const entry of Object.values(bgContent().backrow)) {
      if (entry.kind === "fieldTrap") expect(said(entry.id, "Field Trap"), entry.id).toContain("until you replace it. It springs once in a fight");
      else expect(said(entry.id, "Field Trap"), entry.id).toBeUndefined();
      if (entry.kind === "trap") expect(said(entry.id, "Trap"), entry.id).toContain("for your next fight, even if nothing sets it off");
      else expect(said(entry.id, "Trap"), entry.id).toBeUndefined();
    }
    await setLocale("zh-CN");
    expect(said("bg-tesla", "Field Trap")).toContain("重新布置");
    expect(said("bg-explosive-trap", "Trap")).toContain("下一场战斗");
  });

  it("R9947000 a Field Trap prints what its number is at its player's tavern tier", () => {
    const words = (id: string, tier?: number, radiant = false): string =>
      face(id, { radiant, ...(tier === undefined ? {} : { grown: { tavernTier: tier } }) }).text.full;
    expect(words("bg-motion-sensor")).toContain("2 damage per tavern tier");
    expect(words("bg-motion-sensor")).not.toContain("now");
    expect(words("bg-motion-sensor", 3)).toMatch(/\nThat is 6 now\.$/u);
    expect(words("bg-motion-sensor", 3, true)).toMatch(/\nThat is 12 now\.$/u);
    expect(words("bg-intern-stimmy", 3)).toMatch(/\nThat is \+3\/\+3 now\.$/u);
    expect(words("bg-mana-well", 3), "it has no such number").not.toContain("now");
  });

  it("R9260002 a tribe the card game has no tag for is a chip like any other", () => {
    const [fleet] = Object.values(bgContent().units).filter((unit) => unit.tribes?.includes("Fleet"));
    expect(face(fleet?.id ?? "").tagChips.map((chip) => chip.full)).toEqual(fleet?.tribes);
  });

  it("R9946000 shows one All chip in place of five", () => {
    const five = ["Human", "Felinor", "Plagiarized", "Fleet", "Beast"] as const;
    const chips = face("bg-tatches-the-totem", { tribes: [...five] }).tagChips.map((chip) => chip.full);
    expect(chips).toEqual(["All"]);
  });

  it("R9260002 every card of the pool has a face, both of a Unit's, in both languages", async () => {
    const { units, spells, backrow } = bgContent();
    const all = [...Object.values(units), ...Object.values(spells), ...Object.values(backrow)];
    for (const locale of ["en", "zh-CN"] as const) {
      await setLocale(locale);
      for (const entry of all) {
        for (const radiant of [false, true]) {
          const made = bgFace({ id: entry.id, radiant });
          expect(made, entry.id).toMatchObject({ defId: entry.def, tier: entry.tier });
          if (locale === "zh-CN" && made !== null && made.text.full !== "") expect(made.text.full, entry.id).toMatch(/\p{Script=Han}/u);
        }
      }
    }
    expect(all.length).toBeGreaterThan(60);
  });

  it("R9260002 words that are the card's own read as the card's do in Chinese", async () => {
    const entry = bgContent().spells["bg-new-wraps"];
    if (entry === undefined) throw new Error("no spell");
    expect(entry.text).toBe(CATALOG[entry.def]?.base.text);
    await setLocale("zh-CN");
    expect(bgFace({ id: entry.id, radiant: false })?.name).toMatch(/\p{Script=Han}/u);
  });

  it("R9253004 a Carnivorous Cube says what it ate", async () => {
    const cube = "bg-carnivorous-cube";
    const words = bgContent().units[cube]?.text ?? "";
    expect(face(cube).text.full).toBe(words);
    expect(face(cube, { eaten: { id: PLAIN } }).text.full).toBe(`${words}\nAte Spikey Steven.`);
    expect(face(cube, { eaten: { id: PLAIN, radiant: true } }).text.full).toBe(`${words}\nAte a Radiant Spikey Steven.`);
    await setLocale("zh-CN");
    expect(face(cube, { eaten: { id: PLAIN } }).text.full.split("\n").at(-1)).toMatch(/^吞噬了.*\p{Script=Han}/u);
  });

  it("R9260002 a Trap its player may not see has no face", () => {
    expect(bgFace({ radiant: false })).toBeNull();
    expect(face(PLAIN).tier).toBe(1);
  });
});

describe("R10022000 a Battlegrounds face's marks", () => {
  it("R10022000 a shop face marks stats against the entry, Radiant or not", () => {
    // Boulderfist Ogre is 4/6 here and 6/7 in 1v1 (Radiant 8/12 and 18/21).
    const tones = (attack: number, health: number, radiant = false): (string | null | undefined)[] => {
      const { container } = render(<CardFace face={face("bg-boulder-fist-ogre", { attack, health, radiant })} />);
      const read = ["attack", "health"].map((stat) => container.querySelector(`[data-face-${stat}]`)?.getAttribute("data-tone"));
      cleanup();
      return read;
    };
    expect(tones(4, 6)).toEqual(["base", "base"]);
    expect(tones(5, 7)).toEqual(["buffed", "buffed"]);
    expect(tones(3, 5)).toEqual(["reduced", "reduced"]);
    expect(tones(8, 12, true)).toEqual(["base", "base"]);
    expect(tones(9, 13, true)).toEqual(["buffed", "buffed"]);
    expect(tones(7, 11, true)).toEqual(["reduced", "reduced"]);
  });
});
