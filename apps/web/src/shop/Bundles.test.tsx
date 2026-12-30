// R10042002: the hero bundles as the Shop shows and sells them, whole, partly owned and owned in full. Every number is
// the fixture's (CLAUDE.md rule 7).

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { fakeAudioEngine, seedSoundTables } from "../audio/test/fakeAudio.ts";
import { grantTestid as G } from "../economy/GrantReveal.tsx";
import { __resetWalletForTests } from "../economy/wallet.ts";
import type { ShopResponse } from "../net/api.ts";
import { clearReadCache } from "../net/readCache.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { stubServer, type StubServer } from "../test/stubServer.ts";
import CosmeticOffers from "./CosmeticOffers.tsx";
import { shopInfo } from "./fixtures.ts";
import { shopTestid as T } from "./shop.ts";

const BUNDLE = "/api/shop/bundle";

async function shown(shop: ShopResponse = shopInfo()): Promise<StubServer> {
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/shop") return { status: 200, body: shop };
    if (call.method === "GET" && call.path === "/api/wallet") return { status: 200, body: { jlore: shop.jlore } };
    if (call.method === "POST" && call.path === BUNDLE) {
      return { status: 200, body: { jlore: 4695, granted: ["picture-drone", "frame-circuit"] } };
    }
    return undefined;
  });
  render(<CosmeticOffers token="token-1" />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  return server;
}

function open(id: string): HTMLElement {
  fireEvent.click(screen.getByTestId(T.offer(id)));
  return screen.getByTestId(T.offerDetail);
}

beforeEach(() => {
  vi.useFakeTimers();
  setAudioEngineForTests(fakeAudioEngine());
  seedSoundTables();
  clearReadCache();
  __resetWalletForTests();
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  vi.useRealTimers();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

describe("R10042002 the hero bundles", () => {
  it("R10042002 a whole bundle shows its price and what its pieces cost by name", async () => {
    await shown();
    expect(screen.getByTestId(T.offer("bundle-gary"))).toHaveTextContent("Gary the Gambler bundle");
    expect(screen.getByTestId(T.offerPrice("bundle-gary"))).toHaveTextContent("515 Jlore");
    expect(screen.getByTestId(T.offerApart("bundle-gary"))).toHaveTextContent("900 Jlore one by one");
    const detail = within(open("bundle-gary"));
    for (const piece of shopInfo().bundles[0]?.pieces ?? []) {
      expect(detail.getByTestId(T.offerPiece(piece.cosmeticId))).toHaveTextContent(`${String(piece.price)} Jlore`);
    }
  });

  it("R10042002 a piece pressed is looked at, the picture and the frame on each other", async () => {
    await shown();
    const detail = within(open("bundle-gary"));
    fireEvent.click(detail.getByTestId(T.offerPiece("picture-dice")));
    const face = detail.getByTestId(faceTestid);
    expect(face).toHaveAttribute("data-picture", "picture-dice");
    expect(face).toHaveAttribute("data-frame-worn", "frame-ink");
    fireEvent.click(detail.getByTestId(T.offerPiece("emote-dice")));
    expect(detail.queryByTestId(faceTestid)).toBeNull();
  });

  it("R10042002 a bundle partly owned marks those pieces, costs the rest, and grants the rest", async () => {
    const server = await shown();
    expect(screen.getByTestId(T.offerPrice("bundle-shredder"))).toHaveTextContent("305 Jlore");
    const detail = within(open("bundle-shredder"));
    expect(detail.getByTestId(T.offerPiece("portrait-shredder"))).toHaveTextContent("Owned");
    expect(detail.getByTestId(T.offerPiece("picture-drone"))).toHaveTextContent("102 Jlore");
    fireEvent.click(detail.getByTestId(T.offerBuy));
    fireEvent.click(screen.getByTestId(T.offerConfirm));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(server.to("POST", BUNDLE).map((call) => call.body)).toEqual([{ bundleId: "bundle-shredder" }]);
    // The rarest last: each granted piece arrives in turn.
    expect(screen.getByTestId(G.scene)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(G.scene));
    expect(screen.getByTestId(G.item(1))).toBeInTheDocument();
  });

  it("R10042002 a bundle owned in full is marked owned and has no Buy", async () => {
    const whole = shopInfo();
    const bundles = whole.bundles.map((bundle) => ({ ...bundle, price: 0, apart: 0, pieces: bundle.pieces.map((piece) => ({ ...piece, owned: true })) }));
    await shown({ ...whole, bundles });
    expect(screen.getByTestId(T.offerOwned("bundle-gary"))).toHaveTextContent("Owned");
    expect(screen.queryByTestId(T.offerPrice("bundle-gary"))).toBeNull();
    expect(within(open("bundle-gary")).queryByTestId(T.offerBuy)).toBeNull();
  });
});
