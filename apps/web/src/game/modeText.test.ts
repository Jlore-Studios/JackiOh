// #2646: a short choice's options are choice cards, and a choice card's text is its option's detail
// (modeText.ts). A Choose one whose option has no words in MODE_TEXT would draw a card that says nothing,
// so these hold the map to every option, whatever its list's length (#8460: a Heroic card declares its four
// options and Mighty, five, yet the picker offers the four as choice cards, and a long list's rows show the
// detail too):
// the ones the card scripts declare, which crates/tools/tests/export_card_modes.rs writes into
// cardModes.json, and the ones an engine prompt asks as a card resolves, built at run time and so
// listed here by hand, each from its script.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import { SHIPPED_SETS } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import vi from "../i18n/vi.json";
import zhCN from "../i18n/zh-CN.json";
import CARD_MODES from "./cardModes.json";
import { MIGHTY_OPTION } from "./contract.ts";
import { MODE_TEXT, RADIANT_MODE_TEXT, modeText } from "./modeText.ts";

type Face = "base" | "radiant";

const NUMBER_WORD = "once|twice|zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty";
const RAW_X_MULTIPLIER = new RegExp(
  String.raw`\b(?:\d+(?:X|\s+times?\s+X)|(?:${NUMBER_WORD})(?:\s+times?)?\s+X)\b`,
  "gi",
);

type Declared = Partial<Record<Face, readonly (readonly string[])[]>>;

/** The card scripts' declared Choose ones, by card and face, `kept` those of its past versions alone; `"//"` says where the file comes from. */
const DECLARED = CARD_MODES as unknown as Readonly<Record<string, string | (Declared & { kept?: Declared })>>;

/** A Choose one the picker draws as another picker: a number pad (R247) or the direction arrows (R14). */
function drawnOtherwise(options: readonly string[]): boolean {
  return options.every((option) => /^\d+$/.test(option)) || options.every((option) => option === "left" || option === "right");
}

/** Every option of `lists` that a choice card would draw with no words: `"<id> <face> <option>"`. */
function wordless(id: string, face: Face, lists: readonly (readonly string[])[]): string[] {
  return lists
    .filter((options) => !drawnOtherwise(options))
    .flatMap((options) => options.filter((option) => modeText(id, option, face === "radiant").detail === undefined).map((option) => `${id} ${face} ${option}`));
}

/**
 * The options an engine Choose one offers (`choose_mode`), by the card asking and its faces. Each is
 * the script's or the subsystem's own list, the whole of what it may offer.
 */
const ENGINE_MODES: readonly { id: string; faces: readonly Face[]; options: readonly string[] }[] = [
  // crates/cards/src/scripts/classic/c008_pickle.rs: DISCARD, EXILE, DRAW.
  { id: "classic-008", faces: ["base", "radiant"], options: ["discard", "exile", "draw"] },
  // crates/cards/src/scripts/core/c051_kys_private_tutor.rs: TypeOption, then BracketOption.
  { id: "core-051", faces: ["base", "radiant"], options: ["Spell", "Unit", "Field Spell", "Trap"] },
  { id: "core-051", faces: ["base", "radiant"], options: ["0-1", "2", "3", "4+"] },
  // crates/engine/src/subsystems/hero_power.rs: `discover_power` offers three of the fourteen names (R3134002, R3551002).
  {
    id: "core-098",
    faces: ["base", "radiant"],
    options: ["recruit", "draw", "ping", "burn", "rush", "felinor", "discover", "stitching", "armor", "insect", "brainstorm", "pluck", "tricks", "endTimes"],
  },
  // crates/engine/src/subsystems/field_craft.rs: field_names (R9663071). The two Discovers of effects after it are
  // worded by the view, not MODE_TEXT (R10005000): fieldCraft.real.test.tsx holds all eleven, in both languages.
  { id: "vaingloriousplus-014", faces: ["base", "radiant"], options: ["The River", "Base Walls", "The Fountain"] },
  // crates/cards/src/scripts/meditative/c054_money_machine.rs: the Cry's declared print (R3551001).
  { id: "meditative-054", faces: ["base", "radiant"], options: ["coin", "warhero"] },
  // crates/cards/src/scripts/core/c065_masochism_mask.rs: base_options, radiant_options ("lose" and its `loss`).
  { id: "core-065", faces: ["base"], options: ["exile bottom", "lose 3", "summon Spikey Pillow"] },
  { id: "core-065", faces: ["radiant"], options: ["nothing", "exile bottom", "lose 3", "summon Spikey Pillow"] },
  // crates/cards/src/scripts/core/c082_kys_trial.rs: three of SHIPPED_SETS.
  { id: "core-082", faces: ["base", "radiant"], options: SHIPPED_SETS },
  // crates/cards/src/scripts/meditative/c085_playtester.rs: v0.5.2's BUFF, NERF, kept for its replays.
  { id: "meditative-085", faces: ["base", "radiant"], options: ["Book of Buff", "Book of Nerf"] },
  // crates/cards/src/scripts/stinkyscape/c148_1_edge_of_the_universe.rs: DRAW, LOSS.
  { id: "stinkyscape-148-1", faces: ["radiant"], options: ["Draw", "Loss"] },
  // crates/engine/src/subsystems/ky_test.rs: KY_TEST_DIFFICULTIES.
  { id: "classicplus-042", faces: ["base", "radiant"], options: ["Easy", "Medium", "Hard"] },
  // crates/cards/src/scripts/stinkyscape/c018_1_melchior.rs: three of RANDOM_KEYWORD_POOL (config.rs), the base Discover of v0.5.11r and before, kept for its replays (R3142001).
  {
    id: "stinkyscape-018-1",
    faces: ["base"],
    options: ["Taunt", "Rush", "First Strike", "Flying", "Ranged", "Poisonous", "Reborn", "Divine Shield", "Windfury", "Cleave", "Deft", "Lifesteal", "Pierce", "Trample"],
  },
  // crates/engine/src/subsystems/papaya.rs: cells `x,y` (`cell_option`), corners and middle, and PAPAYA_DONE.
  { id: "classicplus-062", faces: ["base", "radiant"], options: ["0,0", "2,1", "4,3", "done"] },
];

describe("declared numbers in mode words", () => {
  it("a card with params uses placeholders for its X multipliers", () => {
    const violations = ([
      ["base", MODE_TEXT],
      ["radiant", RADIANT_MODE_TEXT],
    ] as const).flatMap(([face, map]) =>
      Object.entries(map).flatMap(([id, options]) =>
        CATALOG[id]?.params === undefined
          ? []
          : Object.entries(options).flatMap(([option, text]) =>
              Object.values(text).flatMap((words) =>
                (words.match(RAW_X_MULTIPLIER) ?? []).map(() => `${id} ${face} ${option}: ${words}`),
              ),
            ),
      ),
    );

    expect(violations).toEqual([]);
    expect("{heal}X".match(RAW_X_MULTIPLIER), "a declared-number placeholder is allowed").toBeNull();
    expect("X".match(RAW_X_MULTIPLIER), "plain X is allowed").toBeNull();
    expect("X plus 1".match(RAW_X_MULTIPLIER), "the fixed X plus 1 form is allowed").toBeNull();
    expect("4X".match(RAW_X_MULTIPLIER)).toEqual(["4X"]);
    expect("3 times X".match(RAW_X_MULTIPLIER)).toEqual(["3 times X"]);
    expect("twice X".match(RAW_X_MULTIPLIER)).toEqual(["twice X"]);
    expect("four times X".match(RAW_X_MULTIPLIER)).toEqual(["four times X"]);
  });
});

describe("#2646 every short choice card has its words", () => {
  it("#2646 #8460 every declared Choose one, at any length, has MODE_TEXT's words", () => {
    const missing = Object.entries(DECLARED).flatMap(([id, faces]) =>
      typeof faces === "string" ? [] : (["base", "radiant"] as const).flatMap((face) => wordless(id, face, faces[face] ?? [])),
    );
    expect(missing).toEqual([]);
    // The export is read, and holds the cards it should: Pocket Chaos's three on both faces.
    expect(DECLARED["core-087"]).toMatchObject({ base: [["health", "board", "library"]] });
    // R711000: every visited option's label and detail has a zh-CN entry, on both faces.
    const untranslated = Object.entries(DECLARED).flatMap(([id, faces]) =>
      typeof faces === "string"
        ? []
        : (["base", "radiant"] as const).flatMap((face) =>
            (faces[face] ?? []).flatMap((options) =>
              !drawnOtherwise(options)
                ? options.flatMap((option) => {
                    const text = modeText(id, option, face === "radiant");
                    const words = text.detail === undefined ? [text.label] : [text.label, text.detail];
                    return words.filter((word) => !Object.hasOwn(zhCN, word)).map((word) => `${id} ${face} ${option}: ${word}`);
                  })
                : [],
            ),
          ),
    );
    expect(untranslated).toEqual([]);
  });

  it("R10803000 every option a kept version declares has words", () => {
    const kept = Object.entries(DECLARED).flatMap(([id, faces]) =>
      typeof faces === "string" ? [] : (["base", "radiant"] as const).map((face) => ({ id, face, lists: faces.kept?.[face] ?? [] })),
    );
    expect(kept.flatMap(({ id, face, lists }) => wordless(id, face, lists))).toEqual([]);
    const untranslated = kept.flatMap(({ id, face, lists }) =>
      lists
        .filter((options) => !drawnOtherwise(options))
        .flatMap((options) => options.flatMap((option) => Object.values(modeText(id, option, face === "radiant"))))
        .filter((word) => !Object.hasOwn(zhCN, word))
        .map((word) => `${id} ${face}: ${word}`),
    );
    expect(untranslated).toEqual([]);
    // The export lists them: Profe Yates's three, which today's script does not declare.
    expect(DECLARED["stinkyscapeplus-004"]).toMatchObject({ kept: { base: [["overwhelm", "wolfsMaw", "ironMandate"]] } });
    // A past version's id takes its card's name for the option, on either face, and no detail, whose numbers are today's.
    expect(modeText("stinkyscapeplus-004@v0.6.6h", "wolfsMaw")).toEqual({ label: "Wolf's Maw" });
    expect(modeText("vainglorious-191@v0.9.5r", "None", true)).toEqual({ label: "None" });
  });

  it("#8460 a Heroic card's options each say what they do, as its text prints them", () => {
    // Lyra (VG #106): the picker had drawn `ArcanePassage` and three more with no words under them.
    const heroic = DECLARED["vainglorious-106"];
    expect(heroic).toMatchObject({ base: [["arcanePassage", "principalArcanum", "imperialSigil", "brightBulwark", MIGHTY_OPTION]] });
    for (const radiant of [false, true]) {
      expect(modeText("vainglorious-106", "arcanePassage", radiant)).toEqual({ label: "Arcane Passage", detail: "Move this to any zone." });
      // A number stays the card's placeholder here, filled from the card as the picker draws it (Prompt.test.tsx).
      expect(modeText("vainglorious-106", "brightBulwark", radiant).detail).toBe("For {bulwarkTurns|turn|turns}, the Units in the 8 zones around this are Vanilla.");
    }
    // Every Heroic card's option is a line of its printed text, "<label>: <detail>", so none is left wordless.
    const heroes = Object.entries(DECLARED).flatMap(([id, faces]) =>
      typeof faces === "string" ? [] : (faces.base ?? []).filter((options) => options.includes(MIGHTY_OPTION)).map((options) => [id, options] as const),
    );
    expect(heroes.length).toBeGreaterThanOrEqual(7);
    const unprinted = heroes.flatMap(([id, options]) =>
      options
        .filter((option) => option !== MIGHTY_OPTION)
        .filter((option) => {
          const text = modeText(id, option);
          // The words set a quote in curly marks where the catalog's text has straight ones.
          const line = `${text.label}: ${text.detail ?? ""}`.replace(/[“”]/gu, '"');
          return !(CATALOG[id]?.base.text ?? "").split("\n").includes(line);
        })
        .map((option) => `${id} ${option}`),
    );
    expect(unprinted).toEqual([]);
  });

  it("#2646 every option an engine Choose one offers has MODE_TEXT's words", () => {
    const missing = ENGINE_MODES.flatMap(({ id, faces, options }) => faces.flatMap((face) => options.flatMap((option) => (modeText(id, option, face === "radiant").detail === undefined ? [`${id} ${face} ${option}`] : []))));
    expect(missing).toEqual([]);
    // R711000: every engine-offered option's label and detail has a zh-CN entry, on both faces (Heroic Power's 14 among them).
    const untranslated = ENGINE_MODES.flatMap(({ id, faces, options }) =>
      faces.flatMap((face) =>
        options.flatMap((option) => {
          const text = modeText(id, option, face === "radiant");
          const words = text.detail === undefined ? [text.label] : [text.label, text.detail];
          return words.filter((word) => !Object.hasOwn(zhCN, word)).map((word) => `${id} ${face} ${option}: ${word}`);
        }),
      ),
    );
    expect(untranslated).toEqual([]);
  });

  it("R711000 Heroic Power's prompt names each power as its Chinese face does", () => {
    const faces = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../../../crates/cards/chinese.json"), "utf8")) as Record<
      string,
      { base: string; radiant: string }
    >;
    const heroic = faces["core-098"];
    expect(heroic).toBeDefined();
    if (heroic === undefined) throw new Error("core-098 has no entry in crates/cards/chinese.json");
    // Each base power's dictionary name is printed on the card's Chinese face, so the prompt and the card agree.
    const base = [
      "Expedition Map",
      "Life Tap",
      "Ping",
      "Steady Shot",
      "Ranching",
      "Cat Cafe",
      "Witness Value",
      "Stitching",
      "Armor Up",
      "Die Insect",
      "KY Brainstorm",
      "Pluck",
      "Terminus Tricks",
      "End Times",
    ];
    for (const name of base) {
      const shown: unknown = zhCN[name as keyof typeof zhCN];
      expect(typeof shown, `no zh-CN entry for Heroic Power "${name}"`).toBe("string");
      expect(heroic.base, `Heroic Power "${name}" reads differently on its Chinese face`).toContain(shown as string);
    }
    // The Radiant face renames Armor Up to Tank Up (R3134002); its name agrees the same way.
    const tankUp: unknown = zhCN["Tank Up"];
    expect(typeof tankUp, 'no zh-CN entry for Heroic Power "Tank Up"').toBe("string");
    expect(heroic.radiant, 'Heroic Power "Tank Up" reads differently on its Radiant Chinese face').toContain(tankUp as string);
  });

  it("#9614 an option is named in Vietnamese as its card's Vietnamese face names it", () => {
    // A review found Pluck offered as "plucking feathers" where the card says "picking fruit".
    const read = (path: string): unknown => JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../../../crates", path), "utf8"));
    const { cards, sentences } = read("cards/languages/vi.json") as { cards: Record<string, Record<Face, string>>; sentences: Record<string, string> };
    const words: Readonly<Record<string, string>> = vi;
    // A name opens its line, after a power's cost or "Choose one: ", so "Tận Thế" is not found inside "Thời Khắc Tận Thế".
    const names = (text: string, name: string) =>
      text.split("\n").some((line) => [line, line.replace(/^\(.+?\) /u, ""), line.replace(/^.*?(Choose one|Chọn một): /u, "")].some((rest) => rest.startsWith(`${name}:`)));
    expect(names("({endTimes}) Thời Khắc Tận Thế: Khám Phá.", "Tận Thế")).toBe(false);
    expect(names("({endTimes}) Thời Khắc Tận Thế: Khám Phá.", "Thời Khắc Tận Thế")).toBe(true);
    // A word other screens share: the stat Attack.
    const shared = ["meditative-022 Attack"];
    const named = (["base", "radiant"] as const).flatMap((face) =>
      Object.keys(MODE_TEXT).flatMap((id) =>
        Object.keys({ ...MODE_TEXT[id], ...RADIANT_MODE_TEXT[id] })
          .map((option) => modeText(id, option, face === "radiant").label)
          .filter((label) => names(CATALOG[id]?.[face].text ?? "", label) && !shared.includes(`${id} ${label}`))
          .map((label) => ({ id, face, label })),
      ),
    );
    expect(named.filter(({ id }) => id === "core-098")).toHaveLength(28);
    expect(named.filter(({ id }) => id === "vainglorious-190")).toHaveLength(8);
    expect(named.filter(({ id, face, label }) => !names(cards[id]?.[face] ?? "", words[label] ?? label))).toEqual([]);
    // The power Heroic Power rolled prints its title from the card file's own sentences.
    const powers = Object.values(read("shared/data/power-words.json") as Record<string, { title: string; radiantTitle: string }>);
    const titles = powers.flatMap(({ title, radiantTitle }) => [title, radiantTitle]);
    expect(titles.filter((title) => sentences[title] !== words[title])).toEqual([]);
  });

  it("#2646 an option nobody wrote words for still has none, so the tests above can fail", () => {
    expect(modeText("core-087", "no-such-option").detail).toBeUndefined();
    expect(modeText(undefined, "health").detail).toBeUndefined();
  });
});
