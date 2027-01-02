// A mode's art is behind its screen and never over it. jsdom paints nothing, so this mounts the Battlegrounds custom
// lobby, whose screen gives itself no `position`, inside the shell in a browser. The scene lets
// every pointer through (`pointer-events: none`), so a hit test reads what is under it, drawn or not: here the scene
// takes pointers, and each of the lobby's parts has to be the top thing at its own middle.

import CustomLobby from "../../../apps/web/src/battlegrounds/CustomLobby.tsx";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import type { BgLobbyView } from "../../../apps/web/src/net/battlegrounds.ts";
import { paths } from "../../../apps/web/src/net/navigate.ts";
import { E2E_SESSION_STORAGE_KEY } from "../../../apps/web/src/net/session.ts";
import { MenuShell } from "../../../apps/web/src/shell/MenuShell.tsx";
import { viewports } from "../../support/config.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { ts as byTestid } from "../../support/testids.ts";

const CODE = "S3HAZZ";
const TOKEN = "token-1";

const LOBBY: BgLobbyView = {
  code: CODE,
  link: `/battlegrounds/lobby/${CODE}`,
  seats: [{ profileId: "p-ana", username: "Ana#1234", ready: true }, { bot: 1, ready: true }, ...Array.from({ length: 6 }, () => ({ ready: false }))],
  pace: "normal",
  host: 0,
  you: 0,
  started: false,
  gameId: null,
  expiresAt: Date.now() + 900_000,
};

/** The title, a person's seat, a bot's, an empty one, both settings, and the buttons in and under them. */
const PARTS = [
  "h1",
  byTestid(bgTestid.lobbySeat(0)),
  byTestid(bgTestid.lobbyBot(1)),
  byTestid(bgTestid.lobbyAddBot(2)),
  byTestid(bgTestid.lobbySeat(7)),
  byTestid(bgTestid.lobbySeats),
  byTestid(bgTestid.lobbyPace),
  byTestid(bgTestid.lobbyFill),
  byTestid(bgTestid.lobbyStart),
] as const;

beforeEach(() => {
  cy.window({ log: false }).then((win) => {
    win.localStorage.clear();
    win.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
  });
  cy.intercept("GET", "**/api/**", { statusCode: 404, body: { error: { code: "not_found", message: "no such endpoint" } } });
  cy.intercept("GET", `**/api/battlegrounds/lobbies/${CODE}`, { body: LOBBY });
});

describe("a mode's art is behind its screen", () => {
  for (const viewport of Object.values(viewports)) {
    it(`draws no art over the Battlegrounds lobby at ${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<MenuShell path={paths.battlegroundsLobby(CODE)}><CustomLobby code={CODE} token={TOKEN} /></MenuShell>);
      cy.get(byTestid(bgTestid.lobbySeat(7))).should("exist");
      evidenceShot(`mode-scene-${viewport.label}`);

      cy.get(byTestid("mode-scene")).should(($scene) => {
        const scene = $scene[0];
        const image = scene?.querySelector("img");
        expect(image?.complete === true && image.naturalWidth > 0, "the art is loaded").to.eq(true);
        if (scene !== undefined) scene.style.pointerEvents = "auto";
      });
      for (const part of PARTS) {
        cy.get(part).first().should(($part) => {
          const element = $part[0];
          expect(element, `${part} is drawn`).to.not.eq(undefined);
          if (element === undefined) return;
          element.scrollIntoView({ block: "center", behavior: "instant" });
          const box = element.getBoundingClientRect();
          const top = element.ownerDocument.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
          expect(element.contains(top), `${part} is on top at its middle, not ${top?.className.toString() ?? "nothing"}`).to.eq(true);
        });
      }
    });
  }
});
