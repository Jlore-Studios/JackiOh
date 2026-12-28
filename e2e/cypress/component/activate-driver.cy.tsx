// The end-to-end driver's hands on an ability (support/tutorial.ts, `performThroughUi`), on a board whose legal
// targets are fixed. The client sends an activation once one candidate is left (R384), so an ability with one legal
// target is played by the press alone, and its target may be off the board before the driver looks for it: spec 65
// met that by chance, in a Clear all puzzle (#9761).
// Run: pnpm --dir e2e test:component --spec cypress/component/activate-driver.cy.tsx

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, ActivationView, PlayerView } from "@jackioh/shared";
import { useLayoutEffect, useState, type ReactElement } from "react";

import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { baseView, emptySide, unit } from "../../../apps/web/src/test/fixtures.ts";
import { activateId, cardId, ts } from "../../support/testids.ts";
import { performThroughUi, type PracticeHandleLike } from "../../support/tutorial.ts";

type Activate = Extract<ActionBody, { type: "activate" }>;

const PING: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 1, usable: true };
const SPENT: ActivationView = { ...PING, usesLeft: 0, usable: false, reason: "that ability has already been used this turn" };

const lookup = lookupFromDefs(CATALOG);

const pingAt = (instanceId: string): Activate => ({
  type: "activate",
  instanceId: "pinger",
  ability: "ping",
  targets: [{ pick: "instance", instanceId }],
});

/** The pinger facing `foes`. */
function boardOf(foes: readonly string[], ping: ActivationView): PlayerView {
  const pinger = unit("p1", { instanceId: "pinger", defId: "classicplus-076-1", params: { damage: 3 }, activations: [ping] });
  const lanes = Array.from({ length: 5 }, (_, lane) => {
    const instanceId = foes[lane];
    return instanceId === undefined ? null : unit("p2", { instanceId });
  });
  return baseView({
    you: emptySide("p1", { units: [pinger, null, null, null, null] }),
    opponent: emptySide("p2", { units: lanes }),
  });
}

/** Stands in for the worker: an action sent spends the ability and takes its target off the board. */
function Table({ foes, onSent }: { foes: readonly string[]; onSent: (body: ActionBody) => void }): ReactElement {
  const [gone, setGone] = useState<string | null>(null);
  const view = boardOf(
    foes.filter((id) => id !== gone),
    gone === null ? PING : SPENT,
  );
  // No dependency list: the handle holds each render's view, set before the browser paints it.
  useLayoutEffect(() => {
    const handle: PracticeHandleLike = {
      snapshot: () => Promise.reject(new Error("this board has no worker")),
      aiSeat: "p2",
      thinking: false,
      view,
    };
    (window as unknown as { __jackiohPractice?: PracticeHandleLike }).__jackiohPractice = handle;
  });
  return (
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <Game
          view={view}
          legal={gone === null ? foes.map(pingAt) : []}
          onAction={(body) => {
            onSent(body);
            const target = body.type === "activate" ? body.targets?.[0] : undefined;
            if (target?.pick === "instance") setGone(target.instanceId);
          }}
        />
      </div>
    </CatalogContext.Provider>
  );
}

/** Has the driver ping `target` on a board of `foes`, and checks that this alone was sent. */
function drives(foes: readonly string[], target: string): void {
  const sent: ActionBody[] = [];
  cy.mount(<Table foes={foes} onSent={(body) => sent.push(body)} />);
  // The driver reads the page's view at once, so the board is up first.
  cy.get(ts(activateId("pinger"))).should("have.attr", "data-legal", "true");
  performThroughUi(pingAt(target));
  cy.get(ts(cardId(target))).should("not.exist");
  cy.then(() => {
    expect(sent, "the actions sent").to.deep.eq([pingAt(target)]);
  });
}

describe("#9761 the end-to-end driver plays an ability from its control", () => {
  beforeEach(() => {
    cy.viewport(1280, 720);
  });

  afterEach(() => {
    delete (window as unknown as { __jackiohPractice?: PracticeHandleLike }).__jackiohPractice;
  });

  it("plays an ability with one legal target, which the press sends at once", () => {
    drives(["foe"], "foe");
  });

  it("picks the target of an ability with two", () => {
    drives(["other", "foe"], "foe");
  });
});
