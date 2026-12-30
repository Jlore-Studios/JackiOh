// R10042001, R10042003: the featured cosmetics as the Shop shows, previews and sells them. Every number is the
// fixture's, none a shipped one, so what is on screen is the answer's (CLAUDE.md rule 7).

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { fakeAudioEngine, seedSoundTables, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { collectionTestid as C } from "../collection/collection.ts";
import { grantTestid as G } from "../economy/GrantReveal.tsx";
import { __resetWalletForTests } from "../economy/wallet.ts";
import { resetFxSettingsForTests } from "../fx/settings.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { ShopResponse } from "../net/api.ts";
import { clearReadCache } from "../net/readCache.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { __resetSettingsForTests } from "../settings/store.ts";
import { refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import CosmeticOffers from "./CosmeticOffers.tsx";
import { shopInfo } from "./fixtures.ts";
import { shopTestid as T } from "./shop.ts";

const TOKEN = "token-1";
const FEATURED = "/api/shop/featured";

let engine: FakeAudioEngine;

type Setup = { shop?: () => ShopResponse; jlore?: number; buy?: () => Reply | Promise<Reply> };

function serve({ shop = () => shopInfo(), jlore = 5000, buy }: Setup = {}): StubServer {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/shop") return { status: 200, body: shop() };
    if (call.method === "GET" && call.path === "/api/wallet") return { status: 200, body: { jlore } };
    if (call.method === "GET" && call.path === "/api/profile") {
      return { status: 200, body: { id: "p", email: null, status: "active", record: { wins: 0, losses: 0, draws: 0 }, winRate: null, face: { picture: null, frame: "frame-circuit" } } };
    }
    if (call.method === "POST" && call.path === FEATURED) return buy?.();
    return undefined;
  });
}

async function flush(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
}

async function shown(setup?: Setup, onBought?: (bought: unknown) => void): Promise<StubServer> {
  const server = serve(setup);
  render(<CosmeticOffers token={TOKEN} onBought={onBought} />);
  await flush();
  return server;
}

function open(id: string): HTMLElement {
  fireEvent.click(screen.getByTestId(T.offer(id)));
  return screen.getByTestId(T.offerDetail);
}

async function confirmBuy(): Promise<void> {
  fireEvent.click(screen.getByTestId(T.offerBuy));
  fireEvent.click(screen.getByTestId(T.offerConfirm));
  await flush();
}

beforeEach(() => {
  vi.useFakeTimers();
  engine = fakeAudioEngine();
  setAudioEngineForTests(engine);
  seedSoundTables();
  clearReadCache();
  __resetWalletForTests();
  signIn(TOKEN);
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  vi.useRealTimers();
  vi.unstubAllGlobals();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetLocaleForTests();
  window.localStorage.clear();
});

describe("R10042001 the featured cosmetics", () => {
  it("R10042001 each shows its name, kind, rarity and price or its owned mark, and the time left is shown", async () => {
    await shown();
    const yile = screen.getByTestId(T.offer("portrait-yile"));
    expect(yile).toHaveTextContent("Yile");
    expect(yile).toHaveTextContent("Hero · Mythic");
    expect(screen.getByTestId(T.offerPrice("portrait-yile"))).toHaveTextContent("940 Jlore");
    expect(screen.getByTestId(T.offerPrice("emote-crown"))).toHaveTextContent("310 Jlore");
    expect(screen.getByTestId(T.offerOwned("frame-ink"))).toHaveTextContent("Owned");
    expect(screen.queryByTestId(T.offerPrice("frame-ink"))).toBeNull();
    // 100,800,000 ms: a day and four hours.
    expect(screen.getByTestId(T.endsIn)).toHaveTextContent("New ones in 1d 4h");
  });

  it("R10042001 the section is read again when its time is up, and shows the new items", async () => {
    let answer = shopInfo({ endsInMs: 90_000 });
    const server = await shown({ shop: () => answer });
    answer = shopInfo({ featured: [{ cosmeticId: "portrait-ky", price: 940, owned: false }] });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(89_000);
    });
    expect(server.to("GET", "/api/shop")).toHaveLength(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_000);
    });
    expect(server.to("GET", "/api/shop")).toHaveLength(2);
    expect(screen.getByTestId(T.offer("portrait-ky"))).toBeInTheDocument();
    expect(screen.queryByTestId(T.offer("portrait-yile"))).toBeNull();
  });

  it("R10042001 a failed read says so and Try again reads once more", async () => {
    let up = false;
    stubServer((call) => {
      if (call.path !== "/api/shop") return undefined;
      return up ? { status: 200, body: shopInfo() } : refusal(503, "internal", "the shop is closed");
    });
    render(<CosmeticOffers token={TOKEN} />);
    await flush();
    expect(screen.getByTestId(T.offersLoadError)).toHaveTextContent("the shop is closed");
    up = true;
    fireEvent.click(screen.getByTestId(T.offersRetry));
    await flush();
    expect(screen.getByTestId(T.featuredCosmetics)).toBeInTheDocument();
  });

  it("R10042001 an owned one has no Buy, and a short wallet says how much is missing", async () => {
    await shown({ jlore: 300 });
    expect(within(open("frame-ink")).queryByTestId(T.offerBuy)).toBeNull();
    cleanup();
    clearReadCache();
    await shown({ jlore: 300 });
    open("portrait-yile");
    expect(screen.getByTestId(T.offerShortfall)).toHaveTextContent("Short by 640 Jlore");
    expect(screen.getByTestId(T.offerBuy)).toBeDisabled();
  });

  it("R10042001 Buy asks first, a double press sends one request, and the purchase is revealed and read again", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    const onBought = vi.fn();
    const server = await shown(
      {
        buy: () =>
          new Promise<Reply>((resolve) => {
            answer = resolve;
          }),
      },
      onBought,
    );
    open("portrait-yile");
    fireEvent.click(screen.getByTestId(T.offerBuy));
    expect(screen.getByTestId(T.offerAsk)).toHaveTextContent("Buy Yile, Acceleration Supremacist portrait for 940 Jlore?");
    expect(server.to("POST", FEATURED), "asking spends nothing").toHaveLength(0);
    const confirm = screen.getByTestId(T.offerConfirm);
    fireEvent.click(confirm);
    fireEvent.click(confirm);
    await flush();
    const sent = server.to("POST", FEATURED);
    expect(sent).toHaveLength(1);
    expect(sent[0]?.body).toEqual({ cosmeticId: "portrait-yile" });
    expect(sent[0]?.headers["idempotency-key"]).toBeTruthy();
    answer({ status: 200, body: { jlore: 4060, granted: ["portrait-yile"] } });
    await flush();
    expect(onBought).toHaveBeenCalledWith({ jlore: 4060, granted: ["portrait-yile"] });
    expect(screen.queryByTestId(T.offerDetail)).toBeNull();
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Yile, Acceleration Supremacist portrait · Mythic");
    expect(server.to("GET", "/api/shop")).toHaveLength(2);
  });

  it("R10042001 a refusal shows the server's words, keeps the balance and buys nothing", async () => {
    const onBought = vi.fn();
    await shown({ buy: () => refusal(409, "conflict", "that cosmetic is already owned") }, onBought);
    open("portrait-yile");
    await confirmBuy();
    expect(screen.getByTestId(T.offerError)).toHaveTextContent("that cosmetic is already owned");
    expect(onBought).not.toHaveBeenCalled();
    expect(screen.queryByTestId(T.offerShortfall)).toBeNull();
    expect(screen.queryByTestId(G.scene)).toBeNull();
  });

  it("R10042001 one no longer featured leaves the section, and the reason stays on screen", async () => {
    let answer = shopInfo();
    await shown({
      shop: () => answer,
      buy: () => {
        answer = shopInfo({ featured: [] });
        return refusal(409, "conflict", "that cosmetic is no longer featured");
      },
    });
    open("portrait-yile");
    await confirmBuy();
    expect(screen.queryByTestId(T.offerDetail)).toBeNull();
    expect(screen.getByTestId(T.offerError)).toHaveTextContent("that cosmetic is no longer featured");
  });
});

describe("R10042003 a cosmetic is tried before it is bought", () => {
  it("R10042003 a hero plays its entrance and says its lines", async () => {
    await shown();
    const detail = within(open("portrait-yile"));
    expect(detail.queryByTestId("hero-entrance")).toBeNull();
    fireEvent.click(detail.getByTestId(C.heroEntrance));
    expect(detail.getByTestId("hero-entrance")).toHaveAttribute("data-hero", "yile");
    fireEvent.click(detail.getByTestId(C.heroLine("greetings")));
    expect(engine.playVoice).toHaveBeenCalledTimes(1);
  });

  it("R10042003 an emote plays with its sound", async () => {
    await shown();
    const detail = within(open("emote-crown"));
    fireEvent.click(detail.getByTestId(C.emotePlay));
    expect(detail.getByTestId("emote-bubble")).toHaveAttribute("data-emoji", "crown");
    expect(engine.playSfx).toHaveBeenCalledWith("emoteCrown");
  });

  it("R10042003 a picture is drawn in the frame the account wears", async () => {
    await shown();
    const detail = within(open("picture-crown"));
    await flush();
    const face = detail.getByTestId(faceTestid);
    expect(face).toHaveAttribute("data-picture", "picture-crown");
    expect(face).toHaveAttribute("data-frame-worn", "frame-circuit");
  });
});
