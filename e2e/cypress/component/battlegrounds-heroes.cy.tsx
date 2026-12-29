// #9951: any two Battlegrounds heroes can be told apart at 32 pixels, the size of the standings. jsdom draws nothing, so
// each bust is painted here on one plain ground, without the frame whose colors would tell them apart by themselves, and
// every pair is compared. With `--expose shots=1` it also takes docs/battlegrounds/hero-portraits.png.

import type { CSSProperties, ReactElement } from "react";

import { HeroPortrait } from "../../../apps/web/src/battlegrounds/HeroPortrait.tsx";
import { bgContent } from "../../../apps/web/src/battlegrounds/content.ts";
import { BUST_SIDE, HERO_ART } from "../../../apps/web/src/battlegrounds/portraits/index.ts";
import { HERO_STATES } from "../../../apps/web/src/battlegrounds/portraits/ink.ts";
import "../../../apps/web/src/battlegrounds/battlegrounds.css";
import { SHOTS, evidenceShot } from "../../support/evidence.ts";
import { differingShare, screenshot } from "../../support/pixels.ts";

const HEROES = Object.values(bgContent().heroes).map(({ id, name }) => ({ id, name }));
const SMALL_PX = 32;
/** How far apart a color channel must be to count: a plain change of color, not of shading. */
const DELTA = 48;
/** At least this share of the circle differs between any two. The closest pair, Gary and Drake Breeder, measured 0.38. */
const MIN_APART = 0.35;
const SHEET_SIZES = [32, 64, 256];

/** Every pixel of a 32 px circle. */
const CIRCLE = Array.from({ length: SMALL_PX * SMALL_PX }, (_unused, index) => ({ x: index % SMALL_PX, y: Math.floor(index / SMALL_PX) })).filter(
  ({ x, y }) => Math.hypot(x + 0.5 - SMALL_PX / 2, y + 0.5 - SMALL_PX / 2) < SMALL_PX / 2 - 1,
);

function Bare({ hero }: { hero: string }): ReactElement | null {
  const Bust = HERO_ART[hero];
  if (Bust === undefined) return null;
  return (
    <svg data-bare={hero} width={SMALL_PX} height={SMALL_PX} viewBox={`0 0 ${BUST_SIDE} ${BUST_SIDE}`} style={{ background: "#808080" }}>
      <Bust state="idle" />
    </svg>
  );
}

const sized = (px: number): CSSProperties => ({ width: px, height: px, flex: "none" });

function Sheet(): ReactElement {
  return (
    <div id="sheet" style={{ width: 1520, padding: 16, background: "#1a1410", color: "#f3ead7", fontSize: 15 }}>
      <style>{".sheet-face > .bg-portrait { width: 100%; height: 100%; }"}</style>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 12 }}>
        {HEROES.map(({ id, name }) => (
          <div key={id}>
            <div style={{ display: "flex", alignItems: "end", gap: 6 }}>
              {SHEET_SIZES.map((px) => (
                <span key={px} className="sheet-face" style={sized(px)}>
                  <HeroPortrait hero={id} />
                </span>
              ))}
            </div>
            {name}
          </div>
        ))}
      </div>
      {HERO_STATES.map((state) => (
        <div key={state} style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 12 }}>
          <span style={{ width: 48 }}>{state}</span>
          {HEROES.map(({ id }) => (
            <span key={id} className="sheet-face" style={sized(64)}>
              <HeroPortrait hero={id} state={state} />
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}

describe("#9951 the Battlegrounds heroes' portraits", () => {
  it("#9951 any two heroes can be told apart at 32 pixels", () => {
    cy.viewport(800, 200);
    cy.mount(
      <div style={{ display: "flex", flexWrap: "wrap", gap: 8, padding: 8 }}>
        {HEROES.map(({ id }) => (
          <Bare key={id} hero={id} />
        ))}
      </div>,
    );
    cy.get("[data-bare]").should("have.length", HEROES.length);
    screenshot("battlegrounds-heroes-32", { freeze: true }).then((shot) => {
      cy.get("[data-bare]").then((busts) => {
        const boxes = [...busts].map((bust) => ({ hero: bust.getAttribute("data-bare"), box: bust.getBoundingClientRect() }));
        const pairs = boxes.flatMap((one, index) =>
          boxes.slice(index + 1).map((two) => ({ pair: `${String(one.hero)} and ${String(two.hero)}`, share: differingShare(shot, one.box, two.box, CIRCLE, DELTA) })),
        );
        expect(pairs).to.have.length((HEROES.length * (HEROES.length - 1)) / 2);
        const [closest] = pairs.sort((a, b) => a.share - b.share);
        expect(closest?.share, `the closest pair, ${String(closest?.pair)}`).to.be.at.least(MIN_APART);
      });
    });
  });

  if (SHOTS) {
    it("#9951 the sheet of all 16, at 32, 64 and 256 pixels and in each state", () => {
      cy.viewport(1540, 1640);
      cy.mount(<Sheet />);
      cy.get(".sheet-face svg").should("have.length", HEROES.length * (SHEET_SIZES.length + HERO_STATES.length));
      evidenceShot("hero-portraits", { overwrite: true }, "#sheet");
    });
  }
});
