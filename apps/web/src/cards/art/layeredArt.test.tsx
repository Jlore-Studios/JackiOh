// R8876000: a picture delivered in layers moves as a painter's does. The first block draws `<CardArt>` with an injected
// manifest; the rest mock the shipped one, so a whole face, the full-screen view's planes and a takeover's read it.

import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { def } from "../../test/catalog.ts";
import { CardFace } from "../CardFace.tsx";
import { faceModel } from "../model.ts";
import { CardArt, hasArtPlanes, type CardArtProps } from "./CardArt.tsx";
import { dioramaOf, shownDioramaOf } from "./dioramas/index.ts";
import { layerBeat } from "./LayeredArt.tsx";
import { ART_MANIFEST, artLayers, type ArtManifest } from "./manifest.ts";
import { artMotionFor, FULL_ART_MOTION, type ArtMotion } from "./motion.ts";
import { ART_PLANES } from "./pictures.ts";
import { artPlaneBackground } from "./planes.ts";

/** A Mythic with a diorama, and a Legacy card. */
const MYTHIC = "core-097";
const LEGACY = "traininggrounds-041";

vi.mock("./manifest.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("./manifest.ts")>();
  const manifest: ArtManifest = { "core-097": { base: true, planes: ["far", "near", "nearest"] }, "core-098": { base: true } };
  return { ...real, ART_MANIFEST: manifest };
});

afterEach(cleanup);

const LAYERED: ArtManifest = {
  "core-002": { base: true, planes: ["far", "middle", "near", "nearest"] },
  "core-003": { base: true, planes: ["near", "far"] },
  "core-004": { base: true, planes: ["far", "near"] },
  "core-005": { base: true, radiant: true, planes: ["far", "near"] },
  [LEGACY]: { base: true, planes: ["far", "near"] },
};
const MOTION = FULL_ART_MOTION["core-001"] as ArtMotion;

function art(id: string, props: Partial<CardArtProps> = {}): HTMLElement {
  const card = def(id);
  const { container } = render(<CardArt defId={id} radiant={false} tags={card.tags} type={card.type} shape="window" manifest={LAYERED} {...props} />);
  return container.firstElementChild as HTMLElement;
}

/** The files a window draws, bottom to top, by the end of their names. */
function files(window: Element): string[] {
  return [...window.querySelectorAll<HTMLImageElement>("img.cf-art-img")].map((img) => (img.getAttribute("src") ?? "").replace(/^.*art\//, ""));
}

describe("R8876000 CardArt draws a delivery's layers", () => {
  it("R8876000 at rest and whole it draws the flat file alone", () => {
    expect(files(art("core-002"))).toEqual(["core-002.webp"]);
    expect(files(art("core-002", { live: true }))).toEqual(["core-002.webp"]);
  });

  it("R8876000 each depth plane draws its own layer, and one the delivery left out draws nothing", () => {
    for (const plane of ART_PLANES) expect(files(art("core-002", { part: plane }))).toEqual([`core-002-${plane}.webp`]);
    const missing = art("core-003", { part: "middle" });
    expect(missing.getAttribute("data-art")).toBe("real");
    expect(files(missing)).toEqual([]);
    expect(missing.style.backgroundImage).toBe("");
  });

  it("R8876000 the backdrop and the subject part it as a painter's roles do", () => {
    expect(files(art("core-002", { part: "backdrop" }))).toEqual(["core-002-far.webp", "core-002-middle.webp", "core-002-nearest.webp"]);
    expect(files(art("core-002", { part: "subject" }))).toEqual(["core-002-near.webp"]);
  });

  it("R8876000 given its card's motion it stacks every layer, each on its role's loop, under the particles", () => {
    const moving = art("core-002", { motion: MOTION });
    expect(files(moving)).toEqual(["core-002-far.webp", "core-002-middle.webp", "core-002-near.webp", "core-002-nearest.webp"]);
    const loops = [...moving.querySelectorAll<HTMLElement>(".cf-art-lift")].map((lift) => [lift.querySelector("img")?.dataset.plane, lift.dataset.liftMove, lift.style.getPropertyValue("--lift-seconds")]);
    expect(loops).toEqual([
      ["far", "swell", "7s"],
      ["middle", "float", "3s"],
      ["near", "breathe", "4s"],
    ]);
    expect(moving.querySelectorAll(".cf-art-layer")).toHaveLength(1);
  });

  it("R8876000 stacks them far to near, whatever order the manifest lists them in", () => {
    expect(files(art("core-003", { motion: MOTION }))).toEqual(["core-003-far.webp", "core-003-near.webp"]);
  });

  it("R8876000 on the board the subject and what lies over it answer the pointer on layers of their own", () => {
    const live = art("core-002", { motion: MOTION, live: true });
    expect(live.getAttribute("data-art-live")).toBe("true");
    expect(files(live.querySelector(".cf-art-subject") as Element)).toEqual(["core-002-near.webp"]);
    expect(files(live.querySelector(".cf-art-motes") as Element)).toEqual(["core-002-nearest.webp"]);
  });

  it("R8876000 a Radiant face wears the base layers in gold, unless it has a file of its own", () => {
    expect(art("core-002", { radiant: true, part: "near" }).getAttribute("data-art-tinted")).toBe("true");
    expect(art("core-002", { part: "near" }).getAttribute("data-art-tinted")).toBeNull();
    expect(files(art("core-005", { radiant: true, motion: MOTION }))).toEqual(["core-005-radiant.webp"]);
  });

  it("R8876000 a Legacy card's delivery has the planes its painter does not", () => {
    expect(hasArtPlanes(LEGACY, null, "normal", false, {})).toBe(false);
    expect(hasArtPlanes(LEGACY, null, "normal", false, LAYERED)).toBe(true);
    expect(files(art(LEGACY, { part: "near" }))).toEqual([`${LEGACY}-near.webp`]);
  });

  it("R8876000 one layer that fails to load sends every part back to the painter, and the whole picture to its flat file", () => {
    const card = def("core-004");
    const both = (
      <>
        {(["far", "near"] as const).map((part) => (
          <CardArt key={part} defId="core-004" radiant={false} tags={card.tags} type={card.type} shape="plane" manifest={LAYERED} part={part} />
        ))}
      </>
    );
    const { container } = render(both);
    fireEvent.error(container.querySelector("img[data-plane='near']") as Element);
    expect([...container.children].map((child) => child.getAttribute("data-art"))).toEqual(["procedural", "procedural"]);
    expect(files(art("core-004", { motion: MOTION }))).toEqual(["core-004.webp"]);
  });
});

describe("R8876000 layerBeat", () => {
  it("R8876000 gives every recipe's layers only moves a whole layer can make", () => {
    const allowed = new Set(["bob", "breathe", "sway", "hop", "drift", "swell", "pulse", "float"]);
    for (const motion of Object.values(FULL_ART_MOTION)) {
      for (const plane of ART_PLANES) {
        const beat = layerBeat(plane, motion);
        if (beat !== null) expect(allowed.has(beat.move)).toBe(true);
      }
      const back = layerBeat("far", motion);
      if (back !== null) expect(["drift", "swell", "breathe"]).toContain(back.move);
    }
  });
});

describe("R8876000 the shipped manifest's layers reach every view that draws planes", () => {
  it("R8876000 a Mythic delivered in layers stacks them as planes in place of its diorama", () => {
    expect(dioramaOf(MYTHIC)).not.toBeNull();
    expect(shownDioramaOf(MYTHIC, false, {})).toBe(dioramaOf(MYTHIC));
    expect(shownDioramaOf(MYTHIC, false, ART_MANIFEST)).toBeNull();
    const { container } = render(<CardFace face={faceModel({ defId: MYTHIC, def: def(MYTHIC), radiant: false })} layout="full" />);
    const face = container.querySelector(".cf") as HTMLElement;
    expect(face.dataset.depth).toBe("true");
    expect(face.dataset.diorama).toBeUndefined();
    expect(files(face)).toEqual([`${MYTHIC}-far.webp`, `${MYTHIC}-near.webp`, `${MYTHIC}-nearest.webp`]);
    expect(artMotionFor(MYTHIC)).not.toBeNull();
  });

  it("R8876000 an Epic or rarer card delivered flat draws its one file, with no depth", () => {
    const { container } = render(<CardFace face={faceModel({ defId: "core-098", def: def("core-098"), radiant: false })} layout="full" />);
    const face = container.querySelector(".cf") as HTMLElement;
    expect(face.dataset.depth).toBeUndefined();
    expect(files(face)).toEqual(["core-098.webp"]);
  });

  it("R8876000 the full-screen view and a takeover draw the delivered planes, a flat file as the far one", () => {
    const shown = (id: string) => ART_PLANES.map((plane) => artPlaneBackground(id, plane, false, ART_MANIFEST).replace(/^.*art\//, ""));
    expect(shown(MYTHIC)).toEqual([`${MYTHIC}-far.webp")`, "", `${MYTHIC}-near.webp")`, `${MYTHIC}-nearest.webp")`]);
    expect(shown("core-098")).toEqual([`core-098.webp")`, "", "", ""]);
    expect(artLayers("core-098", false, "whole", ART_MANIFEST)).toBeNull();
  });
});
