// The picker the account screen's picture opens (#10039, R10039001): a press saves a pick, a refusal is said and
// changes nothing, and a locked one says its rarity and how it is got.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AccountCosmeticsOwned } from "../cards/cosmetics.ts";
import { putProfileFace } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { FacePicker, facePickerTestid as T } from "./FacePicker.tsx";
import { faceTestid } from "./ProfileFace.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, putProfileFace: vi.fn() };
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const SHOWN = { picture: "picture-lotus", frame: "frame-plain" };

function open(owned: readonly string[] = []) {
  const onPicked = vi.fn();
  const onClose = vi.fn();
  render(
    <AccountCosmeticsOwned owned={new Set(owned)}>
      <FacePicker token="token-1" picks={{ picture: "picture-lotus", frame: null }} shown={SHOWN} onPicked={onPicked} onClose={onClose} />
    </AccountCosmeticsOwned>,
  );
  return { onPicked, onClose };
}

describe("R10039001 the picture and frame picker", () => {
  it("R10039001 it offers the starters and the owned ones, hero portraits among them, and marks the picked one", () => {
    open(["picture-void", "portrait-timmy", "frame-prism"]);
    const starters = COSMETICS.filter(({ kind, starter }) => starter && ["profilePicture", "profileFrame", "portrait"].includes(kind)).map(({ id }) => id);
    for (const id of [...starters, "picture-void", "portrait-timmy", "frame-prism"]) {
      expect(within(screen.getByTestId(T.dialog)).getByTestId(T.item(id)).tagName, id).toBe("BUTTON");
      expect(screen.getByTestId(T.item(id)), id).toHaveAttribute("data-owned", "true");
    }
    const pressed = screen.getAllByRole("button", { pressed: true });
    expect(pressed.map((button) => button.getAttribute("data-testid"))).toEqual([T.item("picture-lotus")]);
  });

  it("R10039001 a press saves that slot alone and hands back what the server kept", async () => {
    const kept = { picture: "picture-lotus", frame: "frame-carved-wood" };
    vi.mocked(putProfileFace).mockResolvedValue(kept);
    const { onPicked } = open();
    fireEvent.click(screen.getByTestId(T.item("frame-carved-wood")));
    // A second press waits for the first one's answer.
    fireEvent.click(screen.getByTestId(T.item("picture-temple")));
    await waitFor(() => {
      expect(onPicked).toHaveBeenCalledExactlyOnceWith(kept);
    });
    expect(putProfileFace).toHaveBeenCalledExactlyOnceWith("token-1", { frame: "frame-carved-wood" });
    expect(screen.queryByTestId(T.error)).toBeNull();
  });

  it("R10039001 a refusal is said in the server's words, changes nothing, and the next press tries again", async () => {
    vi.mocked(putProfileFace).mockRejectedValue(new Error("you don't own that picture"));
    const { onPicked } = open();
    fireEvent.click(screen.getByTestId(T.item("picture-temple")));
    expect(await screen.findByRole("alert")).toHaveTextContent("you don't own that picture");
    expect(onPicked).not.toHaveBeenCalled();
    await waitFor(() => {
      expect(screen.getByTestId(T.item("picture-temple"))).not.toHaveAttribute("aria-disabled");
    });
    fireEvent.click(screen.getByTestId(T.item("picture-temple")));
    await waitFor(() => {
      expect(putProfileFace).toHaveBeenCalledTimes(2);
    });
  });

  it("R10039001 a locked one is no button: it says its rarity and how to get it, and nothing here spends", () => {
    open();
    for (const { id, kind, rarity, starter } of COSMETICS) {
      if (starter || !["profilePicture", "profileFrame", "portrait"].includes(kind)) continue;
      const item = screen.getByTestId(T.item(id));
      expect(item, id).toHaveAttribute("data-owned", "false");
      expect(within(item).queryByRole("button"), id).toBeNull();
      expect(item.parentElement?.parentElement, id).toHaveTextContent(`Locked · ${rarity}`);
    }
    // §14.5, R2728000: a token never buys a Mythic, and the Chase Shard only a chase.
    for (const slot of ["picture", "frame"] as const) {
      expect(screen.getByTestId(T.how(slot, "Epic"))).toHaveTextContent("an Epic or Legendary cosmetic token");
      expect(screen.getByTestId(T.how(slot, "Epic"))).not.toHaveTextContent("Chase Shard");
      expect(screen.getByTestId(T.how(slot, "Legendary"))).toHaveTextContent("a Legendary cosmetic token or a full Chase Shard bar");
      expect(screen.getByTestId(T.how(slot, "Mythic"))).toHaveTextContent("No token buys one");
    }
    expect(screen.getByTestId(T.collection)).toHaveAttribute("href", paths.collectionSection("cosmetics"));
  });

  it("R10039001 a picture is tried in the frame worn and a frame round the picture worn", () => {
    open();
    const worn = (id: string): HTMLElement => within(screen.getByTestId(T.item(id))).getByTestId(faceTestid);
    expect(worn("picture-void")).toHaveAttribute("data-frame-worn", "frame-plain");
    expect(worn("frame-prism")).toHaveAttribute("data-picture", "picture-lotus");
  });
});
