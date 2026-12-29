// R10019000: the Heroic ability's pop-up, from the opponent's side, in a browser: it lies inside a phone
// and a desktop screen, takes no pointer, and on a phone stands clear of the card the showcase holds up.
// The fixture shows the opponent playing VG #96.1 The Last Hero, normally and Mighty, under reduced motion,
// where each pop-up holds on its own timer. The pictures are taken with `--expose shots=1`.
// Run: pnpm --dir e2e test:component --spec cypress/component/heroic-popup.cy.tsx

import { useEffect, useState, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView } from "@jackioh/shared";

import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { showcaseTestid } from "../../../apps/web/src/game/showcase/constants.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { fullBoardView, withEvents } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const HERO = "vainglorious-096-1";
const OPTIONS = ["verdantAria", "starlightSonata", "ironRequiem", "staticLullaby"] as const;
const SIZES = [
  { label: "phone", width: 360, height: 740 },
  { label: "desktop", width: 1280, height: 720 },
];
/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;
/** Long enough for four still pop-ups, each held 1.8 s. */
const POPUP_TIMEOUT_MS = 12_000;
const LOOKUP = lookupFromDefs(CATALOG);

function events(mighty: boolean): GameEvent[] {
  const options = mighty ? OPTIONS : OPTIONS.slice(0, 1);
  return [
    { type: "cardPlayed", player: "p2", instanceId: "hero", defId: HERO, costPaid: 4 },
    ...options.map(
      (option): GameEvent => ({ type: "heroicOption", player: "p2", instanceId: "hero", defId: HERO, option, ...(mighty ? { mighty: true } : {}) }),
    ),
  ];
}

/** The opponent's turn as p1 sees it, the play arriving after the first paint. */
function Play({ before, after }: { before: PlayerView; after: PlayerView }): ReactElement {
  const [view, setView] = useState(before);
  useEffect(() => {
    const next = setTimeout(() => setView(after), 0);
    return () => clearTimeout(next);
  }, [after]);
  return <Game view={view} legal={[]} onAction={() => undefined} />;
}

function mount(mighty: boolean): void {
  const base = { ...fullBoardView(), active: "p2" as const };
  const turn: GameEvent = { type: "turnStarted", player: "p2", turn: base.turn };
  const before = withEvents(base, [turn]);
  const after = withEvents(base, [turn, ...events(mighty)]);
  cy.mount(
    <CatalogContext.Provider value={LOOKUP}>
      <div className="app-shell app-shell--wide">
        <Play before={before} after={after} />
      </div>
    </CatalogContext.Provider>,
  );
}

/** The pop-up showing `option`: inside the screen, click-through, and clear of the showcased card. */
function fits(option: string, size: (typeof SIZES)[number]): void {
  cy.get(`${ts(showcaseTestid.heroic)}[data-option="${option}"]`, { timeout: POPUP_TIMEOUT_MS }).should(($popup) => {
    const popup = must($popup[0], "pop-up");
    const box = rectOf(popup);
    expect(box.left, "left edge").to.be.at.least(-EPSILON);
    expect(box.top, "top edge").to.be.at.least(-EPSILON);
    expect(box.right, "right edge").to.be.at.most(size.width + EPSILON);
    expect(box.bottom, "bottom edge").to.be.at.most(size.height + EPSILON);
    expect(popup.scrollHeight, "every word shows").to.be.at.most(popup.clientHeight + 1);
    expect(getComputedStyle(popup).pointerEvents, "takes no pointer").to.equal("none");
    const card = popup.ownerDocument.querySelector<HTMLElement>(ts(showcaseTestid.face));
    if (size.label === "phone" && card !== null) expect(overlaps(box, rectOf(card)), "covers the showcased card").to.equal(false);
  });
  cy.get(ts(showcaseTestid.heroic)).should("have.length", 1);
}

beforeEach(() => {
  writeSettings({ reduceMotion: true });
});

afterEach(() => {
  __resetSettingsForTests();
});

describe("R10019000 the opponent's Heroic pop-up", () => {
  for (const size of SIZES) {
    it(`R10019000 a normal play's fits the ${size.label}`, () => {
      cy.viewport(size.width, size.height);
      mount(false);
      fits(OPTIONS[0], size);
      evidenceShot(`heroic-popup/${size.label}/normal`, { capture: "viewport", overwrite: true });
    });

    it(`R10019000 each pop-up of a Mighty play fits the ${size.label}, in order`, () => {
      cy.viewport(size.width, size.height);
      mount(true);
      OPTIONS.forEach((option, index) => {
        fits(option, size);
        cy.get(ts(showcaseTestid.heroicMighty)).should("be.visible");
        evidenceShot(`heroic-popup/${size.label}/mighty-${String(index + 1)}`, { capture: "viewport", overwrite: true });
      });
    });
  }
});
