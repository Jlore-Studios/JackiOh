// The profile picture and frame as drawn (#10039): one drawing per registry id, the Legendary and Mythic ones the
// only ones that move, still under Reduce motion, and an id this build does not know as the default.

import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { resetMotionSlotsForTests } from "../cards/motionSlots.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { setReducedMotion } from "../test/setup.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { FACE_SIZE_PX } from "./config.ts";
import { DEFAULT_FRAME_ID, DEFAULT_PICTURE_ID, drawnFace } from "./face.ts";
import { FRAMES, PICTURES } from "./FaceArt.tsx";
import { ProfileFace, faceTestid } from "./ProfileFace.tsx";

const PICTURE_IDS = COSMETICS.filter((cosmetic) => cosmetic.kind === "profilePicture").map((cosmetic) => cosmetic.id);
const FRAME_IDS = COSMETICS.filter((cosmetic) => cosmetic.kind === "profileFrame").map((cosmetic) => cosmetic.id);

afterEach(() => {
  cleanup();
  resetMotionSlotsForTests();
  __resetSettingsForTests();
  localStorage.clear();
  setReducedMotion(false);
});

async function art(): Promise<HTMLElement> {
  const box = screen.getByTestId(faceTestid);
  await waitFor(() => {
    expect(box.querySelector(".face-art")).not.toBeNull();
  });
  return box.querySelector<HTMLElement>(".face-art") ?? box;
}

describe("R10039000 a drawing for every picture and frame", () => {
  it("R10039000 the registry's 24 pictures and 12 frames each have one, and no drawing is of anything else", () => {
    expect(PICTURE_IDS).toHaveLength(24);
    expect(FRAME_IDS).toHaveLength(12);
    expect(Object.keys(PICTURES).sort()).toEqual([...PICTURE_IDS].sort());
    expect(Object.keys(FRAMES).sort()).toEqual([...FRAME_IDS].sort());
  });

  it("R10039000 the Legendary and Mythic ones move, and no other", () => {
    for (const { id, chase } of COSMETICS.filter(({ kind }) => kind === "profilePicture" || kind === "profileFrame")) {
      const drawing = PICTURES[id] ?? FRAMES[id];
      expect((drawing?.moves?.length ?? 0) > 0, id).toBe(chase);
    }
  });

  it("R10039000 a Mythic face runs its loops, and holds still under Reduce motion, the system's reduced motion and `still`", async () => {
    const mythic = { picture: "picture-void", frame: "frame-prism" };
    render(<ProfileFace face={mythic} size="seat" />);
    const moving = await art();
    expect(moving).toHaveAttribute("data-loop-motion", "on");
    expect(moving.querySelectorAll("[data-move]").length).toBeGreaterThan(0);
    cleanup();

    writeSettings({ reduceMotion: true });
    render(<ProfileFace face={mythic} size="seat" />);
    expect(await art()).toHaveAttribute("data-loop-motion", "held");
    cleanup();
    __resetSettingsForTests();

    setReducedMotion(true);
    render(<ProfileFace face={mythic} size="seat" />);
    expect(await art()).toHaveAttribute("data-loop-motion", "held");
    cleanup();
    setReducedMotion(false);

    render(<ProfileFace face={mythic} size="seat" still />);
    expect(await art()).toHaveAttribute("data-loop-motion", "held");
  });
});

describe("R10039002 what a face draws", () => {
  it("R10039002 none, an unknown id, one of the other kind and what is no face at all draw as the default", () => {
    const plain = { picture: DEFAULT_PICTURE_ID, frame: DEFAULT_FRAME_ID };
    const newer = { picture: "picture-newer", frame: "frame-newer" };
    const swapped = { picture: "frame-prism", frame: "picture-void" };
    for (const face of [undefined, null, {}, newer, swapped, { picture: 7, frame: ["frame-prism"] }, "picture-void"]) {
      expect(drawnFace(face)).toEqual(plain);
    }
    expect(drawnFace({ picture: "picture-void" })).toEqual({ picture: "picture-void", frame: DEFAULT_FRAME_ID });
  });

  it("R10039002 it is a box of its size from the first draw, hidden from a screen reader", async () => {
    render(<ProfileFace size="list" />);
    const box = screen.getByTestId(faceTestid);
    expect(box.style.getPropertyValue("--face-size")).toBe(`${String(FACE_SIZE_PX.list)}px`);
    expect(box).toHaveAttribute("aria-hidden", "true");
    expect(box).toHaveAttribute("data-picture", DEFAULT_PICTURE_ID);
    expect((await art()).querySelectorAll("svg").length).toBeGreaterThan(1);
  });

  it("R10039000 a hero portrait worn as a picture draws the portrait", async () => {
    render(<ProfileFace face={{ picture: "portrait-timmy", frame: "frame-ink" }} size="header" />);
    const drawn = await art();
    await waitFor(() => {
      expect(drawn.querySelector("[data-portrait-art]")).toHaveAttribute("data-portrait-art", "timmy");
    });
  });
});
