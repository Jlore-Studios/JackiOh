// R2803000: the audit's phone frame-time spec. At the phone particle cap with a phone viewport,
// every scene holds its mean frame time within FX_PHONE_FRAME_BUDGET_MS: the cap check, Twisting
// Nether (scaled back for the budget: fewer pull/implode particles, a softer shake, and a smaller
// vortex spiral with its mask retuned to the same visible arms), the Starship launch (R3334001: its
// cinematic), the Drone Battleship's arrival (R3336000), a Mythic takeover (fewer Mythic-burst particles, a
// softer shake, and takeover rays trimmed to the same visible disc), a board with 4 auras, and R3337003's
// Anomaly cast (its rift, flare, title card and landing). R3332001: Felinor Fiender's signature, the first,
// over the gallery's board with its three Felinors. R3389001: Classic's two heaviest signatures, In Too Deep's
// (its own abyss takeover) and BOOM! Big Max's. R3402001: the heaviest of Core's other signatures, each a
// Mythic takeover with its own art (R3402000): My Pawn's and Craft a Card's, which plan the most particles of
// the ten (its strings and its forge), and Heroic Power's, whose rotunda draws the most shapes. R3338000:
// Ceaseless Void's fold and Dice of Doom's 67.
// R3340000: a board of six moving faces (every Mythic's art moves on the board, in the six motion slots).
// R3344001: a hand with one face tilted under a pointer that keeps moving over it, its planes parallaxing
// under its glare; R3350000: the face a Mythic's, its diorama's slices parallaxing and looping, and a Mythic takeover
// flying through its diorama's slices. R3334002: a launched Starship's broadside of eight guns, at the slowest effects speed.
// R3400001: Goetzmann Game Design's and Bob's Plan's signatures, the two heaviest of Meditative+'s and Training
// Grounds', their takeovers drawing full-screen art. R3395000: Imitated Instrumentality's and Flak mk5's, the two
// heaviest of Stinkyscape 001 to 090's, the MAGI landing with their own entrances under the boots (R3407000)
// and Flak mk5's wave blooming over every enemy Unit.
// R3407000: xxFreshJack's and Alteran Reach's, the two heaviest of Stinkyscape part two's, their takeovers
// drawing their cards' own pictures full screen. R3405001: Keymaster Keenus's and Jlockeed's Headquarters',
// the two heaviest of Meditative's, the second over its own takeover's art.
// R3399000: Classic+'s two heaviest signatures (`PHONE_HEAVIEST_SIGNATURES`).
// Run: E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/fx-phone-frame.cy.tsx

import { CATALOG } from "@jackioh/cards";

import { dioramaOf } from "../../../apps/web/src/cards/art/dioramas/index.ts";
import { planAuras } from "../../../apps/web/src/fx/aura/plan.ts";
import { planTileAuras } from "../../../apps/web/src/fx/aura/tile.ts";
import { FX_CARD_TABLE } from "../../../apps/web/src/fx/cards/tables.ts";
import { FX_PARTICLE_CAP_MOBILE, FX_PHONE_FRAME_BUDGET_MS, FX_PHONE_STAGE_LAYERS, FX_SETTINGS_KEY, FX_SPEED_MIN } from "../../../apps/web/src/fx/constants.ts";
import { capacityFor } from "../../../apps/web/src/fx/director.ts";
import {
  PHONE_HEAVIEST_SIGNATURES,
  doomFixture,
  galleryBoardOf,
  galleryCardEvents,
  galleryFieldView,
  galleryHandOf,
  galleryPlayOf,
} from "../../../apps/web/src/fx/motifs/gallery.ts";
import { DEFAULT_FX_SETTINGS, setFxSettings } from "../../../apps/web/src/fx/settings.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import {
  baseView,
  card,
  dormantStarship,
  emptySide,
  faceUpBackrow,
  fullBoardView,
  unit,
  withEvents,
} from "../../../apps/web/src/test/fixtures.ts";
import { tileBoardView } from "../../../apps/web/src/test/tileBoard.ts";

type PlayerView = ReturnType<typeof fullBoardView>;
type GameEvent = Parameters<typeof withEvents>[1][number];

const PHONE = { width: 390, height: 844 };
const LAYER = '[data-testid="fx-layer"]';
const CANVAS = '[data-testid="fx-canvas"]';
const FX_DOM = '[data-testid="fx-dom"]';
const GAME = '[data-testid="game"]';
/** Long enough to cross a set piece's hold, short enough to stay mid-flight. */
const SAMPLE_MS = 2_000;
/** How many fresh mounts of a scene may be sampled before its budget is called broken (see `holdsBudget`). */
const FRAME_ATTEMPTS = 3;
/** R3344001: a pointer circles over the tilted card, one turn each CIRCLE_TURN_MS, at this share of the card's box from its middle. */
const CIRCLE_TURN_MS = 2_500;
const CIRCLE_REACH = 0.45;

/** rAF deltas over SAMPLE_MS in the browser: what the player feels, as the director's adapt loop sees it. */
function sampleFrames(): Cypress.Chainable<number[]> {
  return cy.window().then(
    (win) =>
      new Cypress.Promise<number[]>((resolve) => {
        const deltas: number[] = [];
        const start = win.performance.now();
        let last = start;
        const tick = (): void => {
          const now = win.performance.now();
          deltas.push(now - last);
          last = now;
          if (now - start < SAMPLE_MS) win.requestAnimationFrame(tick);
          else resolve(deltas);
        };
        win.requestAnimationFrame(tick);
      }),
  );
}

function mean(values: readonly number[]): number {
  return values.reduce((a, b) => a + b, 0) / Math.max(1, values.length);
}

/** A sample's mean frame time (its first delta, which runs from the sample's start, left out) and the line the log carries. */
function summary(label: string, deltas: readonly number[]): { meanMs: number; line: string } {
  const frames = deltas.slice(1);
  expect(frames.length, `${label}: frames sampled`).to.be.greaterThan(10);
  const sorted = [...frames].sort((a, b) => a - b);
  const dist = `min=${sorted[0]?.toFixed(0)} p50=${sorted[Math.floor(sorted.length / 2)]?.toFixed(0)} p90=${sorted[Math.floor(sorted.length * 0.9)]?.toFixed(0)} max=${sorted[sorted.length - 1]?.toFixed(0)}`;
  return { meanMs: mean(frames), line: `${label}: mean frame ${mean(frames).toFixed(1)}ms over ${String(frames.length)} frames [${dist}]` };
}

/**
 * R2803000: a scene holds its budget when its mean frame time is within FX_PHONE_FRAME_BUDGET_MS in any of
 * FRAME_ATTEMPTS fresh mounts. `scene` mounts the scene, waits for it to be in flight and returns a sample of it.
 * A frame time is a measurement a loaded runner inflates (a neighbour's burst, a stalled page: measured at a
 * mean of 73 ms with one 2,029 ms frame among 43, and at 75 ms with p50 43 ms, where the same scene runs at
 * about 17 ms alone), and noise only ever adds time, so the lowest of a few windows is the scene's own cost; a
 * scene that really breaks the budget breaks it in every window. Each sample is logged, as the report cites them.
 */
function holdsBudget(label: string, scene: () => Cypress.Chainable<number[]>, attempt = 1): void {
  scene().then((deltas) => {
    const { meanMs, line } = summary(label, deltas);
    cy.log(`${line} (attempt ${String(attempt)})`);
    cy.then(() => {
      Cypress.log({ name: "frame times", message: `${line} (attempt ${String(attempt)})` });
    });
    if (meanMs <= FX_PHONE_FRAME_BUDGET_MS || attempt >= FRAME_ATTEMPTS) {
      expect(meanMs, line).to.be.lessThanOrEqual(FX_PHONE_FRAME_BUDGET_MS);
      return;
    }
    holdsBudget(label, scene, attempt + 1);
  });
}

/** Mounts the board, then plays `events` over `shown`. */
function mountScene(initial: PlayerView, shown: PlayerView, events: GameEvent[]): void {
  const lookup = lookupFromDefs(CATALOG);
  const noop = (): void => undefined;
  const board = (view: PlayerView) => (
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={[]} onAction={noop} />
      </div>
    </CatalogContext.Provider>
  );
  cy.mount(board(initial)).then(({ rerender }) => {
    cy.get(LAYER).should("have.attr", "data-fx", "on");
    cy.then(() => rerender(board(withEvents(shown, events))));
  });
}

/** Every Unit on the board, as the removals of `type` a wipe streams. */
function removals(view: PlayerView, type: "destroyed" | "exiled"): GameEvent[] {
  return [...view.you.units, ...view.opponent.units].flatMap((u): GameEvent[] => {
    if (u === null) return [];
    return type === "destroyed"
      ? [{ type, instanceId: u.instanceId, defId: u.defId, owner: u.owner, controller: u.controller, attack: u.attack, maxHealth: u.maxHealth, killerId: null }]
      : [{ type, instanceId: u.instanceId, defId: u.defId, owner: u.owner }];
  });
}

describe("R2803000 the phone scenes hold the frame budget", () => {
  // A scene that changes the effects settings (the broadside's speed) has them put back after it, a failed one included.
  afterEach(() => {
    setFxSettings({ ...DEFAULT_FX_SETTINGS });
    window.localStorage.removeItem(FX_SETTINGS_KEY);
  });

  it("R2803000 the phone viewport draws at the phone particle cap", () => {
    expect(capacityFor(PHONE.width)).to.eq(FX_PARTICLE_CAP_MOBILE);
    cy.viewport(PHONE.width, PHONE.height);
    cy.window().then((win) => {
      expect(win.innerWidth).to.eq(PHONE.width);
    });
  });

  it("R2803000 Twisting Nether holds the phone frame budget mid-flight", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    const me = view.viewer;
    holdsBudget("Twisting Nether", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: me, instanceId: "fx-clear", defId: "core-088", costPaid: 4 },
        { type: "hookResolving", sourceId: "fx-clear", defId: "core-088", controller: me, hook: "cry" },
        ...removals(view, "destroyed"),
        { type: "cardResolved", player: me, instanceId: "fx-clear", defId: "core-088", permanent: false, costPaid: 4 },
      ]);
      cy.get(GAME, { timeout: 4_000 }).should("have.attr", "data-set-piece", "nether");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    cy.get(GAME).should("not.have.attr", "data-set-piece");
  });

  it("R3334001 the cinematic holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const HULL = "stinkyscape-t-dormant-starship";
    const fused = [HULL, "stinkyscape-140", "stinkyscape-141"];
    const ship = (launched: number): PlayerView =>
      baseView({
        you: emptySide("p1", {
          units: [
            null,
            null,
            null,
            null,
            launched === 0
              ? dormantStarship("p1", fused, { instanceId: "fx-ship" })
              : unit("p1", { instanceId: "fx-ship", defId: HULL, attack: 0, starship: { pieces: fused.map((defId) => ({ defId })), name: "Ember of Departure", launched } }),
          ],
        }),
        opponent: emptySide("p2"),
      });
    holdsBudget("Starship launch", () => {
      mountScene(ship(0), ship(1), [
        { type: "awakened", player: "p1", instanceId: "fx-ship", defId: HULL },
        { type: "starshipLaunched", player: "p1", instanceId: "fx-ship", defId: HULL, name: "Ember of Departure", pieces: fused },
      ]);
      cy.get(GAME, { timeout: 4_000 }).should("have.attr", "data-set-piece", "starship");
      cy.get(`${FX_DOM} [data-fx="cinematic"]`).should("exist");
      return sampleFrames();
    });
  });

  it("R3334002 an 8-gun broadside holds it", () => {
    cy.viewport(PHONE.width, PHONE.height);
    // At the slowest effects speed the broadside's eight guns stretch over the whole sample.
    cy.then(() => {
      setFxSettings({ speed: FX_SPEED_MIN });
    });
    const HULL = "stinkyscape-t-dormant-starship";
    // A Beam, a Repeater, a Cannon, a Flak gun and the four Launchers: every gun fires.
    const guns = ["stinkyscape-050", "stinkyscape-051", "stinkyscape-052", "stinkyscape-053", "stinkyscape-140", "stinkyscape-141", "stinkyscape-142", "stinkyscape-143"];
    const view = baseView({
      you: emptySide("p1", {
        units: [null, null, unit("p1", { instanceId: "fx-ship", defId: HULL, attack: 3, starship: { pieces: guns.map((defId) => ({ defId })), name: "Ember of Departure", launched: 1 } }), null, null],
      }),
      opponent: emptySide("p2", { units: [null, null, unit("p2", { instanceId: "fx-foe" }), null, null] }),
    });
    holdsBudget("8-gun broadside", () => {
      mountScene(view, view, [{ type: "attackDeclared", attackerId: "fx-ship", targetId: "fx-foe", forced: false }]);
      cy.get('[data-testid="card-fx-ship"]', { timeout: 4_000 }).should("have.attr", "data-animating", "attackDeclared");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  it("R3336000 the Drone Battleship's arrival holds the phone frame budget mid-flight", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const CORE_X = "stinkyscape-036";
    const layers = ["stinkyscape-t-meltdown-layer", "stinkyscape-t-propagation-layer", "stinkyscape-t-shield-layer"];
    const arrived = (done: boolean): PlayerView =>
      baseView({
        you: emptySide("p1", {
          units: [done ? unit("p1", { instanceId: "fx-shield", defId: layers[2], attack: 0, armor: 4, buried: 2 }) : null, null, null, null, null],
        }),
        opponent: emptySide("p2"),
      });
    holdsBudget("Drone Battleship arrival", () => {
      mountScene(arrived(false), arrived(true), [
        { type: "cardPlayed", player: "p1", instanceId: "fx-core", defId: CORE_X, costPaid: 10 },
        ...layers.map((defId, k): GameEvent => ({ type: "summoned", player: "p1", instanceId: `fx-layer-${String(k)}`, defId, row: "units", lane: 1 })),
        { type: "cardResolved", player: "p1", instanceId: "fx-core", defId: CORE_X, permanent: false, costPaid: 10 },
      ]);
      // The sample opens with the first layer's beat and runs through the other two.
      cy.get("[data-animating]", { timeout: 4_000 }).should("exist");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get(`${FX_DOM} [data-fx="shield"]`).should("not.exist");
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  it("R2803000 a Mythic takeover holds the phone frame budget mid-flight", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    holdsBudget("Mythic takeover", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: view.viewer, instanceId: "fx-yile", defId: "meditative-049", costPaid: 2 },
        { type: "summoned", player: view.viewer, instanceId: "fx-yile", defId: "meditative-049", row: "units", lane: 3 },
      ]);
      cy.get(GAME).should("have.attr", "data-takeover", "mythic");
      cy.get(`${FX_DOM} [data-fx="takeover"]`).should("have.attr", "data-look", "ai");
      cy.get(`${FX_DOM} [data-fx="takeover"] .fx-takeover-planes`).should("exist");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  it("R3345000 R3350000 a Mythic takeover with its own art holds the phone frame budget mid-flight, flying through its diorama", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    holdsBudget("Mythic takeover own art", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: view.viewer, instanceId: "fx-void", defId: "core-100", costPaid: 10 },
        { type: "summoned", player: view.viewer, instanceId: "fx-void", defId: "core-100", row: "units", lane: 2 },
      ]);
      cy.get(GAME).should("have.attr", "data-takeover", "mythic");
      cy.get(`${FX_DOM} [data-fx="takeover"] .fx-takeover-planes`).should("exist");
      // R3350000: the camera flies through Ceaseless Void's diorama, one plane a slice; R4493000: on a phone its
      // adjacent slices merge into at most FX_PHONE_STAGE_LAYERS pictures.
      cy.get(`${FX_DOM} [data-fx="takeover"] .fx-takeover-plane[data-slice]`).should(
        "have.length",
        Math.min(FX_PHONE_STAGE_LAYERS, dioramaOf("core-100")?.slices.length ?? 0),
      );
      cy.get(`${FX_DOM} [data-fx="takeover"] .fx-takeover-signature`).should("exist");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  it("R3337003 an Anomaly's cast holds the phone frame budget mid-flight", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    const me = view.viewer;
    const mine = view.you.units.flatMap((u): GameEvent[] => (u === null ? [] : [{ type: "exiled", instanceId: u.instanceId, defId: u.defId, owner: u.owner }]));
    const rocks: GameEvent[] = [1, 2, 3, 4, 5].map((lane) => ({ type: "summoned", player: me, instanceId: `fx-rock-${String(lane)}`, defId: "stinkyscape-169", row: "units", lane }));
    holdsBudget("Anomaly cast", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: me, instanceId: "fx-anomaly", defId: "stinkyscape-t-anomaly-found", costPaid: 4 },
        { type: "boardReplaced", player: me, anomaly: "AT" },
        ...mine,
        ...rocks,
        { type: "cardResolved", player: me, instanceId: "fx-anomaly", defId: "stinkyscape-t-anomaly-found", permanent: false, costPaid: 4 },
      ]);
      cy.get(GAME, { timeout: 4_000 }).should("have.attr", "data-set-piece", "anomaly");
      cy.get(`${FX_DOM} [data-fx="rift"]`).should("exist");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  it("R3332001 Felinor Fiender's signature holds the phone frame budget mid-flight", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const FIENDER = "core-092";
    const entry = FX_CARD_TABLE.get(FIENDER);
    const play = entry === undefined ? null : galleryPlayOf(FIENDER, entry);
    if (play === null) throw new Error("Felinor Fiender has no gallery play");
    const board = galleryBoardOf(FIENDER, fullBoardView());
    holdsBudget("Felinor Fiender's signature", () => {
      mountScene(board, galleryFieldView(FIENDER, board), galleryCardEvents(FIENDER, play, board, 1));
      cy.get(GAME).find("[data-animating]").should("exist");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
  });

  // R3395000: Stinkyscape 001 to 090's two heaviest by burst particles (fx/cards/stinkyscape/signatures.test.ts
  // HEAVIEST): Imitated Instrumentality's cast, each MAGI landing with its own entrance under its boot
  // (R3407000), and Flak mk5's Activate sweeping every enemy Unit. Neither takes over the board.
  for (const [defId, name] of [
    ["stinkyscape-018", "Imitated Instrumentality"],
    ["stinkyscape-061", "Flak mk5"],
  ] as const) {
    it(`R3395000 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${defId} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        cy.get(GAME).find("[data-animating]").should("exist");
        cy.get(CANVAS).should("exist");
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  // R3400001: the group's two heaviest, its Mythic Spells with full-screen art over their takeovers.
  for (const [defId, name, look] of [
    ["traininggrounds-040", "Goetzmann Game Design", "napkin"],
    ["meditativeplus-001", "Bob's Plan", "summit"],
  ] as const) {
    it(`R3400001 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${defId} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        if (look === undefined) cy.get(`${FX_DOM} [data-fx="figure"]`).should("exist");
        else {
          cy.get(GAME).should("have.attr", "data-takeover", "mythic");
          cy.get(`${FX_DOM} [data-fx="takeover"] .takeover-art`).should("have.attr", "data-look", look);
        }
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  // R3405001: Meditative's two heaviest, the signatures whose gallery play plans the most cues: Keymaster
  // Keenus's keys turning in their locks, and Jlockeed's Headquarters' convoy after its takeover's full-screen art.
  for (const { defId, name, look } of [
    { defId: "meditative-065", name: "Keymaster Keenus", look: undefined },
    { defId: "meditative-097-9", name: "Jlockeed's Headquarters", look: "fortress" },
  ] as const) {
    it(`R3405001 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${defId} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        if (look === undefined) cy.get(`${FX_DOM} [data-fx="figure"]`).should("exist");
        else {
          cy.get(GAME).should("have.attr", "data-takeover", "mythic");
          cy.get(`${FX_DOM} [data-fx="takeover"] .takeover-art`).should("have.attr", "data-look", look);
        }
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  for (const [defId, name] of [
    ["classic-090", "In Too Deep"],
    ["classic-080", "BOOM! Big Max"],
  ] as const) {
    it(`R3389001 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${name} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        cy.get(GAME).find("[data-animating]").should("exist");
        cy.get(CANVAS).should("exist");
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  // R3399000: Classic+'s two heaviest signatures, by the particles their gallery plays plan (PHONE_HEAVIEST_SIGNATURES).
  for (const defId of PHONE_HEAVIEST_SIGNATURES) {
    it(`R3399000 ${defId}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${defId} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${defId}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        cy.get(GAME).find("[data-animating]").should("exist");
        cy.get(CANVAS).should("exist");
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  // R3402001: Core's two heaviest by particles, and Heroic Power's rotunda, the most shapes of its art.
  for (const [defId, name] of [
    ["core-096", "My Pawn"],
    ["core-099", "Craft a Card"],
    ["core-098", "Heroic Power"],
  ] as const) {
    it(`R3402001 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${name} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        // Over the board with the card still in the hand, as /dev/fx plays it, where a Spell's takeover lands.
        mountScene(galleryHandOf(defId, board, 1), galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        cy.get(GAME).should("have.attr", "data-takeover", "mythic");
        // R3402000: its own scene, a drawing in its takeover's art layer (R3399002).
        cy.get(`${FX_DOM} [data-fx="takeover"] .takeover-art .takeover-art-drawing`).should("exist");
        cy.get(CANVAS).should("exist");
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  // R3407000: Stinkyscape part two's two heaviest: a Mythic Unit's and a Mythic Field Spell's, each its takeover
  // over its card's own picture, its own entrance and its text's beat.
  for (const [defId, name, look] of [
    ["stinkyscape-109", "xxFreshJack", "freshJack"],
    ["stinkyscape-148", "Alteran Reach", "alteran"],
  ] as const) {
    it(`R3407000 ${name}'s signature holds the phone frame budget mid-flight`, () => {
      cy.viewport(PHONE.width, PHONE.height);
      const entry = FX_CARD_TABLE.get(defId);
      const play = entry === undefined ? null : galleryPlayOf(defId, entry);
      if (play === null) throw new Error(`${defId} has no gallery play`);
      const board = galleryBoardOf(defId, fullBoardView());
      holdsBudget(`${name}'s signature`, () => {
        mountScene(board, galleryFieldView(defId, board), galleryCardEvents(defId, play, board, 1));
        cy.get(GAME).should("have.attr", "data-takeover", "mythic");
        cy.get(`${FX_DOM} [data-fx="takeover"]`).should("have.attr", "data-look", look);
        cy.get(`${FX_DOM} [data-fx="takeover"] img.fx-takeover-art`).should("exist");
        return sampleFrames();
      });
      cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    });
  }

  it("R3338000 Ceaseless Void holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    const me = view.viewer;
    holdsBudget("Ceaseless Void", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: me, instanceId: "fx-void", defId: "core-100", costPaid: 0 },
        { type: "hookResolving", sourceId: "fx-void", defId: "core-100", controller: me, hook: "cry" },
        ...removals(view, "exiled"),
        { type: "cardResolved", player: me, instanceId: "fx-void", defId: "core-100", permanent: true, costPaid: 0 },
      ]);
      cy.get(GAME, { timeout: 4_000 }).should("have.attr", "data-set-piece", "voidFold");
      cy.get(`${FX_DOM} [data-fx="setPiece"]`).should("have.attr", "data-shape", "fold");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    cy.get(GAME).should("not.have.attr", "data-set-piece");
  });

  it("R3338000 Dice of Doom's 67 holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    const me = view.viewer;
    holdsBudget("Dice of Doom's 67", () => {
      mountScene(view, view, [
        { type: "cardPlayed", player: me, instanceId: "fx-doom", defId: "stinkyscape-154", costPaid: 0 },
        ...doomFixture(view, "fx-doom", me, "jackpot"),
        { type: "cardResolved", player: me, instanceId: "fx-doom", defId: "stinkyscape-154", permanent: false, costPaid: 0 },
      ]);
      cy.get(GAME, { timeout: 4_000 }).should("have.attr", "data-set-piece", "diceOfDoom");
      cy.get(`${FX_DOM} [data-fx="roll"]`).should("have.attr", "data-look", "doom");
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
    cy.get("[data-animating]", { timeout: 10_000 }).should("not.exist");
    cy.get(GAME).should("not.have.attr", "data-set-piece");
  });

  it("R3340000 a board of six moving faces holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    // The fixture's opponent already fields Ceaseless Void, a Mythic; five Mythic Units of ours make the six faces whose art moves.
    const view = fullBoardView();
    const MYTHICS = ["meditative-049", "stinkyscape-006", "stinkyscape-074", "stinkyscape-086", "stinkyscape-109"];
    view.you.units = MYTHICS.map((defId) => unit("p1", { defId }));
    holdsBudget("Six moving faces", () => {
      mountScene(view, view, []);
      cy.get('[data-art-motion="animated"]', { timeout: 4_000 }).should("have.length", 6);
      cy.get('[data-art-motion="animated"] [data-art-moving="true"]').should("have.length", 6);
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
  });

  it("R3344001 R3350000 a hand with one turning diorama holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    // A Mythic leads the hand, so its face has depth; the pointer circles over it for the whole sample, so the face
    // tilts, its diorama's slices shift (R3350000: in place of the four planes, their loops running in its slot) and its
    // glare moves on every frame. R3343001: a Mythic's Default is its Full art, which has depth; a Legendary's is Extended
    // art, which keeps to one picture (R3344000), and this scene wears no picks.
    const TILTED = "hand-card-fx-tilt";
    const view = fullBoardView();
    const hand = [
      card({ instanceId: "fx-tilt", defId: "core-100", cost: 3 }),
      card({ instanceId: "fx-hand-2", defId: "core-019", cost: 3, radiant: true }),
      card({ instanceId: "fx-hand-3", defId: "core-055", cost: 0 }),
      card({ instanceId: "fx-hand-4", defId: "core-077", cost: 6 }),
    ];
    const shown: PlayerView = { ...view, you: { ...view.you, hand } };
    holdsBudget("A hand with one tilted face", () => {
      mountScene(shown, shown, []);
      cy.get(`[data-testid="${TILTED}"] .cf[data-diorama="true"] .cf-plane[data-slice]`).should("have.length", (dioramaOf("core-100")?.slices.length ?? 1) - 1);
      let stop = (): void => undefined;
      cy.get(`[data-testid="${TILTED}"]`).then(($card) => {
        const element = $card[0] as HTMLElement;
        const win = element.ownerDocument.defaultView as Window & typeof globalThis;
        let frame = 0;
        let running = true;
        const circle = (time: number): void => {
          if (!running) return;
          const box = element.getBoundingClientRect();
          const angle = (2 * Math.PI * time) / CIRCLE_TURN_MS;
          element.dispatchEvent(
            new win.PointerEvent("pointermove", {
              bubbles: true,
              pointerType: "mouse",
              clientX: box.left + box.width * (0.5 + CIRCLE_REACH * Math.cos(angle)),
              clientY: box.top + box.height * (0.5 + CIRCLE_REACH * Math.sin(angle)),
            }),
          );
          frame = win.requestAnimationFrame(circle);
        };
        element.dispatchEvent(new win.PointerEvent("pointerenter", { pointerType: "mouse" }));
        frame = win.requestAnimationFrame(circle);
        stop = () => {
          running = false;
          win.cancelAnimationFrame(frame);
        };
      });
      cy.get(`[data-testid="${TILTED}"] .cf`).should("have.attr", "data-tilt", "on");
      return sampleFrames().then((deltas) => {
        stop();
        return deltas;
      });
    });
    // Still tilted by the last pose until the pointer leaves, then back to level.
    cy.get(`[data-testid="${TILTED}"]`).then(($card) => {
      $card[0]?.dispatchEvent(new Event("pointerleave"));
    });
    cy.get(`[data-testid="${TILTED}"] .cf`).should("not.have.attr", "data-tilt");
  });

  it("R2803000 a board with 4 auras holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = fullBoardView();
    view.you.backrow = [
      faceUpBackrow("p1", { defId: "core-014", type: "Field Spell" }),
      faceUpBackrow("p1", { defId: "classic-042", type: "Field Spell" }),
      faceUpBackrow("p1", { defId: "classic-075", type: "Field Spell" }),
      faceUpBackrow("p1", { defId: "meditative-040", type: "Field Spell" }),
      faceUpBackrow("p1", { defId: "core-084", type: "Trap", radiant: true }),
    ];
    expect(planAuras(view, new Map()).map((aura) => aura.defId)).to.have.length(4);
    holdsBudget("Four auras", () => {
      mountScene(view, view, []);
      cy.get(`[data-aura-look]`, { timeout: 4_000 }).should("have.length.greaterThan", 0);
      cy.get(CANVAS).should("exist");
      return sampleFrames();
    });
  });

  it("R3342000 a full board of tile auras holds the phone frame budget", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const view = tileBoardView();
    expect(planTileAuras(view)).to.have.length(20);
    holdsBudget("Twenty tile auras", () => {
      mountScene(view, view, []);
      cy.get(".tile-aura", { timeout: 4_000 }).should("have.length", 20);
      return sampleFrames();
    });
  });
});
