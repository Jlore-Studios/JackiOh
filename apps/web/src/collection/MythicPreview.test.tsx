// R5736000 (#5736): a Mythic or full-art card's hold opens its text (touch, R3893000) or its full-screen art (a mouse,
// R3345000), not the Collection's preview, so its text view and its hover panel each carry a Preview that opens it, and
// with it the card-token offer (R2730000). A card whose hold opens the preview directly shows no Preview button.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { resetCosmeticsForTests } from "../cards/cosmetics.ts";
import { closeFullScreenArt, useFullScreenArt } from "../cards/fullscreen.ts";
import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { INSPECT_DETAIL } from "../cards/inspect/testids.ts";
import { resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import { VERSION_FULL_ART_ID } from "../cards/versions.ts";
import type { TokenBarsResponse } from "../net/api.ts";
import { collectionOf, tokenBars } from "../shop/fixtures.ts";
import { stubServer } from "../test/stubServer.ts";
import { collectionTestid as T } from "./collection.ts";
import { markNewLevels } from "./newLevels.ts";
import OwnedCards from "./OwnedCards.tsx";
import type { HeldTokens } from "./TokenOffer.tsx";

const TOKEN = "token-1";
/** My Pawn, a Core Mythic the collection fixture does not own. */
const MYTHIC = "core-096";
/** Speciesist, a Core Unit (not a Mythic) the collection fixture does not own. */
const UNIT = "core-002";

function defOf(id: string): CardDef {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`the catalog has no ${id}`);
  return def;
}

function held(card: number): HeldTokens {
  return { card, cosmeticRare: 0, cosmeticEpic: 0, cosmeticLegendary: 0, cosmeticPack: 0 };
}

/** One card token held; a redemption answers none held. */
function tokenServer(): ReturnType<typeof stubServer> {
  const bars = (card: number): TokenBarsResponse => ({ ...tokenBars(), tokens: held(card) });
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: bars(1) };
    if (call.method === "POST" && call.path === "/api/tokens/redeem-card") return { status: 200, body: bars(0) };
    if (call.method === "GET" && call.path === "/api/collection") return { status: 200, body: collectionOf() };
    return undefined;
  });
}

/** The card the full-screen art view is open on, or nothing. */
function FullScreenProbe(): React.ReactElement {
  const open = useFullScreenArt();
  return <output data-testid="fullscreen-probe">{open?.defId ?? ""}</output>;
}

function grid(ids: readonly string[]): void {
  render(
    <>
      <OwnedCards collection={collectionOf()} defs={ids.map(defOf)} token={TOKEN} />
      <FullScreenProbe />
    </>,
  );
}

function tile(id: string): HTMLElement {
  return screen.getByTestId(T.card(id));
}

function wait(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function hold(id: string, pointerType: "touch" | "mouse"): void {
  const at = { pointerType, button: 0, pointerId: 1, clientX: 100, clientY: 100 };
  fireEvent.pointerDown(tile(id), at);
  wait(LONG_PRESS_MS);
  fireEvent.pointerUp(tile(id), at);
}

function mouseOver(id: string): HTMLElement {
  fireEvent.pointerEnter(tile(id), { pointerType: "mouse" });
  wait(HOVER_DELAY_MS);
  return screen.getByTestId(T.lookHover);
}

beforeEach(() => {
  localStorage.clear();
  resetCosmeticsForTests();
  resetOwnedFullArtForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, hoverPreviews: true });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  closeFullScreenArt();
  vi.unstubAllGlobals();
  localStorage.clear();
  resetCosmeticsForTests();
  resetOwnedFullArtForTests();
});

describe("R5736000 a Mythic reaches the Collection's preview", () => {
  it("R5736000 a touch hold on an unowned Mythic opens its text, whose Preview offers the card token and redeems it", async () => {
    const server = tokenServer();
    grid([MYTHIC]);

    hold(MYTHIC, "touch");
    const detail = screen.getByTestId(INSPECT_DETAIL);
    expect(detail).toHaveAttribute("data-card", MYTHIC);
    expect(screen.queryByTestId(T.preview)).toBeNull();

    fireEvent.click(within(detail).getByTestId(T.previewOpen));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    const preview = screen.getByTestId(T.preview);
    vi.useRealTimers();
    const offer = await within(preview).findByTestId(T.tokenOffer(MYTHIC));
    expect(offer).toHaveTextContent("Unlock with a card token (1 held)");

    fireEvent.click(offer);
    fireEvent.click(screen.getByTestId(T.tokenOfferConfirm(MYTHIC)));
    await vi.waitFor(() => {
      expect(server.to("POST", "/api/tokens/redeem-card")).toHaveLength(1);
    });
    expect(server.to("POST", "/api/tokens/redeem-card")[0]?.body).toEqual({ cardId: MYTHIC });
  });

  it("R5736000 the text view's Equip or buy opens the Mythic's looks screen", () => {
    tokenServer();
    grid([MYTHIC]);

    hold(MYTHIC, "touch");
    fireEvent.click(within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(T.looksOpen));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    expect(screen.getByTestId(T.looks)).toBeInTheDocument();
  });

  it("R5736000 the hover panel's Preview opens the Mythic's preview, and a mouse hold still opens its full-screen art", async () => {
    tokenServer();
    grid([MYTHIC]);

    hold(MYTHIC, "mouse");
    expect(screen.getByTestId("fullscreen-probe")).toHaveTextContent(MYTHIC);
    expect(screen.queryByTestId(T.preview)).toBeNull();
    act(() => {
      closeFullScreenArt();
    });

    fireEvent.click(within(mouseOver(MYTHIC)).getByTestId(T.previewOpen));
    expect(screen.queryByTestId(T.lookHover)).toBeNull();
    const preview = screen.getByTestId(T.preview);
    vi.useRealTimers();
    expect(await within(preview).findByTestId(T.tokenOffer(MYTHIC))).toHaveTextContent("Unlock with a card token (1 held)");
  });

  it("R5736000 a card that is not a Mythic still opens the preview on a hold, and its hover panel has no Preview", () => {
    tokenServer();
    grid([UNIT]);

    expect(within(mouseOver(UNIT)).queryByTestId(T.previewOpen)).toBeNull();
    fireEvent.pointerLeave(tile(UNIT), { pointerType: "mouse" });

    hold(UNIT, "touch");
    expect(screen.getByTestId(T.preview)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
  });

  it("R5736000 a touch hold on a Mythic marked New clears the mark", () => {
    tokenServer();
    markNewLevels(TOKEN, [{ id: VERSION_FULL_ART_ID, cardId: MYTHIC }]);
    grid([MYTHIC]);
    expect(tile(MYTHIC)).toHaveAttribute("data-new", "true");

    hold(MYTHIC, "touch");
    expect(screen.getByTestId(INSPECT_DETAIL)).toBeInTheDocument();
    expect(tile(MYTHIC)).not.toHaveAttribute("data-new");
  });
});
