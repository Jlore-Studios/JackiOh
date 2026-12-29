// R10041001: the Settings panel's Emotes tab, over the signed-in account's own ledger.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { rereadOwnedCosmetics, resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { collectionTestid as T } from "../collection/collection.ts";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { pickedEmoteHand, readEmoteSlots, resetPickedEmotesForTests, slotsOf, writeEmoteSlots } from "../emotes/picked.ts";
import { withEmoteAt } from "../collection/EmoteHandPicker.tsx";
import { getCosmeticPacks, getOwnedCosmetics, getTokens, type OwnedCosmeticsResponse } from "../net/api.ts";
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

/** What `testId` finds once its effects ran too: a find alone can answer before a new panel subscribes to its store or reads. */
async function settled(testId: string): Promise<HTMLElement> {
  const found = await screen.findByTestId(testId);
  await act(async () => Promise.resolve());
  return found;
}

async function openEmotes(): Promise<void> {
  render(<SettingsPanel onClose={noop} />);
  fireEvent.click(screen.getByTestId("settings-tab-emotes"));
  await settled(T.emoteHand);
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
    await settled(T.emoteHand);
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

  it("R10041001 shows an emote unlocked in place as owned, its ledger read again", async () => {
    await openEmotes();
    fireEvent.click(screen.getByTestId(T.emoteSlot("emoji1")));
    expect(screen.getByTestId(T.emoteOption("crown"))).toHaveAttribute("data-owned", "false");
    vi.mocked(getOwnedCosmetics).mockResolvedValue(ownedCosmeticsOf({ account: ["emote-popcorn", "emote-crown"] }));
    act(() => {
      rereadOwnedCosmetics();
    });
    await vi.waitFor(() => {
      expect(screen.getByTestId(T.emoteOption("crown"))).toHaveAttribute("data-owned", "true");
    });
    expect(screen.getByTestId(T.emoteSlot("emoji1"))).toHaveAttribute("aria-pressed", "true");
    expect(getOwnedCosmetics).toHaveBeenCalledTimes(2);
  });

  describe("a saved hand with a collected emote", () => {
    const SAVED = withEmoteAt(DEFAULT_EMOTE_HAND, 7, "popcorn");
    const openTab = (): void => {
      writeEmoteSlots(slotsOf(SAVED));
      render(<SettingsPanel onClose={noop} />);
      fireEvent.click(screen.getByTestId("settings-tab-emotes"));
    };
    const expectKept = async (): Promise<void> => {
      expect(await settled(T.emoteHand)).toHaveAttribute("data-picked", "true");
      pickIn("voice1", "threaten");
      expect(readEmoteSlots()).toEqual(slotsOf(withEmoteAt(SAVED, 0, "threaten")));
    };

    it("R10041001 has nothing to press while the ownership is unread, and is kept once it answers", async () => {
      let answer: (owned: OwnedCosmeticsResponse) => void = noop;
      vi.mocked(getOwnedCosmetics).mockReturnValue(
        new Promise((resolve) => {
          answer = resolve;
        }),
      );
      openTab();
      await settled(T.emoteLoading);
      expect(screen.queryByTestId(T.emoteHand)).toBeNull();
      answer(ownedCosmeticsOf({ account: ["emote-popcorn"] }));
      await expectKept();
    });

    it("R10041001 has nothing to press after a failed read but Try again, which reads it", async () => {
      vi.mocked(getOwnedCosmetics).mockRejectedValueOnce(new Error("no answer"));
      openTab();
      const retry = await settled(T.emoteRetry);
      expect(screen.getByTestId(T.emoteFailed)).toHaveTextContent("Your emotes didn't load.");
      expect(screen.queryByTestId(T.emoteHand)).toBeNull();
      expect(readEmoteSlots()).toEqual(slotsOf(SAVED));
      fireEvent.click(retry);
      await expectKept();
      expect(getOwnedCosmetics).toHaveBeenCalledTimes(2);
    });

    it("R10041001 has nothing to press while the account itself did not load", async () => {
      const retry = vi.fn();
      vi.mocked(useAccount).mockReturnValue({ kind: "error", message: "no answer", retry });
      openTab();
      fireEvent.click(await settled("settings-emotes-account-retry"));
      expect(retry).toHaveBeenCalledTimes(1);
      expect(screen.queryByTestId(T.emoteHand)).toBeNull();
    });

    it("R10041001 is changed as it is signed out, where no account answers for it", async () => {
      vi.mocked(useAccount).mockReturnValue({ kind: "anonymous" });
      openTab();
      await expectKept();
    });
  });
});
