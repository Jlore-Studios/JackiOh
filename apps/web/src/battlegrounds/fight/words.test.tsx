// The words on a fight's board (R9952002): the mode's own, for cards that go by the card game's ids.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardView } from "@jackioh/shared";

import { liveFace } from "../../game/faces.ts";
import { bgContent } from "../content.ts";
import { bgFace, bgLookup } from "../face.ts";
import { playbackOf } from "../playback.ts";
import { fightFrom } from "../test/fixtures.ts";
import { withHeld } from "./held.tsx";

afterEach(cleanup);

/** As the engine lists a card on a side of the board. */
const listed = (defId: string, radiant: boolean): CardView => ({ instanceId: "c1", defId, radiant, cost: 1 }) as unknown as CardView;

describe("the words on a fight's board", () => {
  it("R9952002 every card of the mode reads as in the shop, in each language, with its catalog card's art", () => {
    const { units, backrow } = bgContent();
    for (const locale of ["en", "zh-CN"] as const) {
      const lookup = bgLookup(locale);
      for (const entry of [...Object.values(units), ...Object.values(backrow)]) {
        for (const radiant of [false, true]) {
          const info = lookup(entry.def, radiant);
          if (info === undefined) throw new Error(entry.id);
          const shop = bgFace({ id: entry.id, radiant }, locale);
          const face = liveFace(info, listed(entry.def, radiant), {}, locale);
          expect(face.name, entry.id).toBe(shop?.name);
          expect(face.text.full, entry.id).toBe(shop?.text.full);
          expect(face.glossary.map(({ rule }) => rule), entry.id).toEqual(expect.arrayContaining(shop?.glossary.map(({ rule }) => rule) ?? []));
          expect(face.tagChips, entry.id).toEqual(shop?.tagChips);
          expect({ tier: face.tier, cost: face.cost }, entry.id).toEqual({ tier: shop?.tier, cost: shop?.cost });
          expect(face.defId).toBe(entry.def);
        }
      }
    }
  });

  it("R9952002 a card the mode has no entry for reads as its own", () => {
    const { units, backrow, spells } = bgContent();
    const known = new Set([units, backrow, spells].flatMap((kind) => Object.values(kind).map(({ def }) => def)));
    const other = Object.keys(CATALOG).find((id) => !known.has(id));
    if (other === undefined) throw new Error("the mode has every card");
    expect(bgLookup("en")(other, false)?.def).toEqual(CATALOG[other]);
  });
});

describe("a card that holds a Unit", () => {
  it("R10354004 a Sack names the Unit in it and shows its picture, and a card that holds none reads as it did", () => {
    const playback = playbackOf(
      fightFrom({
        seed: "sack",
        p1: { units: [{ card: "core-008", lane: 1, stats: { attack: 5, health: 9 } }, { card: "core-032", lane: 2, stats: { attack: 3, health: 90 } }] },
        p2: { units: [{ card: "core-008", lane: 2, stats: { attack: 1, health: 30 } }], backrow: [{ card: "battlegrounds-091", lane: 1 }] },
      }),
    );
    if (playback.kind !== "steps") throw new Error(playback.kind);
    const cards = bgLookup("en");
    const lookup = withHeld(cards, playback.views);
    const event = playback.views.flatMap(({ events }) => events).find(({ type }) => type === "held");
    if (event?.type !== "held") throw new Error("no Sack");
    const info = lookup("battlegrounds-091-1", false);
    if (info === undefined) throw new Error("no Sack's face");
    const sack = { ...listed("battlegrounds-091-1", false), instanceId: event.holderId };
    const name = cards(event.defId, false)?.name ?? "";
    const said = liveFace(info, sack, {}, "en").grants.map(({ full }) => full);
    expect(said).toContain(`${name} is in this. It gets out with all its Health.`);
    const { container } = render(info.badge?.(sack) ?? null);
    expect(container.querySelector<HTMLElement>(".bg-held")?.dataset["held"]).toBe(event.defId);

    const empty = { ...sack, instanceId: "another" };
    expect(liveFace(info, empty, {}, "en").grants).toEqual(liveFace(cards("battlegrounds-091-1", false) ?? info, empty, {}, "en").grants);
    expect(info.badge?.(empty)).toBeNull();
    expect(withHeld(cards, playback.views.slice(0, 1))).toBe(cards);
  });
});
