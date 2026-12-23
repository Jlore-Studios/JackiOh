// R3016001 (#3016): a card's equip and buy screen lists its variants as ladders (R3015007): an owned level's Equip wears
// it, the next level's Buy asks how to pay and asks before it spends, Confirm sends one purchase with the chosen token
// or the Chase Shard, Cancel and Escape send nothing, a locked level names what it needs and has no Buy, Buy is
// disabled and says what is missing when nothing can pay, and a refusal shows the server's words and changes nothing.
// Hovering a level shows it in the three views. "Equip or buy" opens it from the grid's previews.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { MAX_COPIES } from "@jackioh/engine/config";
import type { CardDef } from "@jackioh/shared";

import { readCardPicks, resetCosmeticsForTests } from "../cards/cosmetics.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { FullArtOwned } from "../cards/fullArt.ts";
import type { OwnedByCard } from "../cards/cosmetics.ts";
import { ViewerFullArt, ownedCardCosmetics, resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { VERSION_SKETCH_FULL_ART_ANIMATED_ID, VERSION_SKETCH_FULL_ART_ID, VERSION_SKETCH_FULL_ART_SIGNED_ID, VERSION_SKETCH_ID } from "../cards/versions.ts";
import { grantTestid as G } from "../economy/GrantReveal.tsx";
import { dialogTestid } from "../game/Dialog.tsx";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { API_UNREACHABLE_MESSAGE, type TokenBarsResponse } from "../net/api.ts";
import { cosmeticPacksFull, cosmeticPacksInfo, tokenBars } from "../shop/fixtures.ts";
import { readSheet } from "../test/setup.ts";
import { settle } from "../test/settle.ts";
import { refusal, stubServer, type Reply } from "../test/stubServer.ts";
import { collectionTestid as T } from "./collection.ts";
import { collectionOwning } from "./fixtures.ts";
import LooksScreen from "./LooksScreen.tsx";
import { resetNewLevelsForTests, unseenForCard } from "./newLevels.ts";
import OwnedCards from "./OwnedCards.tsx";
import type { HeldTokens } from "./TokenOffer.tsx";

const TOKEN = "token-1";
const BIG_D = "core-001";

function defOf(id: string): CardDef {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`the catalog has no ${id}`);
  return def;
}

function held(over: Partial<HeldTokens> = {}): HeldTokens {
  return { card: 0, cosmeticRare: 0, cosmeticEpic: 0, cosmeticLegendary: 0, cosmeticPack: 0, ...over };
}

function owning(...ids: string[]): ReturnType<typeof ownedCardCosmetics> {
  return ownedCardCosmetics({ cards: ids.map((cosmeticId) => ({ cardId: BIG_D, cosmeticId })), account: [] });
}

type Server = { tokens?: Partial<HeldTokens>; shardFull?: boolean; redeem?: Reply | Promise<Reply>; chase?: Reply };

function server({ tokens = {}, shardFull = false, redeem, chase }: Server = {}): ReturnType<typeof stubServer> {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: { ...tokenBars(), tokens: held(tokens) } satisfies TokenBarsResponse };
    if (call.method === "GET" && call.path === "/api/cosmetic-packs") return { status: 200, body: shardFull ? cosmeticPacksFull() : cosmeticPacksInfo() };
    if (call.method === "POST" && call.path === "/api/tokens/redeem-cosmetic") return redeem ?? { status: 200, body: { ...tokenBars(), tokens: held(tokens) } };
    if (call.method === "POST" && call.path === "/api/cosmetic-packs/chase") return chase ?? { status: 200, body: cosmeticPacksInfo() };
    return undefined;
  });
}

async function screenOf(owned: ReturnType<typeof owning>, copies: number = MAX_COPIES): Promise<void> {
  render(
    <FullArtOwned owned={owned}>
      <LooksScreen def={defOf(BIG_D)} copies={copies} token={TOKEN} onClose={() => {}} />
    </FullArtOwned>,
  );
  await settle();
}

async function liveScreen(before: OwnedByCard, after: OwnedByCard): Promise<void> {
  const read = vi.fn<(token: string) => Promise<OwnedByCard>>().mockResolvedValueOnce(before).mockResolvedValue(after);
  render(
    <ViewerFullArt token={TOKEN} gated read={read}>
      <LooksScreen def={defOf(BIG_D)} copies={MAX_COPIES} token={TOKEN} onClose={() => {}} />
    </ViewerFullArt>,
  );
  await settle();
}

function throughReveal(): void {
  fireEvent.click(screen.getByTestId(G.scene));
  const again = screen.queryByTestId(G.scene);
  if (again !== null) fireEvent.click(again);
}

const row = (id: string): HTMLElement => screen.getByTestId(T.looksRung(id));

beforeEach(() => {
  localStorage.clear();
  resetCosmeticsForTests();
  resetOwnedFullArtForTests();
  resetNewLevelsForTests();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  localStorage.clear();
  resetCosmeticsForTests();
  resetOwnedFullArtForTests();
  resetNewLevelsForTests();
  resetLocaleForTests();
});

describe("R3016001 a card's equip and buy screen", () => {
  it("R3016001 the ladders list each level owned, next or locked: Equip, Buy, or what it needs", async () => {
    server({ tokens: { cosmeticEpic: 1 } });
    await screenOf(owning(VERSION_SKETCH_ID));
    expect(row(VERSION_SKETCH_ID)).toHaveAttribute("data-owned", "true");
    expect(within(row(VERSION_SKETCH_ID)).getByTestId(T.looksEquip(VERSION_SKETCH_ID))).toBeTruthy();
    expect(within(row(VERSION_SKETCH_ID)).queryByTestId(T.looksBuy(VERSION_SKETCH_ID))).toBeNull();

    expect(row(VERSION_SKETCH_FULL_ART_ID)).toHaveAttribute("data-next", "true");
    expect(within(row(VERSION_SKETCH_FULL_ART_ID)).getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeEnabled();
    expect(within(row(VERSION_SKETCH_FULL_ART_ID)).queryByTestId(T.looksEquip(VERSION_SKETCH_FULL_ART_ID))).toBeNull();

    for (const id of [VERSION_SKETCH_FULL_ART_ANIMATED_ID, VERSION_SKETCH_FULL_ART_SIGNED_ID]) {
      expect(within(row(id)).queryByTestId(T.looksBuy(id)), id).toBeNull();
      expect(within(row(id)).queryByTestId(T.looksEquip(id)), id).toBeNull();
    }
    expect(screen.getByTestId(T.looksNeeds(VERSION_SKETCH_FULL_ART_ANIMATED_ID))).toHaveTextContent("Needs Sketch full art");
    expect(screen.getByTestId(T.looksNeeds(VERSION_SKETCH_FULL_ART_SIGNED_ID))).toHaveTextContent("Needs Sketch full art, animated");
  });

  it("R3016001 an owned level's Equip wears it on this card and reads Equipped", async () => {
    server();
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    const equip = screen.getByTestId(T.looksEquip(VERSION_SKETCH_FULL_ART_ID));
    expect(equip).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(equip);
    expect(readCardPicks(BIG_D)).toEqual({ fullArt: VERSION_SKETCH_FULL_ART_ID });
    expect(screen.getByTestId(T.looksEquip(VERSION_SKETCH_FULL_ART_ID))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(T.looksEquip(VERSION_SKETCH_FULL_ART_ID))).toHaveTextContent("Equipped");
    expect(row(VERSION_SKETCH_FULL_ART_ID)).toHaveAttribute("data-equipped", "true");
  });

  it("R3016001 Buy asks how to pay, and Confirm sends one purchase with the chosen token", async () => {
    const stub = server({ tokens: { cosmeticLegendary: 2 }, shardFull: true });
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    const id = VERSION_SKETCH_FULL_ART_ANIMATED_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    const dialog = screen.getByRole("alertdialog");
    expect(dialog).toHaveTextContent("Buy Sketch full art, animated? This spends 1 Legendary token.");
    // R3221000: a dialog over the screen's, Cancel first and the close (no ✕), Confirm last.
    expect(screen.getByTestId(T.looksDialog(id))).toBe(dialog);
    expect([...dialog.querySelectorAll<HTMLElement>(".dialog__actions > button")].map((button) => button.dataset.testid)).toEqual([
      T.looksCancel(id),
      T.looksConfirm(id),
    ]);
    expect(within(dialog).queryByTestId(dialogTestid.close)).toBeNull();
    expect(within(dialog).getByTestId(T.looksPay(id, "Legendary"))).toHaveTextContent("1 Legendary token (2 held)");
    expect(within(dialog).getByTestId(T.looksPay(id, "Legendary"))).toHaveAttribute("aria-pressed", "true");
    expect(within(dialog).getByTestId(T.looksPay(id, "chase"))).toHaveTextContent("Your full Chase Shard bar");
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(0);

    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await settle();
    const sent = stub.to("POST", "/api/tokens/redeem-cosmetic");
    expect(sent).toHaveLength(1);
    expect(sent[0]?.body).toEqual({ token: "Legendary", cosmeticId: id, cardId: BIG_D });
    expect(stub.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("R3016001 the Chase Shard pays for a chase when it is chosen", async () => {
    const stub = server({ tokens: { cosmeticLegendary: 1 }, shardFull: true });
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    const id = VERSION_SKETCH_FULL_ART_ANIMATED_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksPay(id, "chase")));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Buy Sketch full art, animated? This spends your full Chase Shard bar.");
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await settle();
    const sent = stub.to("POST", "/api/cosmetic-packs/chase");
    expect(sent).toHaveLength(1);
    expect(sent[0]?.body).toEqual({ cosmeticId: id, cardId: BIG_D });
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(0);
  });

  it("R3016001 Cancel and Escape send nothing and give the focus back to Buy", async () => {
    const stub = server({ tokens: { cosmeticEpic: 1 } });
    await screenOf(owning(VERSION_SKETCH_ID));
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    expect(screen.getByTestId(T.looksCancel(id))).toHaveFocus();
    fireEvent.click(screen.getByTestId(T.looksCancel(id)));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.looksBuy(id))).toHaveFocus();

    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.keyDown(screen.getByTestId(T.looksCancel(id)), { key: "Escape" });
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    expect(screen.getByTestId(T.looksBuy(id))).toHaveFocus();
    await settle();
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(0);
    expect(stub.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);
  });

  it("R6542000 Cancel is disabled while a buy is out, and nothing closes the dialog until it answers", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    const redeem = new Promise<Reply>((resolve) => {
      answer = resolve;
    });
    const stub = server({ tokens: { cosmeticEpic: 1 }, redeem });
    await screenOf(owning(VERSION_SKETCH_ID));
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
    });
    expect(screen.getByTestId(T.looksCancel(id))).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.looksCancel(id)));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    await act(async () => {
      answer({ status: 200, body: { ...tokenBars(), tokens: held() } });
      await redeem;
    });
    await settle();
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
  });

  // Each case is its own test: setup clears the kept reads between tests (test/setup.ts), so one case's Chase Shard
  // bar or tokens can't answer the next one's first read.
  it("R3016001 Buy is disabled and says no held token covers a level that is no chase", async () => {
    // No token held covers the Sketch's full art, an Epic, and it is no chase.
    server({ tokens: { cosmeticRare: 3 }, shardFull: true });
    await screenOf(owning(VERSION_SKETCH_ID));
    expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeDisabled();
    expect(screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ID))).toHaveTextContent("No token you hold covers it");
  });

  it("R3016001 Buy is disabled on a chase with no token and the Chase Shard bar not full", async () => {
    server({ shardFull: false });
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ANIMATED_ID))).toBeDisabled();
    expect(screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ANIMATED_ID))).toHaveTextContent(
      "No token you hold covers it, and the Chase Shard bar isn't full",
    );
  });

  it("R3016001 Buy is disabled on a card short of MAX_COPIES, whatever is held", async () => {
    server({ tokens: { cosmeticLegendary: 9, cosmeticEpic: 9 }, shardFull: true });
    await screenOf(owning(VERSION_SKETCH_ID), MAX_COPIES - 1);
    expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeDisabled();
    expect(screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ID))).toHaveTextContent(
      `Collect ${String(MAX_COPIES)} ${MAX_COPIES === 1 ? "copy" : "copies"} of this card to buy its looks`,
    );
  });

  it("R3016001 a refusal shows the server's words and changes nothing", async () => {
    const stub = server({ tokens: { cosmeticEpic: 1 }, redeem: refusal(400, "bad_request", "that level needs every level below it owned first") });
    await screenOf(owning(VERSION_SKETCH_ID));
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(id))).toHaveTextContent("that level needs every level below it owned first");
    });
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
    expect(row(id)).toHaveAttribute("data-owned", "false");
    expect(screen.getByTestId(T.looksBuy(id))).toBeEnabled();
    expect(readCardPicks(BIG_D)).toEqual({});
  });

  it("#8769 an unreachable server on a look redemption reads in the reader's language", async () => {
    await setLocale("zh-CN");
    // The transport fails as the purchase is sent: `net/api.ts` answers with its own sentence.
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: { ...tokenBars(), tokens: held({ cosmeticEpic: 1 }) } satisfies TokenBarsResponse };
      if (call.method === "POST" && call.path === "/api/tokens/redeem-cosmetic") throw new TypeError("Failed to fetch");
      return undefined;
    });
    const owned = owning(VERSION_SKETCH_ID);
    const view = (): ReactElement => (
      <FullArtOwned owned={owned}>
        <LooksScreen def={defOf(BIG_D)} copies={MAX_COPIES} token={TOKEN} onClose={() => {}} />
      </FullArtOwned>
    );
    const { rerender } = render(view());
    await settle();
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(id)).textContent).toBe("无法连接 JackiOh。请检查网络连接后重试。");
    });

    // The screen keeps the English sentence, so a language switch rewords it with no second purchase.
    await setLocale("en");
    rerender(view());
    expect(screen.getByTestId(T.looksError(id)).textContent).toBe(API_UNREACHABLE_MESSAGE);
  });

  it("R3016001 hovering a level shows it in the three views", async () => {
    server();
    await screenOf(owning(VERSION_SKETCH_ID));
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    fireEvent.pointerEnter(row(VERSION_SKETCH_FULL_ART_ID), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    const panel = screen.getByTestId(T.lookHover);
    expect(panel).toHaveAttribute("data-level", VERSION_SKETCH_FULL_ART_ID);
    for (const view of ["card", "hand", "board"]) expect(within(panel).getByTestId(T.lookView(view))).toBeTruthy();
    // The level is shown though not owned: the Sketch's full art prints its full-art face.
    expect(within(panel).getByTestId(T.lookView("card")).querySelector(".cf")).toHaveAttribute("data-version", VERSION_SKETCH_FULL_ART_ID);
    expect(readCardPicks(BIG_D)).toEqual({});
  });

  it("R3016001 hovering a rung of the card view's ladders shows that level in the three views", () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    render(
      <FullArtOwned owned={owning(VERSION_SKETCH_ID)}>
        <OwnedCards collection={collectionOwning([BIG_D])} defs={[defOf(BIG_D)]} />
      </FullArtOwned>,
    );
    fireEvent.click(screen.getByTestId(T.card(BIG_D)));
    fireEvent.pointerEnter(screen.getByTestId(T.rung(VERSION_SKETCH_FULL_ART_ID)), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    const panel = screen.getByTestId(T.lookHover);
    expect(panel).toHaveAttribute("data-level", VERSION_SKETCH_FULL_ART_ID);
    expect(within(panel).getByTestId(T.lookView("board")).querySelector(".cf--minion")).not.toBeNull();
    fireEvent.pointerDown(screen.getByTestId(T.rung(VERSION_SKETCH_FULL_ART_ID)), { pointerType: "mouse", button: 0, pointerId: 1 });
    expect(screen.queryByTestId(T.lookHover)).toBeNull();
  });

  it("R3016001 Equip or buy on the grid's hover preview and fullscreen preview opens the screen", async () => {
    server();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    render(<OwnedCards collection={collectionOwning([BIG_D])} defs={[defOf(BIG_D)]} token={TOKEN} />);
    const tile = screen.getByTestId(T.card(BIG_D));
    fireEvent.pointerEnter(tile, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    fireEvent.click(within(screen.getByTestId(T.lookHover)).getByTestId(T.looksOpen));
    expect(screen.queryByTestId(T.lookHover)).toBeNull();
    expect(screen.getByTestId(T.looks)).toHaveAttribute("data-card", BIG_D);
    fireEvent.click(screen.getByTestId(T.looksClose));
    expect(screen.queryByTestId(T.looks)).toBeNull();
    // The hover panel's button is gone, so the focus goes back to the card.
    expect(tile).toHaveFocus();

    // From the fullscreen preview it opens over it, and Escape closes it alone.
    fireEvent.keyDown(tile, { key: "i" });
    // A pressed button takes the focus, as a browser's click gives it.
    const opener = within(screen.getByTestId(T.preview)).getByTestId(T.looksOpen);
    act(() => {
      opener.focus();
    });
    fireEvent.click(opener);
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    // R3221000: its scrim comes after the preview's, at the same layer, so it draws over it.
    expect(
      screen.getByTestId(T.preview).parentElement!.compareDocumentPosition(screen.getByTestId(T.looks).parentElement!) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    fireEvent.keyDown(screen.getByTestId(T.looksClose), { key: "Escape" });
    expect(screen.queryByTestId(T.looks)).toBeNull();
    expect(screen.getByTestId(T.preview)).toBeTruthy();
    expect(screen.getByTestId(T.looksOpen)).toHaveFocus();
  });
});

describe("R5857000 Equip or buy while the tokens are unread or unreadable", () => {
  it("R5857000 an unanswered token read says it is checking, never that no token covers it, and Buy stays disabled", async () => {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/tokens") return new Promise<Reply>(() => {});
      return undefined;
    });
    await screenOf(owning(VERSION_SKETCH_ID));
    const missing = screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ID));
    expect(missing).toHaveTextContent("Checking your tokens\u2026");
    expect(missing).not.toHaveTextContent("No token you hold covers it");
    expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeDisabled();
    expect(screen.queryByTestId(T.looksRetry(VERSION_SKETCH_FULL_ART_ID))).toBeNull();
  });

  it("R5857000 a failed token read says so with Try again, and Try again reads them and offers Buy", async () => {
    let up = false;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/tokens")
        return up ? { status: 200, body: { ...tokenBars(), tokens: held({ cosmeticEpic: 1 }) } satisfies TokenBarsResponse } : refusal(500, "internal", "down");
      return undefined;
    });
    await screenOf(owning(VERSION_SKETCH_ID));
    const missing = screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ID));
    expect(missing).toHaveTextContent("Your tokens could not be read.");
    expect(missing).not.toHaveTextContent("No token you hold covers it");
    expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeDisabled();
    up = true;
    fireEvent.click(screen.getByTestId(T.looksRetry(VERSION_SKETCH_FULL_ART_ID)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksBuy(VERSION_SKETCH_FULL_ART_ID))).toBeEnabled();
    });
    expect(screen.queryByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ID))).toBeNull();
  });

  it("R5857000 a chase waits on the bar too: a failed bar read says the tokens could not be read", async () => {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: { ...tokenBars(), tokens: held() } satisfies TokenBarsResponse };
      if (call.method === "GET" && call.path === "/api/cosmetic-packs") return refusal(500, "internal", "down");
      return undefined;
    });
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    expect(screen.getByTestId(T.looksMissing(VERSION_SKETCH_FULL_ART_ANIMATED_ID))).toHaveTextContent("Your tokens could not be read.");
    expect(screen.getByTestId(T.looksRetry(VERSION_SKETCH_FULL_ART_ANIMATED_ID))).toBeInTheDocument();
  });
});

describe("R3221000 a cancelled looks-rung buy clears its failed-buy error", () => {
  it("R3221000 a failed looks-rung buy then Cancel shows no rung error", async () => {
    server({ tokens: { cosmeticEpic: 1 }, redeem: refusal(400, "bad_request", "that level needs every level below it owned first") });
    await screenOf(owning(VERSION_SKETCH_ID));
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(id))).toHaveTextContent("that level needs every level below it owned first");
    });

    // Asking again reopens the question; cancelling it clears the error and gives the focus back to Buy.
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(T.looksCancel(id)));

    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.queryByTestId(T.looksError(id))).toBeNull();
    expect(screen.getByTestId(T.looksBuy(id))).toHaveFocus();
  });

  it("R3221000 asking again after a failed looks-rung buy shows no stale rung error", async () => {
    server({ tokens: { cosmeticEpic: 1 }, redeem: refusal(400, "bad_request", "that level needs every level below it owned first") });
    await screenOf(owning(VERSION_SKETCH_ID));
    const id = VERSION_SKETCH_FULL_ART_ID;
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(id))).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    expect(screen.queryByTestId(T.looksError(id))).toBeNull();
  });
});

describe("R3349000 a level bought on the Equip or buy screen reveals the card wearing it", () => {
  it("R3349000 a token buy reveals the bought level on this card, marks it new, and Equip follows the reveal", async () => {
    const stub = server({ tokens: { cosmeticEpic: 1 } });
    const id = VERSION_SKETCH_FULL_ART_ID;
    await liveScreen(owning(VERSION_SKETCH_ID), owning(VERSION_SKETCH_ID, id));
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await settle();
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
    expect(screen.getByTestId(G.scene)).toBeTruthy();
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Sketch full art");
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Epic");
    expect(unseenForCard(TOKEN, BIG_D)).toEqual([id]);
    // The screen stays open under the reveal.
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    // The reveal keeps the focus, so Enter and Space reach it and not the rung under it.
    expect(screen.getByTestId(G.scene).contains(document.activeElement)).toBe(true);

    throughReveal();
    expect(screen.queryByTestId(G.scene)).toBeNull();
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByTestId(T.looksEquip(id)));
    expect(row(id)).toHaveAttribute("data-owned", "true");
    expect(screen.getByTestId(T.looksEquip(id))).toBeTruthy();
    expect(screen.queryByTestId(T.looksBuy(id))).toBeNull();
  });

  it("R3349000 a Chase Shard buy reveals the bought chase level on this card and marks it new", async () => {
    const stub = server({ shardFull: true });
    const id = VERSION_SKETCH_FULL_ART_ANIMATED_ID;
    await liveScreen(
      owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID),
      owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID, id),
    );
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("This spends your full Chase Shard bar.");
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await settle();
    expect(stub.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(screen.getByTestId(G.scene)).toBeTruthy();
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Sketch full art, animated");
    expect(unseenForCard(TOKEN, BIG_D)).toEqual([id]);
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    expect(screen.getByTestId(G.scene).contains(document.activeElement)).toBe(true);

    throughReveal();
    expect(screen.queryByTestId(G.scene)).toBeNull();
    expect(screen.getByTestId(T.looks)).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByTestId(T.looksEquip(id)));
    expect(screen.queryByTestId(T.looksBuy(id))).toBeNull();
  });

  it("R3349000 a refused token buy plays no reveal and marks nothing", async () => {
    const refused = refusal(400, "bad_request", "that level needs every level below it owned first");
    const stub = server({ tokens: { cosmeticEpic: 1 }, redeem: refused });
    const id = VERSION_SKETCH_FULL_ART_ID;
    await screenOf(owning(VERSION_SKETCH_ID));
    fireEvent.click(screen.getByTestId(T.looksBuy(id)));
    fireEvent.click(screen.getByTestId(T.looksConfirm(id)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(id))).toBeTruthy();
    });
    expect(stub.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
    expect(screen.queryByTestId(G.scene)).toBeNull();
    expect(unseenForCard(TOKEN, BIG_D)).toEqual([]);
  });

  it("R3349000 a refused Chase Shard buy plays no reveal and marks nothing", async () => {
    const refused = refusal(400, "bad_request", "the Chase Shard bar is not full");
    const chaseId = VERSION_SKETCH_FULL_ART_ANIMATED_ID;
    const chaseStub = server({ shardFull: true, chase: refused });
    await screenOf(owning(VERSION_SKETCH_ID, VERSION_SKETCH_FULL_ART_ID));
    fireEvent.click(screen.getByTestId(T.looksBuy(chaseId)));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("This spends your full Chase Shard bar.");
    fireEvent.click(screen.getByTestId(T.looksConfirm(chaseId)));
    await waitFor(() => {
      expect(screen.getByTestId(T.looksError(chaseId))).toBeTruthy();
    });
    expect(chaseStub.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(screen.queryByTestId(G.scene)).toBeNull();
    expect(unseenForCard(TOKEN, BIG_D)).toEqual([]);
  });

  it("R3349000 the reveal draws over the screen's dialog scrim", () => {
    const sheet = readSheet("src/economy/grantReveal.css").replace(/\/\*[\s\S]*?\*\//g, " ");
    expect(sheet).toMatch(/\.grant-scene\s*\{[^}]*z-index:\s*var\(--z-dialog\);/);
  });
});
