// R2715002: the signature's drawn geometry, rendered on its own (no card, no engine): the name set to fit
// the view box, the wipe's mask and its feathered edge, the shine, the flourish, the pen and the landing's
// burst. signature.test.tsx holds the signing's timings and faces on a Mythic's face; the pixels are e2e's
// cypress/component/signature.cy.tsx. The numbers below are the drawing as it stands, pinned as a
// regression test of a drawn signature (#7162): each follows from the view box (200 by 48), the baseline (34),
// the face's `charEm` and the constants in FullArtSignature.tsx, for a short name (set at the largest size,
// its flourish's flick and its burst free) and a long one (set smaller to fit, its flick and its burst held
// inside the view box).

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { FullArtSignature, SIGNATURE_FONT_MAX, SIGNATURE_WIDTH, fragmentRef, signatureLength, signatureSize } from "./FullArtSignature.tsx";
import { SIGNATURE_FACES } from "./signatureFaces.ts";

/** The id `useId` gives while a test sets one, else React's own. */
const ids = vi.hoisted(() => ({ next: null as string | null }));

vi.mock("react", async (importOriginal) => {
  const react = await importOriginal<typeof import("react")>();
  return { ...react, useId: (): string => ids.next ?? react.useId() };
});

afterEach(() => {
  cleanup();
  ids.next = null;
});

/** How close a pinned coordinate must come, in the view box's units. */
const PLACES = 6;

/** The one element `selector` finds in the signature. */
function one(root: ParentNode, selector: string): Element {
  const found = root.querySelector(selector);
  if (found === null) throw new Error(`no ${selector}`);
  return found;
}

/** `attr` of `element`, as a number. */
function num(element: Element, attr: string): number {
  const value = element.getAttribute(attr);
  if (value === null) throw new Error(`no ${attr} on <${element.tagName}>`);
  return Number(value);
}

/** The fragment id `url(#…)` names. */
function refId(ref: string | null): string {
  return /^url\(#(.+)\)$/u.exec(ref ?? "")?.[1] ?? "";
}

type Pinned = {
  name: string;
  defId: string;
  face: string;
  size: number;
  length: number;
  /** The wipe's written ink: where it starts, and its feathered edge. */
  inkLeft: number;
  edge: number;
  shineLeft: number;
  shineSpan: number;
  /** The flourish: its start, its curve's control point, its end and its flick. */
  flourish: readonly number[];
  penX: number;
  penY: number;
  burstX: number;
};

const SHORT: Pinned = {
  name: "Ox",
  defId: "nonesuch-1",
  face: "script",
  size: 30,
  length: 24.6,
  inkLeft: 82.42466062997987,
  edge: 127.77805433018119,
  shineLeft: 73.7,
  shineSpan: 52.6,
  flourish: [89.668, 38, 100, 45, 112.3, 38, 118.3, 31],
  penX: 127.78297513093567,
  penY: 23.5,
  burstX: 127.78297513093567,
};

const LONG: Pinned = {
  name: "Professor Curvature",
  defId: "traininggrounds-040",
  face: "marker",
  size: 18.323586744639375,
  length: 188,
  inkLeft: 0.7246606299798815,
  edge: 209.47805433018118,
  shineLeft: -8,
  shineSpan: 216,
  flourish: [21.04, 38, 100, 45, 194, 38, 198, 31],
  penX: 208.61431074196645,
  penY: 27.58674463937622,
  burstX: 195,
};

describe("R2715002 the signature's geometry", () => {
  it("R2715002 a short name is set at the largest size to its natural length, a long one smaller to the box's width", () => {
    const { charEm: script } = SIGNATURE_FACES.script;
    const { charEm: marker } = SIGNATURE_FACES.marker;
    expect(signatureSize("Ox", script)).toBe(SIGNATURE_FONT_MAX);
    expect(signatureLength("Ox", SIGNATURE_FONT_MAX, script)).toBeCloseTo(2 * SIGNATURE_FONT_MAX * script, PLACES);
    expect(signatureSize("Professor Curvature", marker)).toBeCloseTo(SIGNATURE_WIDTH / (19 * marker), PLACES);
    expect(signatureLength("Professor Curvature", signatureSize("Professor Curvature", marker), marker)).toBeCloseTo(SIGNATURE_WIDTH, PLACES);
    // A name with no letters is drawn as one letter wide, never divided by nothing.
    expect(signatureSize("", script)).toBe(SIGNATURE_FONT_MAX);
    expect(signatureLength("", SIGNATURE_FONT_MAX, script)).toBeCloseTo(SIGNATURE_FONT_MAX * script, PLACES);
  });

  it("R3345000 a fragment is referenced as url(#id)", () => {
    expect(fragmentRef("sig-a-clip")).toBe("url(#sig-a-clip)");
  });

  for (const pin of [SHORT, LONG]) {
    it(`R2715002 "${pin.name}" in ${pin.face} draws its name, wipe, shine, flourish, pen and burst where the drawing pins them`, () => {
      const { container } = render(<FullArtSignature name={pin.name} defId={pin.defId} />);
      const signature = one(container, ".cf-signature");
      expect(signature.getAttribute("data-signature-face")).toBe(pin.face);
      expect(one(signature, "svg").getAttribute("viewBox")).toBe("0 0 200 48");

      // The name, centred on the baseline, and its copy that clips the shine.
      const texts = [...signature.querySelectorAll("text.cf-signature-text")];
      expect(texts).toHaveLength(2);
      for (const text of texts) {
        expect(num(text, "x")).toBe(100);
        expect(num(text, "y")).toBe(34);
        expect(num(text, "font-size")).toBeCloseTo(pin.size, PLACES);
        expect(num(text, "textLength")).toBeCloseTo(pin.length, PLACES);
      }

      // The wipe's mask, over three view boxes' width and past the box above and below.
      const mask = one(signature, "mask");
      expect([num(mask, "x"), num(mask, "y"), num(mask, "width"), num(mask, "height")]).toEqual([-200, -6, 600, 60]);
      const [ink, feathered] = [...mask.querySelectorAll("rect")];
      if (ink === undefined || feathered === undefined) throw new Error("the wipe draws two rects");
      expect(one(mask, ".cf-signature-wipe > g").getAttribute("transform")).toBe("skewX(-12)");
      expect(num(ink, "x")).toBeCloseTo(pin.inkLeft, PLACES);
      expect(num(ink, "width")).toBeCloseTo(pin.edge - pin.inkLeft, PLACES);
      expect(num(feathered, "x")).toBeCloseTo(pin.edge, PLACES);
      expect(num(feathered, "width")).toBe(10);
      for (const rect of [ink, feathered]) expect([num(rect, "y"), num(rect, "height")]).toEqual([-6, 60]);

      // The feather fades across the edge, white to black, and the edge's rect is filled with it.
      const feather = one(signature, "linearGradient");
      expect(num(feather, "x1")).toBeCloseTo(pin.edge, PLACES);
      expect(num(feather, "x2")).toBeCloseTo(pin.edge + 10, PLACES);
      expect(refId(feathered.getAttribute("fill"))).toBe(feather.id);

      // The shine sweeps the name's width and past it, its band leaning.
      const [span, band] = [...one(signature, ".cf-signature-shine").querySelectorAll("rect")];
      if (span === undefined || band === undefined) throw new Error("the shine draws two rects");
      expect(num(span, "x")).toBeCloseTo(pin.shineLeft, PLACES);
      expect(num(span, "width")).toBeCloseTo(pin.shineSpan, PLACES);
      expect(num(band, "x")).toBeCloseTo(pin.shineLeft, PLACES);
      expect([num(band, "width"), num(band, "height")]).toEqual([10, 48]);
      expect(band.getAttribute("transform")).toBe("skewX(-20)");

      // The flourish: from inside the name's start, dipping under its middle to its end, then the flick.
      const d = one(signature, ".cf-signature-flourish").getAttribute("d") ?? "";
      // A move, a curve through its control point and a line: M x y Q cx cy x y L x y.
      expect(d.replace(/[^MQL]/gu, ""), d).toBe("MQL");
      const flourish = d
        .split(/[MQL ]/u)
        .filter((part) => part !== "")
        .map(Number);
      expect(flourish, d).toHaveLength(pin.flourish.length);
      pin.flourish.forEach((value, i) => expect(flourish[i], `${d} [${String(i)}]`).toBeCloseTo(value, PLACES));

      // The pen rides the edge, its slanted frame reaching past the feather, and the burst lands inside the box.
      const pen = one(signature, ".cf-signature-pen");
      expect(one(pen, "g").getAttribute("transform")).toBe("skewX(-12)");
      const frame = one(pen, "rect");
      expect(num(frame, "x")).toBeCloseTo(pin.inkLeft, PLACES);
      expect(num(frame, "width")).toBeCloseTo(pin.edge + 10 - pin.inkLeft, PLACES);
      expect([num(frame, "y"), num(frame, "height")]).toEqual([-6, 60]);
      for (const [selector, r] of [[".cf-signature-pen-glow", 6.5], [".cf-signature-pen-tip", 2]] as const) {
        const circle = one(pen, selector);
        expect(num(circle, "cx")).toBeCloseTo(pin.penX, PLACES);
        expect(num(circle, "cy")).toBeCloseTo(pin.penY, PLACES);
        expect(num(circle, "r")).toBe(r);
      }
      const burst = one(signature, ".cf-signature-burst");
      expect(num(burst, "cx")).toBeCloseTo(pin.burstX, PLACES);
      expect(num(burst, "cy")).toBeCloseTo(pin.penY, PLACES);
      expect(num(burst, "r")).toBe(5);
    });
  }

  it("R2715002 the fragments are named from React's id with what a fragment id cannot hold dropped, and every reference finds its fragment", () => {
    // React 18 gave ids such as ":r0:"; a fragment's `url(#…)` cannot name a colon.
    ids.next = ":r0:";
    const { container } = render(<FullArtSignature name="Ox" defId="nonesuch-1" />);
    const named = [...container.querySelectorAll("[id]")].map((element) => element.id).sort();
    expect(named).toEqual(["sig-r0-clip", "sig-r0-feather", "sig-r0-mask"]);
    expect(refId(one(container, ".cf-signature-ink").getAttribute("mask"))).toBe("sig-r0-mask");
    expect(refId(one(container, "[clip-path]").getAttribute("clip-path"))).toBe("sig-r0-clip");
    expect(refId(one(container, "mask rect[fill^='url']").getAttribute("fill"))).toBe("sig-r0-feather");
  });
});
