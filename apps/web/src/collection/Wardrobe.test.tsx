// R10043002: the wardrobe: each kind picked on one screen, what the opponent sees, a locked one's way in, several favorites
// and a deck that brings its own. R10039001's picture and frame are picked here.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AccountCosmeticsOwned, readCosmetics, resetCosmeticsForTests, writeCosmetics } from "../cards/cosmetics.ts";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { slotsOf, writeEmoteSlots } from "../emotes/picked.ts";
import { savedDeck } from "../game/deckbuilder/testkit.ts";
import { ApiRequestError, getDecks, getFavorites, getProfile, putFavorites, putProfileFace, type SavedDeck } from "../net/api.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { collectionTestid as T, WARDROBE_KINDS, wardrobeKindOf, type WardrobeKind } from "./collection.ts";
import { DEFAULT_COSMETICS_BROWSE } from "./cosmeticsBrowse.ts";
import { markNewLevels, resetNewLevelsForTests } from "./newLevels.ts";
import Wardrobe from "./Wardrobe.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getDecks: vi.fn(), getFavorites: vi.fn(), getProfile: vi.fn(), putFavorites: vi.fn(), putProfileFace: vi.fn() };
});

const TOKEN = "token-1";
const PROFILE = { id: "p1", email: null, status: "active", record: { wins: 0, losses: 0, draws: 0 }, winRate: null } as const;

function answer(decks: SavedDeck[] = [], favorites: Record<string, string[]> = {}): void {
  vi.mocked(getDecks).mockResolvedValue({ decks, trios: [], catalogVersion: "v", limits: { decks: 9, trios: 9, nameLength: 40 } } as never);
  vi.mocked(getFavorites).mockResolvedValue({ favorites });
  vi.mocked(getProfile).mockResolvedValue({ ...PROFILE, face: { picture: null, frame: null } });
  vi.mocked(putFavorites).mockResolvedValue(undefined);
}

const onKind = vi.fn();

/** The wardrobe on `kind`'s tab, every cosmetic owned but where `owned` lists them. */
function open(kind: WardrobeKind, owned?: readonly string[]): void {
  const screenOf = <Wardrobe token={TOKEN} browse={DEFAULT_COSMETICS_BROWSE} kind={kind} onKind={onKind} />;
  render(owned === undefined ? screenOf : <AccountCosmeticsOwned owned={new Set(owned)}>{screenOf}</AccountCosmeticsOwned>);
}

const tile = (id: string): HTMLElement => screen.getByTestId(T.tile(id));
/** The tile's own button, before its star. */
const press = (id: string): void => {
  const [button] = within(tile(id)).getAllByRole("button");
  if (button === undefined) throw new Error(`${id} has no button`);
  fireEvent.click(button);
};
const star = (id: string): HTMLElement => screen.getByTestId(T.tileStar(id));

beforeEach(() => {
  localStorage.clear();
  resetCosmeticsForTests();
  resetNewLevelsForTests();
  writeEmoteSlots({});
  answer();
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

describe("R10043002 the wardrobe", () => {
  it("R10043002 has a tab a kind, by its name in the address, each counting what is owned", async () => {
    open("table", ["table-astral"]);
    await screen.findByTestId(T.tiles("table"));
    for (const kind of WARDROBE_KINDS) {
      expect(screen.getByTestId(T.cosmeticsTab(kind))).toHaveAttribute("aria-selected", String(kind === "table"));
      expect(wardrobeKindOf(`?section=cosmetics&kind=${kind}`)).toBe(kind);
    }
    expect(wardrobeKindOf("?section=cosmetics&kind=hats")).toBeNull();
    const all = COSMETICS.filter(({ kind }) => kind === "table");
    const free = all.filter((one) => one.default || one.starter || one.id === "table-astral");
    expect(screen.getByTestId(T.wardrobeCount("table"))).toHaveTextContent(`${String(free.length)}/${String(all.length)}`);
    expect(screen.getAllByTestId(/^collection-tile-table-/u)).toHaveLength(all.length);
    fireEvent.click(screen.getByTestId(T.cosmeticsTab("cardBack")));
    expect(onKind).toHaveBeenCalledExactlyOnceWith("cardBack");
  });

  it.each([
    ["table", "table-felt"],
    ["field", "field-rain"],
    ["cardBack", "card-back-lacquer"],
  ] as const)("R10043002 a press on a %s wears it, and the preview shows it", async (kind, id) => {
    open(kind);
    await screen.findByTestId(T.tiles(kind));
    press(id);
    expect(readCosmetics()[kind]).toBe(id);
    expect(tile(id)).toHaveAttribute("data-equipped", "true");
    const preview = kind === "cardBack" ? screen.getByTestId(T.previewBack) : screen.getByTestId(T.previewBoard);
    expect(preview).toHaveAttribute(kind === "cardBack" ? "data-back" : `data-${kind}`, id);
  });

  it("R10043002 a hero's star makes it the favorite, and the preview's hero", async () => {
    open("portrait");
    await screen.findByTestId(T.tiles("portrait"));
    expect(screen.getByTestId(T.previewHero)).toHaveAttribute("data-hero", "vanilla");
    fireEvent.click(star("portrait-gary"));
    expect(readCosmetics().portrait).toBe("portrait-gary");
    expect(screen.getByTestId(T.previewHero)).toHaveAttribute("data-hero", "gary");
    fireEvent.click(star("portrait-gary"));
    expect(readCosmetics().portrait).toBeUndefined();
  });

  it("R10043002 a Starship look is worn at a press", async () => {
    open("starship");
    await screen.findByTestId(T.starshipLooks);
    press("starship-trail-ion");
    expect(readCosmetics().starshipTrail).toBe("starship-trail-ion");
  });

  it("R10039001 a picture is saved alone, shown on the preview as the server kept it, and a second press waits for the first", async () => {
    vi.mocked(putProfileFace).mockResolvedValue({ picture: "picture-temple", frame: null });
    open("profilePicture");
    await screen.findByTestId(T.tiles("profilePicture"));
    press("picture-temple");
    press("portrait-gary");
    await waitFor(() => {
      expect(within(screen.getByTestId(T.wardrobePreview)).getByTestId(faceTestid)).toHaveAttribute("data-picture", "picture-temple");
    });
    expect(putProfileFace).toHaveBeenCalledExactlyOnceWith(TOKEN, { picture: "picture-temple" });
    expect(tile("picture-temple")).toHaveAttribute("data-equipped", "true");
    // A hero owned is a picture too (R641), tried in the frame worn.
    vi.mocked(putProfileFace).mockResolvedValue({ picture: "portrait-gary", frame: null });
    press("portrait-gary");
    await waitFor(() => {
      expect(putProfileFace).toHaveBeenLastCalledWith(TOKEN, { picture: "portrait-gary" });
    });
  });

  it("R10039001 a frame's refusal is said in the server's words and changes nothing", async () => {
    vi.mocked(putProfileFace).mockRejectedValue(new Error("you don't own that frame"));
    open("profileFrame");
    await screen.findByTestId(T.tiles("profileFrame"));
    expect(within(tile("frame-prism")).getByTestId(faceTestid)).toHaveAttribute("data-frame-worn", "frame-prism");
    press("frame-prism");
    expect(await screen.findByTestId(T.wardrobeError)).toHaveTextContent("you don't own that frame");
    expect(tile("frame-prism")).toHaveAttribute("data-equipped", "false");
    expect(putProfileFace).toHaveBeenCalledExactlyOnceWith(TOKEN, { frame: "frame-prism" });
  });

  it("R10043002 a locked one opens its full view with how it is got and the Shop, and is never worn", async () => {
    open("table", []);
    await screen.findByTestId(T.tiles("table"));
    expect(tile("table-astral")).toHaveTextContent("Mythic");
    expect(screen.queryByTestId(T.tileStar("table-astral"))).toBeNull();
    press("table-astral");
    expect(readCosmetics().table).toBe("table-tavern");
    const view = screen.getByTestId(T.preview);
    expect(within(view).getByTestId(T.howToGet)).toHaveTextContent("No token buys one");
    expect(within(view).getByTestId(T.shopLink).getAttribute("href")).toContain("/shop");
  });

  it("R10043002 several favorites are saved as a list, and the preview says it is random and shows each", async () => {
    writeCosmetics({ cardBack: "card-back-lacquer" });
    open("cardBack");
    await screen.findByTestId(T.tiles("cardBack"));
    expect(screen.queryByTestId(T.previewRandom)).toBeNull();
    fireEvent.click(star("card-back-starfield"));
    await waitFor(() => {
      expect(putFavorites).toHaveBeenCalledExactlyOnceWith(TOKEN, "cardBack", ["card-back-lacquer", "card-back-starfield"]);
    });
    for (const id of ["card-back-lacquer", "card-back-starfield"]) expect(star(id)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(T.previewRandom)).toHaveTextContent("1 of 2 at random");
    const seen = new Set([screen.getByTestId(T.previewBack).getAttribute("data-back")]);
    fireEvent.click(screen.getByTestId(T.previewNext));
    seen.add(screen.getByTestId(T.previewBack).getAttribute("data-back"));
    expect(seen).toEqual(new Set(["card-back-lacquer", "card-back-starfield"]));

    // One press wears that one every game again.
    press("card-back-starfield");
    await waitFor(() => {
      expect(putFavorites).toHaveBeenLastCalledWith(TOKEN, "cardBack", []);
    });
    expect(readCosmetics().cardBack).toBe("card-back-starfield");
    expect(screen.queryByTestId(T.previewRandom)).toBeNull();
  });

  it("R10043002 names the decks that bring their own of the kind", async () => {
    const own = { ...savedDeck("a", "Aggro", [], 1), tableCosmetic: "table-felt" };
    answer([own, savedDeck("b", "Control", [], 2)]);
    open("table");
    const decks = await screen.findByTestId(T.wardrobeDecks);
    expect(within(decks).getAllByRole("link").map((link) => link.textContent)).toEqual(["Aggro"]);
    cleanup();
    open("field");
    await screen.findByTestId(T.tiles("field"));
    expect(screen.queryByTestId(T.wardrobeDecks)).toBeNull();
  });

  it("R10043002 the emotes tab shows the hand or that it is random, leads to Settings, and the preview plays one", async () => {
    open("emote");
    expect(await screen.findByTestId(T.emoteHand)).toHaveTextContent("You get eight random emotes each game.");
    act(() => {
      writeEmoteSlots(slotsOf(DEFAULT_EMOTE_HAND));
    });
    expect(screen.getByTestId(T.emoteHand)).toHaveTextContent("You bring these eight emotes into every game.");
    for (const emote of DEFAULT_EMOTE_HAND) expect(screen.getByTestId(T.emoteSlot(emote))).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose and unlock emotes" })).toBeInTheDocument();
    const [first] = within(screen.getByTestId(T.wardrobePreview)).getAllByRole("button", { name: /^Play / });
    if (first === undefined) throw new Error("no emote to play");
    const said = screen.getByTestId(T.previewHero);
    expect(within(said).queryByRole("status")).toBeNull();
    fireEvent.click(first);
    expect(within(said).getByRole("status")).toBeInTheDocument();
  });

  it("R10043002 a new one is marked on its tab and tile until it is worn", async () => {
    markNewLevels(TOKEN, [{ id: "table-felt", cardId: null }]);
    open("table");
    await screen.findByTestId(T.tiles("table"));
    expect(screen.getByTestId(T.wardrobeNew("table"))).toBeInTheDocument();
    expect(within(tile("table-felt")).getByTestId(T.newMark("table-felt"))).toBeInTheDocument();
    press("table-felt");
    expect(screen.queryByTestId(T.wardrobeNew("table"))).toBeNull();
    expect(screen.queryByTestId(T.newMark("table-felt"))).toBeNull();
  });

  it("R10043002 favorites that didn't load leave nothing to press, and Try again reads them", async () => {
    vi.mocked(getFavorites).mockRejectedValueOnce(new ApiRequestError(500, { code: "internal", message: "boom" }));
    open("table");
    const retry = await screen.findByTestId(T.wardrobeRetry);
    expect(screen.queryByTestId(T.tiles("table"))).toBeNull();
    fireEvent.click(retry);
    expect(await screen.findByTestId(T.tiles("table"))).toBeInTheDocument();
  });
});
