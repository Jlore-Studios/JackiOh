// R10041001: the Settings panel's Emotes tab, over the signed-in account's own ledger.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { collectionTestid as T } from "../collection/collection.ts";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { pickedEmoteHand, readEmoteSlots, resetPickedEmotesForTests } from "../emotes/picked.ts";
import { getCosmeticPacks, getOwnedCosmetics, getTokens } from "../net/api.ts";
import { useAccount, type Account } from "../net/gate.ts";
import { cosmeticPacksInfo, ownedCosmeticsOf, tokenBars } from "../shop/fixtures.ts";
import { meBody } from "../test/stubServer.ts";
import SettingsPanel from "./SettingsPanel.tsx";
import { __resetSettingsForTests } from "./store.ts";

vi.mock("../net/api.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../net/api.ts")>()),
  getTokens: vi.fn(),
  getCosmeticPacks: vi.fn(),
  getOwnedCosmetics: vi.fn(),
}));
// The deployed build's: only what the ledger lists is owned (R1833000).
vi.mock("../cards/fullArt.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/fullArt.ts")>()),
  FULL_ART_GATED: true,
}));
vi.mock("../net/gate.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../net/gate.ts")>()),
  useAccount: vi.fn(),
}));

const READY: Account = { kind: "ready", token: "token-1", me: meBody() };
const noop = (): void => undefined;

function reset(): void {
  localStorage.clear();
  __resetSettingsForTests();
  resetPickedEmotesForTests();
  resetOwnedFullArtForTests();
}

beforeEach(() => {
  reset();
  vi.clearAllMocks();
  vi.mocked(useAccount).mockReturnValue(READY);
  vi.mocked(getTokens).mockResolvedValue(tokenBars());
  vi.mocked(getCosmeticPacks).mockResolvedValue(cosmeticPacksInfo());
  vi.mocked(getOwnedCosmetics).mockResolvedValue(ownedCosmeticsOf({ account: ["emote-popcorn"] }));
});

afterEach(() => {
  cleanup();
  reset();
});

async function openEmotes(): Promise<void> {
  render(<SettingsPanel onClose={noop} />);
  fireEvent.click(screen.getByTestId("settings-tab-emotes"));
  await screen.findByTestId(T.emoteHand);
}

const pickIn = (slot: string, emote: string): void => {
  fireEvent.click(screen.getByTestId(T.emoteSlot(slot)));
  const option = screen.getByTestId(T.emoteOption(emote));
  fireEvent.click(option.tagName === "BUTTON" ? option : within(option).getByRole("button"));
};

describe("R10041001 the Settings panel's Emotes tab", () => {
  it("R10041001 reads nothing until the tab is opened", async () => {
    render(<SettingsPanel onClose={noop} />);
    expect(screen.queryByTestId(T.emoteHand)).toBeNull();
    expect(useAccount).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId("settings-tab-emotes"));
    await screen.findByTestId(T.emoteHand);
    expect(getTokens).toHaveBeenCalledWith("token-1");
  });

  it("R10041001 sets a hand, and Reset this tab goes back to a random one", async () => {
    await openEmotes();
    expect(pickedEmoteHand()).toBeNull();
    pickIn("voice1", "threaten");
    expect(pickedEmoteHand()).toContain("threaten");
    expect(screen.getByTestId(T.emoteHand)).toHaveAttribute("data-picked", "true");
    fireEvent.click(screen.getByTestId("settings-reset-tab"));
    expect(readEmoteSlots()).toEqual({});
    expect(screen.getByTestId(T.emoteSlot("voice1"))).toHaveAttribute("data-emote", DEFAULT_EMOTE_HAND[0]);
  });

  it("R10041001 offers what the account owns, and signed out the free ones alone", async () => {
    await openEmotes();
    await vi.waitFor(() => {
      fireEvent.click(screen.getByTestId(T.emoteSlot("emoji1")));
      expect(screen.getByTestId(T.emoteOption("popcorn"))).toHaveAttribute("data-owned", "true");
    });
    expect(screen.getByTestId(T.emoteOption("crown"))).toHaveAttribute("data-owned", "false");
    cleanup();
    reset();

    vi.mocked(useAccount).mockReturnValue({ kind: "anonymous" });
    vi.mocked(getTokens).mockClear();
    await openEmotes();
    fireEvent.click(screen.getByTestId(T.emoteSlot("emoji1")));
    expect(screen.getByTestId(T.emoteOption("popcorn"))).toHaveAttribute("data-owned", "false");
    expect(screen.getByTestId(T.emoteOption("party"))).toHaveAttribute("data-owned", "true");
    expect(getTokens).not.toHaveBeenCalled();
  });
});
