// What changes a fight, read off the board's own views (R9952000).

import { describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { playbackOf } from "../playback.ts";
import { fightFrom, someFights } from "../test/fixtures.ts";
import { freshOf, momentsOf, type MomentKind } from "./moments.ts";

const VANILLA = "core-008";
const TUG = "battlegrounds-042";
const FALSE_POSITIVE = "felinorsvshumans-124";
const WORMHOLE = "battlegrounds-095";
const SACKED = "battlegrounds-091";
const GHOST = "battlegrounds-094";
const ANIME_ARMOR = "battlegrounds-090";

function viewsOf(fight: Parameters<typeof playbackOf>[0]): readonly PlayerView[] {
  const playback = playbackOf(fight);
  if (playback.kind !== "steps") throw new Error(playback.kind);
  return playback.views;
}
const kindsOf = (fight: Parameters<typeof playbackOf>[0]): MomentKind[] => momentsOf(viewsOf(fight)).flat().map(({ kind }) => kind);

describe("what changes a fight", () => {
  it("R9952000 a Trap that springs, at its zone", () => {
    const fight = fightFrom({
      seed: "trap",
      p1: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } }, { card: VANILLA, lane: 2, stats: { attack: 1, health: 9 } }] },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 5 } }], backrow: [{ card: FALSE_POSITIVE, lane: 4 }] },
    });
    const traps = momentsOf(viewsOf(fight)).flat().filter(({ kind }) => kind === "trap");
    expect(traps).toEqual([{ kind: "trap", by: "p2", zone: { row: "backrow", lane: 4 } }]);
  });

  it("R9952000 a Starship that launches from its pieces, where it stands", () => {
    const fight = fightFrom({
      seed: "ship",
      p1: { units: [1, 2, 3].map((lane) => ({ card: TUG, lane })) },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 3, health: 7 } }] },
    });
    const views = viewsOf(fight);
    const ship = momentsOf(views).flat().find(({ kind }) => kind === "starship");
    expect(ship).toMatchObject({ by: "p1", zone: { row: "backrow" } });
    expect(views.at(-1)?.you.backrow[(ship?.zone.lane ?? 0) - 1]).not.toBeNull();
  });

  it("R9952000 Divine Shield and Reborn, on the side and in the lane of the Unit that has them", () => {
    const seen = new Map<MomentKind, number>();
    for (const { fight } of someFights()) {
      const views = viewsOf(fight);
      momentsOf(views).forEach((moments, at) => {
        for (const { kind, by, zone } of moments) {
          seen.set(kind, (seen.get(kind) ?? 0) + 1);
          if (kind !== "shield") continue;
          const before = [views[at - 1]?.you, views[at - 1]?.opponent].find((side) => side?.player === by);
          const slot = before?.[zone.row][zone.lane - 1];
          expect(slot).toBeTruthy();
        }
      });
      const events = freshOf(views).flat();
      expect(kindsOf(fight).filter((kind) => kind === "reborn")).toHaveLength(events.filter((event) => event.type === "summoned" && event.via === "Reborn").length);
    }
    for (const kind of ["shield", "reborn", "trap", "starship"] as const) expect(seen.get(kind), kind).toBeGreaterThan(0);
  });

  it("R9952000 a Unit with Charge that strikes before the first turn, once, and no Charge after it", () => {
    const fight = fightFrom({
      seed: "charge",
      p1: { units: [1, 2].map((lane) => ({ card: VANILLA, lane, stats: { attack: 1, health: 9 } })) },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } }] },
    });
    const views = viewsOf(fight);
    const attackers = freshOf(views).flat().flatMap((event) => (event.type === "attackDeclared" ? [event.attackerId] : []));
    const charging = (ids: readonly string[]): PlayerView[] =>
      views.map((view) => {
        const charged = (side: PlayerView["you"]): PlayerView["you"] => ({
          ...side,
          units: side.units.map((unit) => (unit !== null && ids.includes(unit.instanceId) ? { ...unit, keywords: [...unit.keywords, { kind: "Charge" as const }] } : unit)),
        });
        return { ...view, you: charged(view.you), opponent: charged(view.opponent) };
      });
    const charges = (ids: readonly string[]) => momentsOf(charging(ids)).flat().filter(({ kind }) => kind === "charge");
    const [first = "", second = ""] = attackers;
    expect(second).not.toBe(first);
    expect(charges([first])).toHaveLength(1);
    expect(charges([first, second])).toHaveLength(2);
    expect(charges([second])).toHaveLength(0);
  });

  it("R10354003 a card that weakens a Unit is told on each Unit it changes, and one that only strengthens is not", () => {
    const fight = fightFrom({
      seed: "swap",
      p1: { units: [{ card: VANILLA, lane: 1, stats: { attack: 14, health: 26 } }] },
      p2: { units: [{ card: VANILLA, lane: 2, stats: { attack: 3, health: 30 } }], backrow: [{ card: WORMHOLE, lane: 1 }] },
    });
    const changed = momentsOf(viewsOf(fight)).flat().filter(({ kind }) => kind === "changed");
    expect(changed).toEqual([
      { kind: "changed", by: "p1", zone: { row: "units", lane: 1 }, change: { attack: -11, health: 0 } },
      { kind: "changed", by: "p2", zone: { row: "units", lane: 2 }, change: { attack: 11, health: 0 } },
    ]);
    const stronger = viewsOf(fight).map((view) => ({ ...view, events: view.events.map((event) => (event.type === "buffed" ? { ...event, attack: 1, health: 1 } : event)) }));
    expect(momentsOf(stronger).flat().filter(({ kind }) => kind === "changed")).toEqual([]);
  });

  it("R10354003 a hit weaker than its attacker says how much was blocked, but for the Armor a face shows", () => {
    const against = (card: string, attack: number): (number | undefined)[] => {
      const fight = fightFrom({
        seed: "blocked",
        p1: { units: [{ card: VANILLA, lane: 1, stats: { attack, health: 60 } }] },
        p2: { units: [{ card, lane: 1, stats: { attack: 1, health: 60 } }] },
      });
      return momentsOf(viewsOf(fight)).flat().flatMap(({ kind, by, amount }) => (kind === "blocked" && by === "p2" ? [amount] : []));
    };
    expect(against(ANIME_ARMOR, 9)).toEqual([8, 8]);
    expect(against(ANIME_ARMOR, 1)).toEqual([]);
    expect(against(VANILLA, 9)).toEqual([]);
  });

  it("R10354003 a Unit that stands there again, by its own text or out of a Sack, is said to once it has landed", () => {
    const returns = (fight: Parameters<typeof playbackOf>[0], kind: MomentKind): void => {
      const views = viewsOf(fight);
      const moments = momentsOf(views);
      const at = moments.findIndex((all) => all.some((moment) => moment.kind === kind));
      const back = moments[at]?.find((moment) => moment.kind === kind);
      expect(back, kind).toMatchObject({ by: "p1", zone: { row: "units", lane: 1 } });
      expect(views[at - 1]?.you.units[0] ?? views[at]?.you.units[0], kind).not.toBeNull();
      expect(moments.flat().filter((moment) => moment.kind === kind), kind).toHaveLength(1);
    };
    const brute = { units: [{ card: VANILLA, lane: 1, stats: { attack: 8, health: 60 } }] };
    returns(fightFrom({ seed: "ghost", p1: { units: [{ card: GHOST, lane: 1 }] }, p2: brute }), "back");
    returns(
      fightFrom({
        seed: "sack",
        p1: { units: [{ card: VANILLA, lane: 1, stats: { attack: 5, health: 9 } }, { card: VANILLA, lane: 2, stats: { attack: 3, health: 90 } }] },
        p2: { units: [{ card: VANILLA, lane: 2, stats: { attack: 1, health: 8 } }], backrow: [{ card: SACKED, lane: 1 }] },
      }),
      "freed",
    );
  });
});
