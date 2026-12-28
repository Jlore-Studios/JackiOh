// #9761: the specs' driver plays an ability as the page takes it (support/tutorial.ts, `performThroughUi`). The page
// sends an ability at the press when one legal target is left, and that target may be gone from the next view; with two
// it waits for the pick. The puzzles' spec meets the first only by chance, so both are played here.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, ActivationView, PlayerView, Selection } from "@jackioh/shared";
import { useState } from "react";
import Game from "../../../apps/web/src/game/Game.tsx";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import { testid } from "../../../apps/web/src/game/contract.ts";
import { __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { baseView, emptySide, unit } from "../../../apps/web/src/test/fixtures.ts";
import { performThroughUi } from "../../support/tutorial.ts";

const lookup = lookupFromDefs(CATALOG);
const CASTER = "caster";
const TARGET = "target";
const OTHER = "other";
const PING: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 1, usable: true };

type Ping = Extract<ActionBody, { type: "activate" }>;

function ping(instanceId: string): Ping {
  const target: Selection = { pick: "instance", instanceId };
  return { type: "activate", instanceId: CASTER, ability: "ping", targets: [target] };
}

function board(enemies: readonly string[], activation: ActivationView): PlayerView {
  const lanes = [0, 1, 2, 3, 4].map((lane) => {
    const instanceId = enemies[lane];
    return instanceId === undefined ? null : unit("p2", { instanceId });
  });
  return baseView({
    you: emptySide("p1", {
      units: [unit("p1", { instanceId: CASTER, defId: "classicplus-076-1", params: { damage: 3 }, activations: [activation] }), null, null, null, null],
    }),
    opponent: emptySide("p2", { units: lanes }),
  });
}

/** The board, whose ability kills its target: the next view holds neither the target nor a use left. */
function Table({ enemies, sent }: { enemies: readonly string[]; sent: ActionBody[] }) {
  const [killed, setKilled] = useState<string | null>(null);
  const alive = enemies.filter((id) => id !== killed);
  const view = board(alive, killed === null ? PING : { ...PING, usesLeft: 0, usable: false });
  return (
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <Game
          view={view}
          legal={killed === null ? alive.map(ping) : []}
          onAction={(action) => {
            sent.push(action);
            if (action.type !== "activate") return;
            const target = action.targets?.[0];
            if (target?.pick === "instance") setKilled(target.instanceId);
          }}
        />
      </div>
    </CatalogContext.Provider>
  );
}

function playsPing(enemies: readonly string[]): void {
  const sent: ActionBody[] = [];
  cy.window().then((win) => {
    Object.assign(win, { __jackiohPractice: { view: board(enemies, PING) } });
  });
  cy.mount(<Table enemies={enemies} sent={sent} />);
  cy.get(`[data-testid="${testid.activate(CASTER)}"]`).should("have.attr", "data-legal", "true");
  performThroughUi(ping(TARGET));
  cy.get(`[data-testid="${testid.card(TARGET)}"]`).should("not.exist");
  cy.then(() => {
    expect(sent).to.deep.equal([ping(TARGET)]);
  });
}

describe("#9761 the driver plays an ability as the page takes it", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(1280, 720);
  });

  afterEach(() => {
    cy.window().then((win) => {
      Reflect.deleteProperty(win, "__jackiohPractice");
    });
  });

  it("plays an ability with one legal target, which the press sends at once", () => {
    playsPing([TARGET]);
  });

  it("picks the target of an ability with two", () => {
    playsPing([TARGET, OTHER]);
  });
});
