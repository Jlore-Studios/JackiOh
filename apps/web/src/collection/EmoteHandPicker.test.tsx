// R10041001: the Collection's picker of the hand of emotes every game brings. Ownership is the ledger's, given here by
// `AccountCosmeticsOwned` as main.tsx gives it.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { COLLECTED_EMOTE_IDS, DEALT_EMOJI_EMOTE_IDS, VOICE_EMOTE_IDS, type EmoteId } from "@jackioh/shared";

import { buyChase, getCosmeticPacks, getTokens } from "../net/api.ts";
import { cosmeticPacksFull, cosmeticPacksInfo, tokenBars } from "../shop/fixtures.ts";
import { AccountCosmeticsOwned } from "../cards/cosmetics.ts";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { EMOTE_SLOTS, handInSlots, readEmoteSlots, resetPickedEmotesForTests, slotsOf, writeEmoteSlots } from "../emotes/picked.ts";
import { collectionTestid as T } from "./collection.ts";
import { DEFAULT_COSMETICS_BROWSE, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import EmoteHandPicker, { withEmoteAt } from "./EmoteHandPicker.tsx";

const sounds = vi.hoisted(() => ({ playSfx: vi.fn(() => true), playVoice: vi.fn(() => true), playEffect: vi.fn(() => true) }));
vi.mock("../audio/index.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../audio/index.ts")>()),
  getAudioEngine: () => sounds,
}));

vi.mock("../net/api.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../net/api.ts")>()),
  getTokens: vi.fn(),
  getCosmeticPacks: vi.fn(),
  buyChase: vi.fn(),
}));

function mount(owned: readonly string[] = [], browse?: CosmeticsBrowse): void {
  render(
    <AccountCosmeticsOwned owned={new Set(owned)}>
      {browse === undefined ? <EmoteHandPicker /> : <EmoteHandPicker browse={browse} />}
    </AccountCosmeticsOwned>,
  );
}

const slot = (name: string): HTMLElement => screen.getByTestId(T.emoteSlot(name));
const option = (emote: EmoteId): HTMLElement => screen.getByTestId(T.emoteOption(emote));
const press = (emote: EmoteId): void => {
  const found = option(emote);
  fireEvent.click(found.tagName === "BUTTON" ? found : within(found).getByRole("button"));
};
const shownHand = (): (string | null)[] => EMOTE_SLOTS.map((name) => slot(name).getAttribute("data-emote"));

beforeEach(() => {
  window.localStorage.clear();
  resetPickedEmotesForTests();
  vi.clearAllMocks();
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  resetPickedEmotesForTests();
});

describe("R10041001 the emote hand picker", () => {
  it("R10041001 with no pick it shows the default hand and stores nothing until a change", () => {
    mount();
    expect(screen.getByTestId(T.emoteHand)).toHaveAttribute("data-picked", "false");
    expect(shownHand()).toEqual(DEFAULT_EMOTE_HAND);
    expect(screen.getByTestId(T.emoteClear)).toBeDisabled();
    expect(readEmoteSlots()).toEqual({});
  });

  it("R10041001 an owned emote fills the chosen slot, and one already in the hand trades places", () => {
    mount(["emote-popcorn"]);
    for (const emote of VOICE_EMOTE_IDS) expect(option(emote)).toBeInTheDocument();
    expect(screen.queryByTestId(T.emoteOption("sob"))).toBeNull();
    press("threaten");
    expect(slot("voice1")).toHaveAttribute("data-emote", "threaten");

    fireEvent.click(slot("emoji5"));
    expect(screen.queryByTestId(T.emoteOption("threaten"))).toBeNull();
    for (const emote of [...DEALT_EMOJI_EMOTE_IDS, ...COLLECTED_EMOTE_IDS]) expect(option(emote)).toBeInTheDocument();
    press("popcorn");
    expect(option("popcorn")).toHaveAttribute("data-equipped", "true");
    press("sob");
    expect(slot("emoji5")).toHaveAttribute("data-emote", "sob");
    expect(slot("emoji1")).toHaveAttribute("data-emote", "popcorn");

    const stored = handInSlots(readEmoteSlots());
    expect(stored).toEqual(shownHand());
    expect(stored).toHaveLength(EMOTE_SLOTS.length);
    expect(screen.getByTestId(T.emoteHand)).toHaveAttribute("data-picked", "true");
  });

  it("R10041001 a locked emote enters no hand: its press opens the preview, which plays it", () => {
    mount();
    fireEvent.click(slot("emoji1"));
    const locked = option("void-stare");
    expect(locked).toHaveAttribute("data-owned", "false");
    expect(locked).toHaveTextContent("Mythic");
    press("void-stare");
    expect(readEmoteSlots()).toEqual({});
    const preview = screen.getByTestId(T.preview);
    expect(preview).toHaveAttribute("data-owned", "false");
    expect(sounds.playSfx).not.toHaveBeenCalled();
    fireEvent.click(within(preview).getByTestId(T.emotePlay));
    expect(sounds.playSfx).toHaveBeenCalledWith("emoteVoidStare");
    expect(within(preview).getByTestId("emote-bubble")).toHaveAttribute("data-rarity", "Mythic");
  });

  it("R10041001 the pick is given back whole", () => {
    writeEmoteSlots(slotsOf(withEmoteAt(DEFAULT_EMOTE_HAND, 0, "threaten")));
    mount();
    expect(slot("voice1")).toHaveAttribute("data-emote", "threaten");
    fireEvent.click(screen.getByTestId(T.emoteClear));
    expect(readEmoteSlots()).toEqual({});
    expect(shownHand()).toEqual(DEFAULT_EMOTE_HAND);
  });

  it("R10041001 a stored hand with an emote the account does not own is no pick", () => {
    writeEmoteSlots(slotsOf(withEmoteAt(DEFAULT_EMOTE_HAND, 7, "crown")));
    mount();
    expect(screen.getByTestId(T.emoteHand)).toHaveAttribute("data-picked", "false");
    expect(shownHand()).toEqual(DEFAULT_EMOTE_HAND);
  });

  it("R10041001 the Cosmetics tab's search, rarity and owned views narrow the emoji", () => {
    const listed = (browse: Partial<CosmeticsBrowse>): string[] => {
      mount(["emote-crown"], { ...DEFAULT_COSMETICS_BROWSE, ...browse });
      fireEvent.click(slot("emoji1"));
      const names = screen.getAllByRole("listitem").map((item) => item.dataset.testid ?? "");
      cleanup();
      return names;
    };
    expect(listed({ search: "cro" })).toEqual([T.emoteOption("crown")]);
    expect(listed({ rarities: new Set(["Mythic"]) })).toHaveLength(4);
    expect(listed({ ownership: "missing" })).toHaveLength(COLLECTED_EMOTE_IDS.length - 1);
    expect(listed({ ownership: "owned" })).toHaveLength(DEALT_EMOJI_EMOTE_IDS.length + 1);
  });

  it("R10041001 every collected emote's preview says how to get it, the shard for a chase and no token for a Mythic", () => {
    mount();
    fireEvent.click(slot("emoji1"));
    const words = (emote: EmoteId): string => {
      press(emote);
      const said = screen.getByTestId(T.emoteEarn).textContent;
      fireEvent.click(screen.getByTestId(T.previewClose));
      return said;
    };
    expect(words("popcorn")).toBe("From cosmetic packs, duplicate cards, or an Epic or Legendary cosmetic token.");
    expect(words("crown")).toBe("From cosmetic packs, duplicate cards, a Legendary cosmetic token or a full Chase Shard bar.");
    expect(words("void-stare")).toBe("From cosmetic packs, duplicate cards or a full Chase Shard bar. No token buys one.");
  });

  describe("unlocking on the spot", () => {
    const bars = tokenBars();
    const held = { ...bars, tokens: { ...bars.tokens, cosmeticRare: 0, cosmeticEpic: 1, cosmeticLegendary: 1 } };
    const open = async (emote: EmoteId): Promise<void> => {
      render(
        <AccountCosmeticsOwned owned={new Set<string>()}>
          <EmoteHandPicker token="token-1" />
        </AccountCosmeticsOwned>,
      );
      await act(async () => Promise.resolve());
      fireEvent.click(slot("emoji1"));
      press(emote);
    };
    const offer = (id: string): HTMLElement | null => screen.queryByTestId(T.tokenOffer(id));

    it("R10041001 a full Chase Shard bar buys a Mythic one, once and only after the question's Confirm", async () => {
      vi.mocked(getTokens).mockResolvedValue(held);
      vi.mocked(getCosmeticPacks).mockResolvedValue(cosmeticPacksFull());
      vi.mocked(buyChase).mockResolvedValue(cosmeticPacksInfo());
      await open("void-stare");
      expect(offer("emote-void-stare")).toBeNull();
      fireEvent.click(screen.getByTestId(T.tokenOffer("emote-void-stare-shard")));
      expect(buyChase).not.toHaveBeenCalled();
      expect(screen.getByRole("alertdialog")).toHaveTextContent("This spends your full Chase Shard bar.");
      await act(async () => {
        fireEvent.click(screen.getByTestId(T.tokenOfferConfirm("emote-void-stare-shard")));
        await Promise.resolve();
      });
      expect(vi.mocked(buyChase).mock.calls).toEqual([["token-1", "emote-void-stare"]]);
      expect(offer("emote-void-stare-shard")).toBeNull();
    });

    it("R10041001 a Legendary one takes a token or the full bar, and an Epic one a token alone", async () => {
      vi.mocked(getTokens).mockResolvedValue(held);
      vi.mocked(getCosmeticPacks).mockResolvedValue(cosmeticPacksFull());
      await open("crown");
      expect(offer("emote-crown")).toHaveTextContent("Legendary token");
      expect(offer("emote-crown-shard")).not.toBeNull();
      cleanup();
      await open("popcorn");
      expect(offer("emote-popcorn")).toHaveTextContent("Epic token");
      expect(offer("emote-popcorn-shard")).toBeNull();
    });

    it("R10041001 a bar short of full buys nothing", async () => {
      vi.mocked(getTokens).mockResolvedValue(held);
      vi.mocked(getCosmeticPacks).mockResolvedValue(cosmeticPacksInfo());
      await open("void-stare");
      expect(offer("emote-void-stare-shard")).toBeNull();
    });
  });
});
