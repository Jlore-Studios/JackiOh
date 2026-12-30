// What changes a fight, read off the board's own views (R9952000).

import { describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { playbackOf } from "../playback.ts";
import { fightFrom, someFights } from "../test/fixtures.ts";
import { freshOf, momentsOf, type MomentKind } from "./moments.ts";

const VANILLA = "core-008";
const TUG = "battlegrounds-042";
const FALSE_POSITIVE = "felinorsvshumans-124";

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

  it("R10317002 a Unit that acts as the fight starts, with each Unit it reaches, a Divine Shield's too", () => {
    const own = { card: "battlegrounds-035", lane: 3 };
    const shielded = (lane: number) => ({ card: VANILLA, lane, stats: { attack: 1, health: 20 }, keywords: [{ kind: "Divine Shield" as const }] });
    // Battlegrounds #35, Twin Tyrant: "Start of combat: Deal 4 damage to 2 random enemy Units."
    const views = viewsOf(fightFrom({ seed: "start", p1: { units: [own] }, p2: { units: [shielded(1), shielded(4)] } }));
    const starts = momentsOf(views).flatMap((moments, at) => moments.filter(({ kind }) => kind === "start").map((moment) => ({ ...moment, at })));
    expect(starts).toEqual([
      {
        kind: "start",
        at: 1,
        by: "p1",
        zone: { row: "units", lane: 3 },
        hits: expect.arrayContaining([1, 4].map((lane) => ({ by: "p2", zone: { row: "units", lane } }))),
      },
    ]);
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
});
