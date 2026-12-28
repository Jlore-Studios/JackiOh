// #10040, R10040001 and R10040002: any two of the eighteen heroes can be told apart at the board's 44 px, and what a
// hero's rarity adds leaves the plate, its badges and the target glow where Mr. Vanilla's are. jsdom lays nothing out
// and paints nothing, so both are measured here. With `--expose shots=1` it also takes the pictures in docs/heroes/
// (`E2E_WINDOW_SIZE=1600,1200`, or the runner's window cuts the sheet).

import type { CSSProperties, ReactElement } from "react";

import { DEALT_PORTRAIT_IDS, PORTRAIT_IDS, VOICE_EMOTE_IDS, type PlayerView, type PortraitId } from "@jackioh/shared";

import { BUST_SIDE } from "../../../apps/web/src/battlegrounds/portraits/ink.ts";
import { AccountCosmeticsOwned } from "../../../apps/web/src/cards/cosmetics.ts";
import { collectionTestid } from "../../../apps/web/src/collection/collection.ts";
import HeroTiles from "../../../apps/web/src/collection/HeroTiles.tsx";
import { HERO_BUSTS, heroRarity } from "../../../apps/web/src/emotes/heroes/index.ts";
import { PortraitArt } from "../../../apps/web/src/emotes/PortraitArt.tsx";
import { portraitDefs } from "../../../apps/web/src/emotes/portraits.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { baseView, card, emptySide, fullBoardView } from "../../../apps/web/src/test/fixtures.ts";
import { SHOTS, evidenceShot } from "../../support/evidence.ts";
import { differingShare, screenshot } from "../../support/pixels.ts";
import { ts } from "../../support/testids.ts";

const BOARD_PX = 44;
/** How far apart a color channel must be to count: a plain change of color, not of shading. */
const DELTA = 48;
/** At least this share of the circle differs between any two. */
const MIN_APART = 0.35;
const SHEET_SIZES = [36, BOARD_PX, 160];
const HAND = 3;

/** Every pixel of a 44 px circle. */
const CIRCLE = Array.from({ length: BOARD_PX * BOARD_PX }, (_unused, index) => ({ x: index % BOARD_PX, y: Math.floor(index / BOARD_PX) })).filter(
  ({ x, y }) => Math.hypot(x + 0.5 - BOARD_PX / 2, y + 0.5 - BOARD_PX / 2) < BOARD_PX / 2 - 1,
);

/** A new hero's bust on one plain ground, so its frame's colors do not tell it apart by themselves; the first six have only their card. */
function Bare({ hero }: { hero: PortraitId }): ReactElement {
  const Bust = HERO_BUSTS[hero];
  if (Bust === undefined) {
    return (
      <span data-bare={hero} style={{ width: BOARD_PX, height: BOARD_PX, display: "inline-block" }}>
        <PortraitArt portrait={hero} className="sheet-art" still />
      </span>
    );
  }
  return (
    <svg data-bare={hero} width={BOARD_PX} height={BOARD_PX} viewBox={`0 0 ${String(BUST_SIDE)} ${String(BUST_SIDE)}`} style={{ background: "#808080" }}>
      <Bust state="idle" />
    </svg>
  );
}

const SHEET_ART = <style>{".sheet-art { width: 100%; height: 100%; }"}</style>;
const sized = (px: number): CSSProperties => ({ width: px, height: px, flex: "none" });

function Sheet(): ReactElement {
  return (
    <div id="sheet" style={{ width: 1500, padding: 16, background: "#1a1410", color: "#f3ead7", fontSize: 15 }}>
      {SHEET_ART}
      <div style={{ display: "grid", gridTemplateColumns: "repeat(5, 1fr)", gap: 14 }}>
        {PORTRAIT_IDS.map((id) => (
          <div key={id}>
            <div style={{ display: "flex", alignItems: "end", gap: 6 }}>
              {SHEET_SIZES.map((px) => (
                <span key={px} className="sheet-face" style={sized(px)}>
                  <PortraitArt portrait={id} className="sheet-art" still />
                </span>
              ))}
            </div>
            {portraitDefs()[id].def.name} ({heroRarity(id)})
          </div>
        ))}
      </div>
    </div>
  );
}

function Match({ view, you, them, legal = false }: { view: PlayerView; you: PortraitId; them: PortraitId; legal?: boolean }): ReactElement {
  return (
    <div className="app-shell app-shell--wide" data-target={String(legal)}>
      <Game view={view} legal={[]} onAction={() => undefined} portraits={{ p1: you, p2: them }} />
    </div>
  );
}

/** Where the hero's plate and each thing read on it stand. */
function plateBoxes(): Cypress.Chainable<Record<string, number[]>> {
  return cy.get('[data-testid="hero-you"]').then(($hero) => {
    const out: Record<string, number[]> = {};
    const read = (name: string, element: Element | null): void => {
      expect(element, name).not.to.equal(null);
      const { x, y, width, height } = (element as Element).getBoundingClientRect();
      out[name] = [x, y, width, height].map((side) => Math.round(side * 10) / 10);
    };
    read("plate", $hero[0] ?? null);
    for (const part of [".hero-portrait", ".hero-health", ".hero-armor", ".hero-jade", ".hero-seat"]) read(part, $hero[0]?.querySelector(part) ?? null);
    return cy.wrap(out, { log: false });
  });
}

const armored = (): PlayerView => {
  const view = fullBoardView();
  return { ...view, you: { ...view.you, jade: 3, hero: { ...view.you.hero, armor: 5 } } };
};

describe("#10040 the heroes", () => {
  it("R10040001 any two of the 18 can be told apart at the board's 44 px", () => {
    cy.viewport(1000, 240);
    cy.mount(
      <div style={{ display: "flex", flexWrap: "wrap", gap: 8, padding: 8 }}>
        {SHEET_ART}
        {PORTRAIT_IDS.map((id) => (
          <Bare key={id} hero={id} />
        ))}
      </div>,
    );
    cy.get("[data-bare]").should("have.length", PORTRAIT_IDS.length);
    screenshot("heroes-44", { freeze: true }).then((shot) => {
      cy.get("[data-bare]").then((drawn) => {
        const all = [...drawn].map((bust) => ({ hero: bust.getAttribute("data-bare") as PortraitId, box: bust.getBoundingClientRect() }));
        const dealt: readonly PortraitId[] = DEALT_PORTRAIT_IDS;
        const pairs = all
          .flatMap((one, index) => all.slice(index + 1).map((two) => ({ one, two })))
          // The first six are their cards' pictures, told apart since R1332 by their colors.
          .filter(({ one, two }) => !(dealt.includes(one.hero) && dealt.includes(two.hero)))
          .map(({ one, two }) => ({ pair: `${one.hero} and ${two.hero}`, share: differingShare(shot, one.box, two.box, CIRCLE, DELTA) }))
          .sort((a, b) => a.share - b.share);
        expect(pairs.length).to.be.greaterThan(100);
        const [closest] = pairs;
        expect(closest?.share, `the closest pair, ${String(closest?.pair)}`).to.be.at.least(MIN_APART);
      });
    });
  });

  for (const { label, width, height } of [
    { label: "desktop", width: 1280, height: 720 },
    { label: "phone", width: 390, height: 844 },
  ]) {
    it(`R10040002 the hero's rect, badges and target glow match Mr. Vanilla's (${label})`, () => {
      cy.viewport(width, height);
      cy.mount(<Match view={armored()} you="vanilla" them="vanilla" />);
      plateBoxes().then((plain) => {
        for (const hero of ["zephrys", "ky", "yile"] as const) {
          cy.mount(<Match view={armored()} you={hero} them="vanilla" />);
          cy.get('[data-testid="hero-you"] .hero-bust').should("exist");
          plateBoxes().should("deep.equal", plain);
        }
      });
      // A target: the plate wears the glow alone, whatever the hero.
      cy.get('[data-testid="hero-dressing"]').should("be.visible");
      cy.get('[data-testid="hero-you"]').then(($hero) => {
        $hero.attr("data-legal", "true").attr("data-glow", "ready");
        expect(getComputedStyle($hero.find(".hero-dressing")[0] as HTMLElement).visibility).to.equal("hidden");
        expect(getComputedStyle($hero[0] as HTMLElement).boxShadow).to.contain("0px 0px 0px 2px");
      });
    });
  }

  it("R10040002 an entrance takes no pointer and moves nothing", () => {
    const opening = baseView({
      phase: "mulligan",
      you: emptySide("p1", { hand: Array.from({ length: HAND }, () => card()) }),
      opponent: emptySide("p2", { hand: { count: HAND } }),
    });
    cy.viewport(1280, 720);
    cy.mount(<Match view={opening} you="yile" them="zephrys" />);
    cy.get('[data-testid="hero-entrance"]').should("have.length", 2).and("have.css", "pointer-events", "none");
    cy.get('[data-testid="hero-you"] .hero-portrait').then(($portrait) => {
      expect($portrait[0]?.getBoundingClientRect().width).to.equal(BOARD_PX);
    });
    cy.get('[data-testid="hero-entrance"]').should("not.exist");
  });

  it("R10040002 a locked hero opened on a phone shows its five lines in words, all inside the screen", () => {
    cy.viewport(390, 844);
    cy.mount(
      <AccountCosmeticsOwned owned={new Set()}>
        <HeroTiles />
      </AccountCosmeticsOwned>,
    );
    cy.get(`${ts(collectionTestid.tile("portrait-ky"))} button`).click();
    for (const emote of VOICE_EMOTE_IDS) {
      cy.get(ts(collectionTestid.heroLine(emote))).should(($line) => {
        const said = $line.text().slice($line.find(".hero-preview-line-kind").text().length);
        expect(said.length, `${emote}'s words`).to.be.greaterThan(3);
        const { left, right, bottom } = ($line[0] as HTMLElement).getBoundingClientRect();
        expect(left).to.be.at.least(0);
        expect(right).to.be.at.most(390);
        expect(bottom).to.be.at.most(844);
      });
    }
    if (SHOTS) evidenceShot("locked-hero-preview", { overwrite: true, capture: "viewport" });
  });

  if (SHOTS) {
    it("#10040 the sheet of all 18 at phone, board and large size", () => {
      cy.viewport(1540, 1000);
      cy.mount(<Sheet />);
      cy.get(".sheet-face .portrait-art").should("have.length", PORTRAIT_IDS.length * SHEET_SIZES.length);
      evidenceShot("heroes", { overwrite: true }, "#sheet");
    });

    for (const [name, you, them] of [
      ["legendary-match", "zephrys", "yates"],
      ["mythic-match", "ky", "yile"],
    ] as const) {
      it(`#10040 ${name}`, () => {
        cy.viewport(1280, 720);
        cy.mount(<Match view={fullBoardView()} you={you} them={them} />);
        cy.get(".hero-bust").should("have.length", 2);
        evidenceShot(name, { overwrite: true, capture: "viewport" });
      });
    }
  }
});
