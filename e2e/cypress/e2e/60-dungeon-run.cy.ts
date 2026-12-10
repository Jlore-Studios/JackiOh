// 60 — the dungeon run (issue #6288; SPEC §15, R4733000): on the e2e build with no server, open `/dungeon`,
// start a run from a typed seed, step onto its first fight, then leave that fight's report held beside the
// kept run, the way a finished fight does before Continue. A reload applies the held win once (the run
// stands on its reward, then its map after a pack) and a held loss ends the run, settling its history and
// progress, which a second reload finds on the device.
//
// The reports are held, not played out: a whole game against the AI would make the spec long and tie it
// to one deal, and `FightScreen.test.tsx` covers the fight's own report. The run itself is started through
// the screens and never written by hand, so its stored shape stays the store's. Daily only, as every spec
// outside scripts/shard-specs.mjs's SMOKE.

import {
  DUNGEON_HELD_KEY,
  DUNGEON_HISTORY_KEY,
  DUNGEON_PROGRESS_KEY,
  DUNGEON_RUN_KEY,
  DUNGEON_STORAGE_VERSION,
} from "../../../apps/web/src/dungeon/config.ts";
import { fightTestid } from "../../../apps/web/src/dungeon/fight/testids.ts";
import { dungeonMapTestid } from "../../../apps/web/src/dungeon/map/testids.ts";
import { dungeonTestid } from "../../../apps/web/src/dungeon/testids.ts";
import type { RunAction } from "../../../apps/web/src/wire/generated/RunAction.ts";
import type { RunFile } from "../../../apps/web/src/wire/generated/RunFile.ts";
import { ts } from "../../support/testids.ts";

/** Mirrors `paths.dungeon` in apps/web/src/net/navigate.ts. */
const DUNGEON = "/dungeon";

/** The worker loads the engine, the card scripts and the AI before the fight's first board. */
const BOOT_TIMEOUT = 60_000;

/** A seed is `RUN_SEED_LENGTH` (crates/run/src/config.rs) capital letters; these two are that long. */
const WON_SEED = "QWERTY";
const LOST_SEED = "ZYXWVU";

/** The first fight stands on the map's first row. */
const FIRST_ROW = 0;

/** The counts the held reports carry; any the run accepts, as `store.test.ts` holds them. */
const WON_FIGHT: RunAction = { type: "fightOver", won: true, hp: 20, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 };
const LOST_FIGHT: RunAction = { type: "fightOver", won: false, hp: 0, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 };

type StoredRun = { v: number; file: RunFile };
type StoredProgress = { v: number; embers: number };
type StoredHistory = { v: number; runs: { seed?: string; won?: boolean }[] };

function stored<T>(key: string): Cypress.Chainable<T | null> {
  return cy.window({ log: false }).then((win) => {
    const raw = win.localStorage.getItem(key);
    return cy.wrap<T | null>(raw === null ? null : (JSON.parse(raw) as T), { log: false });
  });
}

/** The kept run's log as the run folded it: each `go` and `fightOver` the device holds. */
function storedLog(): Cypress.Chainable<RunAction[]> {
  return stored<StoredRun>(DUNGEON_RUN_KEY).then((run) => {
    expect(run?.v).to.equal(DUNGEON_STORAGE_VERSION);
    return cy.wrap(run?.file.log ?? [], { log: false });
  });
}

/** A device's reload shows the start screen with the kept run offered; Continue enters it. */
function continueKeptRun(): void {
  cy.get(ts(dungeonTestid.saved), { timeout: BOOT_TIMEOUT }).should("be.visible");
  cy.get(ts(dungeonTestid.continueRun)).click();
}

/** Start the sandbox run from the typed seed and step onto its first fight, leaving the fight's column behind. */
function startOnFirstFight(seed: string): void {
  cy.visit(DUNGEON);
  cy.get(ts(dungeonTestid.start), { timeout: BOOT_TIMEOUT }).should("be.visible");
  cy.get(ts(dungeonTestid.seedTyped)).check();
  cy.get(ts(dungeonTestid.seedInput)).should("have.attr", "maxlength", String(seed.length)).type(seed);
  cy.get(ts(dungeonTestid.seedValue)).should("contain.text", seed);
  cy.get(ts(dungeonTestid.seedError)).should("not.exist");
  // The first preset deck fills the starting deck; the run refuses an empty one.
  cy.get(`${ts(dungeonTestid.presets)} [data-testid^="dungeon-preset-"]`).first().click();
  cy.get(ts(dungeonTestid.setupRefusal)).should("not.exist");
  cy.get(ts(dungeonTestid.startRun)).should("be.enabled").click();

  // The map's first row: every node is a fight (an elite is one) and every one is live. The nodes overlap
  // on a narrow map, each covering the one before it, so the last is the one a click reaches.
  cy.get(ts(dungeonMapTestid.map), { timeout: BOOT_TIMEOUT }).should("be.visible");
  cy.get(`${ts(dungeonMapTestid.mapGraph)} [data-live="true"]`)
    .filter(`[data-testid^="dungeon-run-map-node-${String(FIRST_ROW)}-"]`)
    .last()
    .click();
  cy.get(ts(fightTestid.screen), { timeout: BOOT_TIMEOUT }).should("exist");
  storedLog().then((log) => {
    expect(log).to.have.length(1);
    expect(log[0]?.type).to.equal("go");
    const go = log[0];
    expect(go?.type === "go" ? go.col : null, "the fight's column").to.be.a("number");
    cy.wrap(go?.type === "go" ? go.col : 0).as("col");
  });
}

/** R4733000: the finished fight's report, held beside the kept run and keyed to the fight it names. */
function holdReport(action: RunAction): void {
  cy.get<number>("@col").then((col) => {
    cy.window().then((win) => {
      win.localStorage.setItem(DUNGEON_HELD_KEY, JSON.stringify({ row: FIRST_ROW, col, action }));
    });
  });
}

describe("60 Dungeon run — a typed seed, a held win and a held loss, kept over reloads", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("starts from a typed seed, applies a held win once and walks the reward back to the map", () => {
    startOnFirstFight(WON_SEED);
    stored<StoredRun>(DUNGEON_RUN_KEY).then((run) => {
      expect(run?.file.setup.seed).to.equal(WON_SEED);
    });
    // Nothing is stored as history or held yet: a run in progress settles neither.
    stored<unknown>(DUNGEON_HISTORY_KEY).should("equal", null);
    stored<unknown>(DUNGEON_HELD_KEY).should("equal", null);

    holdReport(WON_FIGHT);
    cy.reload();
    continueKeptRun();

    // The held win is applied on load: the fight is over, the run stands on its reward, and the hold is gone.
    cy.get(ts(dungeonMapTestid.reward), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts(fightTestid.screen)).should("not.exist");
    stored<unknown>(DUNGEON_HELD_KEY).should("equal", null);
    storedLog().then((log) => {
      expect(log.map((action) => action.type)).to.deep.equal(["go", "fightOver"]);
      expect(log[1]).to.deep.equal(WON_FIGHT);
    });

    // Reloaded again: it is applied once, and the run still waits on the same reward.
    cy.reload();
    continueKeptRun();
    cy.get(ts(dungeonMapTestid.reward), { timeout: BOOT_TIMEOUT }).should("be.visible");
    storedLog().then((log) => {
      expect(log.map((action) => action.type)).to.deep.equal(["go", "fightOver"]);
    });

    // The reward: a dropped relic is left if one is offered, then the first pack's cards are kept.
    cy.get(ts(dungeonMapTestid.reward)).then(($reward) => {
      if ($reward.find(ts(dungeonMapTestid.artifactLeave)).length > 0) {
        cy.get(ts(dungeonMapTestid.artifactLeave)).click();
      }
    });
    cy.get(ts(dungeonMapTestid.pack(0))).click();
    cy.get(ts(dungeonMapTestid.packScreen)).should("be.visible");
    cy.get(ts(dungeonMapTestid.packScreen)).then(($pack) => {
      if ($pack.find(ts(dungeonMapTestid.packTear)).length > 0) {
        cy.get(ts(dungeonMapTestid.packTear)).click();
      }
    });
    cy.get(ts(dungeonMapTestid.packCounter)).invoke("text").then((counter) => {
      // The counter reads "{kept} of {keep} kept".
      const keep = Number(/of (\d+) kept/u.exec(counter)?.[1]);
      expect(keep, `the pack's count in "${counter}"`).to.be.greaterThan(0);
      cy.get('[data-testid^="dungeon-run-pack-card-"]').then(($cards) => {
        expect($cards.length).to.be.at.least(keep);
        for (let index = 0; index < keep; index += 1) {
          cy.wrap($cards[index]).click();
        }
      });
      cy.get(ts(dungeonMapTestid.packCounter)).should("contain.text", `${String(keep)} of ${String(keep)} kept`);
    });
    cy.get(ts(dungeonMapTestid.packKeep)).should("be.enabled").click();

    // The map is back, the player stands on the node the win left, and the next row is live.
    cy.get(ts(dungeonMapTestid.map), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts(dungeonMapTestid.mapCurrent)).should("exist");
    cy.get<number>("@col").then((col) => {
      cy.get(ts(dungeonMapTestid.mapNode(FIRST_ROW, col))).should("have.attr", "data-walked", "true");
    });
    storedLog().then((log) => {
      // A dropped relic, if one was offered, was left: `takeArtifact` sits between the report and the pack.
      const kinds = log.map((action) => action.type);
      expect(kinds.slice(0, 2)).to.deep.equal(["go", "fightOver"]);
      expect(kinds.slice(-2)).to.deep.equal(["openPack", "keep"]);
    });
    stored<unknown>(DUNGEON_HELD_KEY).should("equal", null);

    // The run stands over a reload: the saved run is offered and its map is the same.
    cy.reload();
    continueKeptRun();
    cy.get(ts(dungeonMapTestid.map), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get<number>("@col").then((col) => {
      cy.get(ts(dungeonMapTestid.mapNode(FIRST_ROW, col))).should("have.attr", "data-walked", "true");
    });
  });

  it("ends the run on a held loss and keeps its history and progress over reloads", () => {
    startOnFirstFight(LOST_SEED);
    holdReport(LOST_FIGHT);
    cy.reload();

    // A finished run opens on its run-over screen, with no Continue.
    cy.get(ts(dungeonMapTestid.runOver), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts(dungeonMapTestid.endSeed)).should("contain.text", LOST_SEED);
    cy.get(ts(dungeonMapTestid.endScore)).should("be.visible");
    stored<unknown>(DUNGEON_HELD_KEY).should("equal", null);

    stored<StoredHistory>(DUNGEON_HISTORY_KEY).then((history) => {
      expect(history?.v).to.equal(DUNGEON_STORAGE_VERSION);
      expect(history?.runs).to.have.length(1);
      expect(history?.runs[0]).to.include({ seed: LOST_SEED, won: false });
    });
    stored<StoredProgress>(DUNGEON_PROGRESS_KEY).then((progress) => {
      expect(progress?.v).to.equal(DUNGEON_STORAGE_VERSION);
      expect(progress?.embers).to.be.a("number");
      cy.wrap(progress?.embers).as("storedEmbers");
    });

    // The finished run is settled and no longer kept, so it is not offered again.
    stored<unknown>(DUNGEON_RUN_KEY).should("equal", null);

    // Reloaded twice: the start screen offers no run to continue, and the one history record and the
    // progress the loss settled stand, unchanged.
    for (let load = 0; load < 2; load += 1) {
      cy.reload();
      cy.get(ts(dungeonTestid.start), { timeout: BOOT_TIMEOUT }).should("be.visible");
      cy.get(ts(dungeonTestid.saved)).should("not.exist");
      cy.get<number>("@storedEmbers").then((embers) => {
        cy.get(ts(dungeonTestid.embers)).should("contain.text", String(embers));
        stored<StoredProgress>(DUNGEON_PROGRESS_KEY).then((progress) => {
          expect(progress?.embers).to.equal(embers);
        });
      });
      stored<StoredHistory>(DUNGEON_HISTORY_KEY).then((history) => {
        expect(history?.runs).to.have.length(1);
        expect(history?.runs[0]).to.include({ seed: LOST_SEED, won: false });
      });
      stored<unknown>(DUNGEON_HELD_KEY).should("equal", null);
    }
  });
});
