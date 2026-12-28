// R10041001: the Collection's picker of the hand of emotes every game brings. Ownership is the ledger's, given here by
// `AccountCosmeticsOwned` as main.tsx gives it.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { COLLECTED_EMOTE_IDS, DEALT_EMOJI_EMOTE_IDS, VOICE_EMOTE_IDS, type EmoteId } from "@jackioh/shared";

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
});
