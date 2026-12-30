// The Jlore shop and cosmetic packs (#1309, #1667): a spent slot's points fly into both bars (R1953000), and Buy
// waits while another spend of the tab is out (R2378000). The tier filters use crafted registries: the shipped
// one holds no Legendary or Mythic a token could reach.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import { GLOBAL_PACK_NAME, PACKS_BUY_MAX, PACK_PRICE_JLORE } from "@jackioh/server-config";
import { SHIPPED_SETS } from "@jackioh/shared";

import { CHINESE } from "../cards/chinese.ts";
import { DEFAULT_CARD_COSMETICS, readCardPicks, readCosmetics, resetCosmeticsForTests, writeCosmetics } from "../cards/cosmetics.ts";
import { setMarkOf } from "../cards/setMark.ts";
import { REVEAL_STAGGER_MS, flightsMs, segmentMs } from "../economy/bars.ts";
import { __resetWalletForTests, announceWallet } from "../economy/wallet.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { formatNumber, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import zhCN from "../i18n/zh-CN.json";
import { keptPaths, type BoughtPackResponse, type CollectionResponse, type OpenedCosmeticPackResponse, type OwnedCosmeticsResponse } from "../net/api.ts";
import { clearReadCache, expireRead } from "../net/readCache.ts";
import { whileSpending } from "../net/spending.ts";
import { openedPack, packsInfo } from "../packs/fixtures.ts";
import { resetTrayForTests, useTray } from "../packs/HeldPacksTray.tsx";
import { emblemOf } from "../packs/PackObject.tsx";
import { packName, packTestid } from "../packs/packs.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { expectEmptyState } from "../test/empty.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { refusal, stubServer, type Reply } from "../test/stubServer.ts";
import { grantTestid as G } from "../economy/GrantReveal.tsx";
import CosmeticPacks from "./CosmeticPacks.tsx";
import { storefrontTopBarTestid } from "./StorefrontTopBar.tsx";
import Shop from "./Shop.tsx";
import {
  collectionOf,
  cosmeticPacksFull,
  cosmeticPacksInfo,
  openedCosmeticPack,
  ownedCosmeticsOf,
  walletInfo,
} from "./fixtures.ts";
import {
  REGISTRY,
  SHOP_FLY_MS,
  STAGE_PACKS_MAX,
  affordableCount,
  buyCap,
  buyableThere,
  chaseCandidates,
  clampCount,
  cosmeticSlotOutcome,
  quantitiesOf,
  packRows,
  shopPacks,
  shopTestid as T,
  shortfallOf,
  withBought,
  type RegistryCosmetic,
} from "./shop.ts";

vi.mock("../economy/wallet.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../economy/wallet.ts")>();
  return { ...actual, announceWallet: vi.fn(actual.announceWallet) };
});

beforeEach(() => {
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetTrayForTests();
  clearReadCache();
  __resetWalletForTests();
  vi.mocked(announceWallet).mockClear();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetLocaleForTests();
  window.localStorage.clear();
});

describe("#1309 the shop model", () => {
  it("a short wallet owes the difference, a covered price owes nothing", () => {
    expect(shortfallOf(100, 37)).toBe(63);
    expect(shortfallOf(100, 100)).toBe(0);
    expect(shortfallOf(100, 250)).toBe(0);
  });

  it("#5819 the wallet covers a whole number of packs, none below one pack's price", () => {
    expect(affordableCount(37, PACK_PRICE_JLORE)).toBe(0);
    expect(affordableCount(PACK_PRICE_JLORE, PACK_PRICE_JLORE)).toBe(1);
    expect(affordableCount(250, PACK_PRICE_JLORE)).toBe(2);
  });

  it("#5819 one buy takes the server's cap, and no more than the wallet covers", () => {
    expect(buyCap(PACKS_BUY_MAX * PACK_PRICE_JLORE + 500, PACK_PRICE_JLORE)).toBe(PACKS_BUY_MAX);
    expect(buyCap(3 * PACK_PRICE_JLORE, PACK_PRICE_JLORE)).toBe(3);
    expect(buyCap(37, PACK_PRICE_JLORE)).toBe(0);
  });

  it("#5819 the stepper pins its count to a quantity, at least one pack", () => {
    expect(clampCount(0, 3)).toBe(1);
    expect(clampCount(2, 3)).toBe(2);
    expect(clampCount(4, 3)).toBe(3);
    expect(clampCount(1, 0)).toBe(1);
  });

  it("R1953000 a cosmetic slot says what it became, a spent one the points the server gave each bar", () => {
    const [foil, , bars] = openedCosmeticPack().slots;
    expect(cosmeticSlotOutcome(foil!, 0)).toBe("New cosmetic: Mr. Vanilla full art");
    expect(cosmeticSlotOutcome(bars!, 4)).toBe("Duplicate: +4 card token bar, +4 cosmetic token bar");
  });

  it("R3015004 a level is a chase only on a card where every level below it is owned", () => {
    // Gary's retired full art on core-004: Full art's first level there (R3015006).
    const quantities = quantitiesOf(collectionOf());
    const owned = ownedCosmeticsOf();
    expect(buyableThere("version-full-art-animated", "core-004", owned), "the next level").toBe(true);
    expect(buyableThere("version-full-art", "core-004", owned), "owned there").toBe(false);
    expect(buyableThere("version-full-art-signed", "core-004", owned), "its animated level is not owned").toBe(false);
    expect(buyableThere("version-full-art-animated", "core-008", owned), "core-008 holds no Full art").toBe(false);
    const ids = chaseCandidates(owned, quantities).map((entry) => entry.id);
    expect(ids).toContain("version-full-art-animated");
    expect(ids, "no card the account owns holds Full art's animated level").not.toContain("version-full-art-signed");
  });

  it("a full shard bar buys Legendary or Mythic, a chase included, and nothing below", () => {
    const registry: RegistryCosmetic[] = [
      { id: "epic-foil", kind: "foil", name: "Epic foil", rarity: "Epic", default: false, starter: false, chase: false },
      {
        id: "legendary-foil",
        kind: "foil",
        name: "Legendary foil",
        rarity: "Legendary",
        default: false,
        starter: false,
        chase: false,
      },
      {
        id: "mythic-table",
        kind: "table",
        name: "Mythic table",
        rarity: "Mythic",
        default: false,
        starter: false,
        chase: false,
      },
      {
        id: "chase-foil",
        kind: "foil",
        name: "Chase foil",
        rarity: "Mythic",
        default: false,
        starter: false,
        chase: true,
      },
      {
        id: "starter-mythic",
        kind: "foil",
        name: "Starter mythic",
        rarity: "Mythic",
        default: false,
        starter: true,
        chase: false,
      },
    ];
    const quantities = quantitiesOf(collectionOf());
    const owned = ownedCosmeticsOf({ cards: [], account: [] });
    const ids = chaseCandidates(owned, quantities, registry).map((entry) => entry.id);
    expect(ids).toEqual(["legendary-foil", "mythic-table", "chase-foil"]);

    const bought = ownedCosmeticsOf({ cards: [], account: ["mythic-table"] });
    expect(chaseCandidates(bought, quantities, registry).map((entry) => entry.id)).toEqual([
      "legendary-foil",
      "chase-foil",
    ]);
  });

  it("R2755000 never offers the Jlorious card back, Mythic as it is, owned or not", () => {
    const quantities = quantitiesOf(collectionOf());
    const nothing = ownedCosmeticsOf({ cards: [], account: [] });
    const shipped = chaseCandidates(nothing, quantities).map((entry) => entry.id);
    expect(shipped).not.toContain("card-back-jlorious");
    expect(shipped).toContain("card-back-nebula");
  });

  it("R3335002 the Chase Shard offers no Fleet reward or the Jlorious Starship", () => {
    const quantities = quantitiesOf(collectionOf());
    const nothing = ownedCosmeticsOf({ cards: [], account: [] });
    const shipped = chaseCandidates(nothing, quantities).map((entry) => entry.id);
    const earned = REGISTRY.filter((entry) => entry.track !== undefined || entry.jlorious === true);
    expect(earned.filter((entry) => entry.rarity === "Legendary" || entry.rarity === "Mythic").length).toBeGreaterThan(0);
    expect(earned.map((entry) => entry.id)).toContain("starship-hull-jlorious");
    for (const entry of earned) expect(shipped, entry.id).not.toContain(entry.id);
    expect(shipped.filter((id) => id.startsWith("starship-"))).toEqual([]);
    // A registry's Legendary Fleet reward is no chase however it is marked, and a Legendary one beside it still is.
    const registry: RegistryCosmetic[] = [
      { id: "fleet-trail", kind: "starshipTrail", name: "Fleet trail", rarity: "Legendary", default: false, starter: false, chase: true, track: "fleet", trackLevel: 14 },
      { id: "jlorious-hull", kind: "starshipHull", name: "Jlorious hull", rarity: "Mythic", default: false, starter: false, chase: true, jlorious: true },
      { id: "legendary-table", kind: "table", name: "Legendary table", rarity: "Legendary", default: false, starter: false, chase: true },
    ];
    expect(chaseCandidates(nothing, quantities, registry).map((entry) => entry.id)).toEqual(["legendary-table"]);
  });
});

function shopServer(answers: { wallet?: Reply; buy?: Reply | Promise<Reply> } = {}): ReturnType<typeof stubServer> {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/packs") return { status: 200, body: packsInfo() };
    if (call.method === "GET" && call.path === "/api/wallet") {
      return answers.wallet ?? { status: 200, body: walletInfo() };
    }
    if (call.method === "POST" && call.path === "/api/packs/buy") {
      return (
        answers.buy ?? {
          status: 200,
          body: { pack: "Core", jlore: 150, unopened: 3 } satisfies BoughtPackResponse,
        }
      );
    }
    return undefined;
  });
}

const TOKEN = "token-1";
const text = (id: string): string => screen.getByTestId(id).textContent ?? "";

function TrayProbe(): ReactElement {
  const tray = useTray();
  return <span data-testid="tray-probe">{tray.open ? `open:${tray.pack ?? ""}` : "closed"}</span>;
}

async function openDetail(pack: string): Promise<void> {
  fireEvent.click(await screen.findByTestId(T.tile(pack)));
  expect(await screen.findByTestId(T.detail)).toBeInTheDocument();
}

describe("#1309 the Jlore shop", () => {
  it("R711000 grouped Shop wallet and ten-pack total", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 2500 } } });
    render(<Shop token={TOKEN} />);
    expect(await screen.findByTestId(T.wallet)).toHaveTextContent(`${formatNumber(2500)} Jlore`);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.quick(10)));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("10");
    expect(screen.getByTestId(T.total)).toHaveTextContent(`${formatNumber(10 * PACK_PRICE_JLORE)} Jlore`);
  });

  it("R9217000 the quick amount that matches the quantity is on, reached by + or - too, and 3 lights none", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 2500 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");

    const lit = (): number[] =>
      [1, 5, 10].filter((pick) => {
        const button = screen.getByTestId(T.quick(pick));
        expect(button).toHaveClass("button-toggle");
        return button.getAttribute("aria-pressed") === "true";
      });
    expect(lit()).toEqual([1]);
    fireEvent.click(screen.getByTestId(T.quick(5)));
    expect(lit()).toEqual([5]);
    fireEvent.click(screen.getByTestId(T.quick(1)));
    fireEvent.click(screen.getByTestId(T.inc));
    fireEvent.click(screen.getByTestId(T.inc));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("3");
    expect(lit()).toEqual([]);
    fireEvent.click(screen.getByTestId(T.inc));
    fireEvent.click(screen.getByTestId(T.inc));
    expect(lit()).toEqual([5]);
    fireEvent.click(screen.getByTestId(T.quick(10)));
    fireEvent.click(screen.getByTestId(T.dec));
    expect(lit()).toEqual([]);
    fireEvent.click(screen.getByTestId(T.inc));
    expect(lit()).toEqual([10]);
  });

  it("#5819 a short wallet's tile opens a detail whose Buy waits and names the shortfall", async () => {
    shopServer();
    render(<Shop token={TOKEN} />);
    expect(await screen.findByTestId(T.wallet)).toHaveTextContent("37 Jlore");

    await openDetail("Core");
    expect(screen.getByTestId(T.buy("Core"))).toBeDisabled();
    expect(screen.getByTestId(T.shortfall("Core"))).toHaveTextContent("Short by 63 Jlore");
    expect(screen.queryByTestId(T.detailError)).toBeNull();
  });

  it("#2115 the shop waits as a rows skeleton, and the wallet takes its place when the reads answer", async () => {
    shopServer();
    render(<Shop token={TOKEN} />);

    expectSkeleton(screen.getByTestId(T.loading), "rows");
    expect(screen.getByTestId(T.loading)).toHaveTextContent("Loading your shop…");
    expect(screen.queryByTestId(T.wallet)).toBeNull();

    expect(await screen.findByTestId(T.wallet)).toHaveTextContent("37 Jlore");
    expect(screen.queryByTestId(T.loading)).toBeNull();
    expect(screen.queryByText("Loading your shop…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("#5819 a server refusal shows its reason and changes nothing on screen", async () => {
    const server = shopServer({
      wallet: { status: 200, body: { jlore: 250 } },
      buy: refusal(409, "conflict", "not enough Jlore for a card pack"),
    });
    const onChanged = vi.fn<() => void>();
    render(<Shop token={TOKEN} onChanged={onChanged} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));

    expect(await screen.findByTestId(T.detailError)).toHaveTextContent("not enough Jlore for a card pack");
    expect(text(T.wallet)).toBe("250 Jlore");
    expect(text(T.held("Core"))).toBe("2 owned");
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/buy")[0]?.body).toEqual({ pack: "Core", count: 1 });
    expect(onChanged, "a refusal changed nothing to tell the page").not.toHaveBeenCalled();
    expect(announceWallet, "nor to tell the pills").not.toHaveBeenCalled();
    expect(screen.queryByTestId(T.fly("Core")), "no pack flew").toBeNull();
    expect(screen.getByTestId(T.detail), "the question closed back to the detail").toBeInTheDocument();
    expect(screen.queryByTestId(T.bought)).toBeNull();
    expect(screen.getByTestId(T.buy("Core")), "Buy takes the next try").toBeEnabled();
  });

  it("#2053 a failed read says why in the reader's language", async () => {
    await setLocale("zh-CN");
    shopServer({ wallet: { status: 500 } });
    render(<Shop token={TOKEN} />);
    // R7364000
    const failed = await screen.findByTestId(T.loadError);
    expect(failed).toHaveTextContent("卡包未能加载。");
    expect(failed).toHaveTextContent("我们这边出了点问题。请稍后再试。");
    expect(failed).toHaveTextContent("错误 500");
  });

  it("#2053 a refused buy says why in the reader's language", async () => {
    await setLocale("zh-CN");
    shopServer({ wallet: { status: 200, body: { jlore: 250 } }, buy: { status: 500 } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));

    expect(await screen.findByTestId(T.detailError)).toHaveTextContent("服务器返回了 500");
  });

  it("#2053 a server sentence the dictionary lacks stays English for a reader of Chinese", async () => {
    await setLocale("zh-CN");
    shopServer({
      wallet: { status: 200, body: { jlore: 250 } },
      buy: refusal(409, "conflict", "the inventory refused a bought pack"),
    });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));

    expect(await screen.findByTestId(T.detailError)).toHaveTextContent("the inventory refused a bought pack");
  });

  it("#5819 confirming a buy moves the wallet and the count from the answer, and tells the page", async () => {
    const server = shopServer({
      wallet: { status: 200, body: { jlore: 550 } },
      buy: { status: 200, body: { pack: "Core", jlore: 50, unopened: 7 } satisfies BoughtPackResponse },
    });
    const onChanged = vi.fn<() => void>();
    render(<Shop token={TOKEN} onChanged={onChanged} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.quick(5)));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("5");
    expect(screen.getByTestId(T.total)).toHaveTextContent("500 Jlore");
    fireEvent.click(screen.getByTestId(T.buy("Core")));

    expect(screen.getByRole("alertdialog")).toHaveTextContent("Buy 5 × Core pack for 500 Jlore?");
    fireEvent.click(screen.getByTestId(T.confirm));

    // The confirmation names the count bought, not the one the lowered wallet now covers.
    expect(await screen.findByTestId(T.bought)).toHaveTextContent("5 × Core pack added to your unopened packs.");
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/buy")[0]?.body).toEqual({ pack: "Core", count: 5 });
    expect(server.to("GET", "/api/packs"), "no pack read follows").toHaveLength(1);
    expect(server.to("GET", "/api/wallet"), "no wallet read follows").toHaveLength(1);
    expect(text(T.wallet)).toBe("50 Jlore");
    expect(text(T.held("Core"))).toBe("7 owned");
    expect(screen.getByTestId(T.shortfall("Core"))).toHaveTextContent("Short by 50 Jlore");
    expect(screen.queryByTestId(T.detailError)).toBeNull();
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("#5819 the grid shows one tile per shipped pack kind with the server's price and held count", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);

    expect(shopPacks()[0], "the global pack first").toBe(GLOBAL_PACK_NAME);
    expect(screen.getByTestId(T.grid)).toBeInTheDocument();
    for (const pack of shopPacks()) {
      const tile = screen.getByTestId(T.tile(pack));
      expect(tile.tagName, "a tile is a button").toBe("BUTTON");
      const object = screen.getByTestId(T.packObject(pack));
      expect(tile, pack).toContainElement(object);
      expect(object, pack).toHaveAttribute("data-pack", pack);
      expect(object, pack).toHaveAttribute("data-size", "shelf");
      expect(object, pack).toHaveAttribute("data-state", "idle");
      expect(tile, pack).toHaveTextContent(packName(pack));
      expect(screen.getByTestId(T.price(pack))).toHaveTextContent(`${String(PACK_PRICE_JLORE)} Jlore`);
      expect(screen.queryByTestId(T.fly(pack)), `${pack} flew nothing yet`).toBeNull();
    }
    expect(text(T.held("Core"))).toBe("2 owned");
    expect(text(T.held(GLOBAL_PACK_NAME))).toBe("1 owned");
    for (const pack of shopPacks().filter((pack) => pack !== "Core" && pack !== GLOBAL_PACK_NAME)) {
      expect(screen.queryByTestId(T.held(pack)), `${pack} is held none of`).toBeNull();
    }
    expect(screen.queryByTestId(T.detail), "no tile tapped, no detail").toBeNull();
  });

  it("R10187000 the packs stand in one row per set family, the global pack first, each led by its set's mark", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);

    const rows = within(screen.getByTestId(T.grid)).getAllByRole("group");
    expect(rows.map((row) => row.dataset.testid)).toEqual(packRows().map(({ set }) => T.row(set)));
    const drawn = rows.map((row) => [...row.querySelectorAll<HTMLElement>(".pack-object")].map((object) => object.dataset.pack));
    expect(drawn[0]).toEqual([GLOBAL_PACK_NAME]);
    expect(drawn.flat().sort(), "every pack once").toEqual([...shopPacks()].sort());

    expect(rows[0]).toHaveAccessibleName("All sets");
    expect(rows[0]!.querySelector(".shop-row__mark")).toHaveAttribute("src", emblemOf(GLOBAL_PACK_NAME));
    for (const { set } of packRows().slice(1)) {
      const row = screen.getByTestId(T.row(set));
      expect(SHIPPED_SETS, `${set} is a set`).toContain(set);
      expect(row, set).toHaveAccessibleName(set);
      expect(row.querySelector(".shop-row__mark"), set).toHaveAttribute("src", setMarkOf(set).src);
    }
    const stinky = drawn[packRows().findIndex(({ set }) => set === "Stinkyscape")]!;
    expect(stinky, "a family stands together, apart as its sets shipped").toEqual(["Stinkyscape", "Stinkyscape+", "Stinkyscape++"]);
  });

  it("R10187000 a price stands on its plate with the Jlore mark, and its words are unchanged", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");

    for (const [id, words] of [
      [T.price("Core"), `${String(PACK_PRICE_JLORE)} Jlore`],
      [T.total, `${String(PACK_PRICE_JLORE)} Jlore`],
      [T.wallet, "250 Jlore"],
    ] as const) {
      const plate = screen.getByTestId(id);
      expect(plate, id).toHaveClass("shop-plate");
      expect(plate.querySelector("svg.jlore-pill__coin"), id).toHaveAttribute("aria-hidden", "true");
      expect(plate.textContent, id).toBe(words);
    }
  });

  it("#5819 the quantity is capped by the server's cap and by what the wallet covers", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: PACKS_BUY_MAX * PACK_PRICE_JLORE + 500 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");

    for (const pick of [1, 5, 10]) expect(screen.getByTestId(T.quick(pick))).toBeEnabled();
    fireEvent.click(screen.getByTestId(T.quick(10)));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("10");
    for (let at = 10; at < PACKS_BUY_MAX; at += 1) fireEvent.click(screen.getByTestId(T.inc));
    expect(screen.getByTestId(T.qty)).toHaveTextContent(String(PACKS_BUY_MAX));
    expect(screen.getByTestId(T.inc)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.inc));
    expect(screen.getByTestId(T.qty)).toHaveTextContent(String(PACKS_BUY_MAX));
    expect(screen.getByTestId(T.total)).toHaveTextContent(`${formatNumber(PACKS_BUY_MAX * PACK_PRICE_JLORE)} Jlore`);
    expect(screen.queryByTestId(T.shortfall("Core"))).toBeNull();
    expect(screen.getByTestId(T.buy("Core"))).toBeEnabled();
    cleanup();
    // The rich wallet stays kept under the token: forget it, or the next visit opens on it.
    clearReadCache();

    shopServer({ wallet: { status: 200, body: { jlore: 3 * PACK_PRICE_JLORE + 50 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");

    expect(screen.getByTestId(T.quick(1))).toBeEnabled();
    expect(screen.getByTestId(T.quick(5))).toBeDisabled();
    expect(screen.getByTestId(T.quick(10))).toBeDisabled();
    expect(screen.getByTestId(T.qty)).toHaveTextContent("1");
    fireEvent.click(screen.getByTestId(T.inc));
    fireEvent.click(screen.getByTestId(T.inc));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("3");
    expect(screen.getByTestId(T.total)).toHaveTextContent(`${String(3 * PACK_PRICE_JLORE)} Jlore`);
    expect(screen.getByTestId(T.inc)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.inc));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("3");
    fireEvent.click(screen.getByTestId(T.dec));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("2");
    expect(screen.getByTestId(T.dec)).toBeEnabled();
    fireEvent.click(screen.getByTestId(T.dec));
    expect(screen.getByTestId(T.qty)).toHaveTextContent("1");
    expect(screen.getByTestId(T.dec)).toBeDisabled();
  });

  it("#5819 Buy asks first, and Cancel and Escape send nothing and give Buy its focus back", async () => {
    const server = shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    const keydown = vi.fn();
    window.addEventListener("keydown", keydown);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));

    const dialog = screen.getByRole("alertdialog", { name: "Buy 1 × Core pack for 100 Jlore?" });
    expect(screen.getByTestId(T.ask)).toBe(dialog);
    expect(screen.getByTestId(T.cancel)).toHaveFocus();
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(0);

    fireEvent.click(screen.getByTestId(T.cancel));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.buy("Core")), "Cancel puts the focus back on Buy").toHaveFocus();

    fireEvent.click(screen.getByTestId(T.buy("Core")));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByTestId(T.cancel), { key: "Escape" });

    window.removeEventListener("keydown", keydown);
    expect(keydown, "Escape answers Cancel and goes no further").not.toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.buy("Core")), "Escape puts the focus back on Buy").toHaveFocus();
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(0);
    expect(text(T.wallet)).toBe("250 Jlore");
    expect(text(T.held("Core"))).toBe("2 owned");
  });

  it("R6542000 Cancel is disabled while a pack buy is out, and Escape keeps the dialog until it answers", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    const held = new Promise<Reply>((resolve) => {
      answer = resolve;
    });
    const server = shopServer({ wallet: { status: 200, body: { jlore: 250 } }, buy: held });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    await waitFor(() => {
      expect(server.to("POST", "/api/packs/buy")).toHaveLength(1);
    });
    expect(screen.getByTestId(T.cancel)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.cancel));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    await act(async () => {
      answer({ status: 200, body: { pack: "Core", jlore: 150, unopened: 3 } satisfies BoughtPackResponse });
      await held;
    });
    await waitFor(() => {
      expect(screen.queryByRole("alertdialog")).toBeNull();
    });
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(1);
  });

  it("#5819 Confirm sends the one buy, and the answer is bought into the wallet and the count", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    const tile = screen.getByTestId(T.packObject("Core"));

    fireEvent.click(screen.getByTestId(T.buy("Core")));
    expect(tile, "the question spends nothing yet").toHaveAttribute("data-state", "idle");
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(tile, "pressed while the answer is out").toHaveAttribute("data-state", "pressed");
    expect(screen.getByTestId(T.packObject(GLOBAL_PACK_NAME)), "no other pack is").toHaveAttribute(
      "data-state",
      "idle",
    );
    expect(announceWallet, "nothing is announced before the answer").not.toHaveBeenCalled();
    expect(screen.queryByTestId(T.fly("Core"))).toBeNull();

    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    expect(tile, "let go on the answer").toHaveAttribute("data-state", "idle");
    expect(announceWallet).toHaveBeenCalledTimes(1);
    expect(announceWallet).toHaveBeenCalledWith(150);
    expect(text(T.wallet)).toBe("150 Jlore");
    expect(text(T.held("Core"))).toBe("3 owned");
    expect(screen.getByTestId(T.bought)).toHaveTextContent("1 × Core pack added to your unopened packs.");

    const copy = screen.getByTestId(T.fly("Core"));
    expect(screen.getByTestId(T.detail)).toContainElement(copy);
    expect(copy, "a picture, not another pack to buy").toHaveAttribute("aria-hidden", "true");
    expect(copy.querySelector(".pack-object")).toHaveAttribute("data-pack", "Core");
    expect(copy.style.getPropertyValue("--shop-fly-ms")).toBe(`${String(SHOP_FLY_MS)}ms`);
    expect(screen.queryByTestId(T.fly(GLOBAL_PACK_NAME))).toBeNull();
  });

  it("#5816 the bought pack flies into the top bar's held-packs badge", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    // The top bar's badge: 300 px right of and 200 px above the copy.
    const badge = document.createElement("a");
    badge.dataset["testid"] = storefrontTopBarTestid.badge;
    document.body.append(badge);
    const rect = (left: number, top: number, size: number): DOMRect =>
      ({ left, top, width: size, height: size, right: left + size, bottom: top + size, x: left, y: top, toJSON: () => ({}) }) as DOMRect;
    vi.spyOn(badge, "getBoundingClientRect").mockReturnValue(rect(400, 20, 40));
    const measured = vi.spyOn(HTMLSpanElement.prototype, "getBoundingClientRect").mockReturnValue(rect(120, 240, 100));
    try {
      render(<Shop token={TOKEN} />);
      await screen.findByTestId(T.wallet);
      await openDetail("Core");
      fireEvent.click(screen.getByTestId(T.buy("Core")));
      fireEvent.click(screen.getByTestId(T.confirm));
      await screen.findByTestId(T.bought);

      const copy = screen.getByTestId(T.fly("Core"));
      expect(copy.style.getPropertyValue("--shop-fly-x"), "to the badge's centre, across").toBe("300px");
      expect(copy.style.getPropertyValue("--shop-fly-y"), "to the badge's centre, up").toBe("-200px");
    } finally {
      measured.mockRestore();
      badge.remove();
    }
  });

  it("#5819 the bought state keeps shopping or opens the pack's opening", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.keepShopping));
    expect(screen.queryByTestId(T.detail), "the detail closed").toBeNull();

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(T.openNow));
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
    expect(screen.queryByTestId(T.detail), "the detail closed").toBeNull();
    expect(screen.getByTestId(T.tile("Core")), "no opening mounted, the tile takes the focus").toHaveFocus();
  });

  it("#5820 Open now takes the tray's entry when the tray is mounted", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(
      <>
        <Shop token={TOKEN} />
        <button type="button" data-testid={packTestid.trayEntry}>
          Unopened packs
        </button>
      </>,
    );
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.openNow));
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
    expect(screen.queryByTestId(T.detail), "the detail closed").toBeNull();
    expect(screen.getByTestId(packTestid.trayEntry)).toHaveFocus();
  });

  it("#5820 Open now opens the held-packs tray with the bought pack brought forward", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(
      <>
        <Shop token={TOKEN} />
        <TrayProbe />
      </>,
    );
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    expect(screen.getByTestId("tray-probe")).toHaveTextContent("closed");

    fireEvent.click(screen.getByTestId(T.openNow));
    expect(screen.queryByTestId(T.detail), "the detail closed").toBeNull();
    expect(screen.getByTestId("tray-probe")).toHaveTextContent("open:Core");
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
    expect(screen.getByTestId(T.tile("Core")), "no tray mounted here, the tile takes the focus").toHaveFocus();
  });

  it("#5819 under reduced motion a bought pack's count changes at once and no copy flies", async () => {
    writeSettings({ reduceMotion: true });
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    expect(screen.getByTestId(T.packObject("Core"))).toHaveAttribute("data-motion", "reduce");

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));

    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    expect(text(T.wallet)).toBe("150 Jlore");
    expect(text(T.held("Core"))).toBe("3 owned");
    expect(screen.queryByTestId(T.fly("Core"))).toBeNull();
    expect(announceWallet).toHaveBeenCalledWith(150);
  });

  it("the page's next revision reads the wallet and the packs again", async () => {
    let jlore = walletInfo().jlore;
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/packs") return { status: 200, body: packsInfo() };
      if (call.method === "GET" && call.path === "/api/wallet") return { status: 200, body: { jlore } };
      return undefined;
    });
    const { rerender } = render(<Shop token={TOKEN} />);
    expect(await screen.findByTestId(T.wallet)).toHaveTextContent("37 Jlore");
    expect(server.to("GET", "/api/wallet")).toHaveLength(1);

    jlore = 88;
    // R3206000: answers inside the window are used with no read; these are as old as a past visit's.
    expireRead(TOKEN, keptPaths.wallet);
    expireRead(TOKEN, keptPaths.packs);
    rerender(<Shop token={TOKEN} revision={1} />);

    await waitFor(() => {
      expect(text(T.wallet)).toBe("88 Jlore");
    });
    expect(server.to("GET", "/api/packs")).toHaveLength(2);
  });

  it("R2125000 the next visit shows the wallet a buy left at once, and keeps it when the read behind it fails", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    expect(text(T.wallet)).toBe("150 Jlore");
    cleanup();

    shopServer({ wallet: refusal(503, "unavailable", "the wallet is not reachable") });
    render(<Shop token={TOKEN} />);

    expect(text(T.wallet)).toBe("150 Jlore");
    expect(screen.queryByTestId(T.loading)).toBeNull();
    expect(text(T.held("Core"))).toBe("3 owned");

    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
    expect(screen.queryByTestId(T.loadError)).toBeNull();
    expect(screen.queryByTestId(T.retry)).toBeNull();
    expect(text(T.wallet)).toBe("150 Jlore");
  });

  it("R2125000 another account's visit finds nothing kept and says why when its read fails", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    cleanup();

    shopServer({ wallet: refusal(503, "unavailable", "the wallet is not reachable") });
    render(<Shop token="token-other" />);

    expect(screen.getByTestId(T.loading)).toBeInTheDocument();
    expect(await screen.findByTestId(T.loadError)).toHaveTextContent("the wallet is not reachable");
  });

  it("a failed read says why", async () => {
    shopServer({ wallet: refusal(503, "unavailable", "the wallet is not reachable") });
    render(<Shop token={TOKEN} />);
    expect(await screen.findByTestId(T.loadError)).toHaveTextContent("the wallet is not reachable");
    expect(screen.queryByTestId(T.wallet)).toBeNull();
  });

  it("#1485 a failed read that works on the page's next revision shows the shop and drops the alert", async () => {
    const answers: { wallet?: Reply } = { wallet: refusal(503, "unavailable", "the wallet is not reachable") };
    shopServer(answers);
    const { rerender } = render(<Shop token={TOKEN} />);
    expect(await screen.findByTestId(T.loadError)).toHaveTextContent("the wallet is not reachable");

    answers.wallet = { status: 200, body: walletInfo() };
    rerender(<Shop token={TOKEN} revision={1} />);

    expect(await screen.findByTestId(T.wallet)).toHaveTextContent("37 Jlore");
    expect(screen.queryByTestId(T.loadError)).toBeNull();
    expect(screen.queryByTestId(T.retry)).toBeNull();
  });

  it("#1485 Try again reads once more, cannot be pressed twice while the read is out, and drops the alert once it works", async () => {
    const answers: { wallet?: Reply } = { wallet: refusal(503, "unavailable", "the wallet is not reachable") };
    const server = shopServer(answers);
    render(<Shop token={TOKEN} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.retry)).toBeEnabled();
    });
    expect(server.to("GET", "/api/wallet")).toHaveLength(1);

    answers.wallet = { status: 200, body: walletInfo() };
    fireEvent.click(screen.getByTestId(T.retry));
    expect(screen.getByTestId(T.retry)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.retry));

    expect(await screen.findByTestId(T.wallet)).toHaveTextContent("37 Jlore");
    expect(screen.queryByTestId(T.loadError)).toBeNull();
    expect(server.to("GET", "/api/wallet")).toHaveLength(2);
  });
});

function cosmeticServer(answers: { packs?: Reply; open?: Reply; jlore?: number; buy?: (body: unknown) => Reply | Promise<Reply> } = {}): ReturnType<typeof stubServer> {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/cosmetic-packs") {
      return answers.packs ?? { status: 200, body: cosmeticPacksInfo() };
    }
    if (call.method === "GET" && call.path === "/api/collection") return { status: 200, body: collectionOf() };
    if (call.method === "GET" && call.path === "/api/cosmetics") return { status: 200, body: ownedCosmeticsOf() };
    if (call.method === "GET" && call.path === "/api/wallet") {
      return { status: 200, body: answers.jlore === undefined ? walletInfo() : { jlore: answers.jlore } };
    }
    if (call.method === "POST" && call.path === "/api/cosmetic-packs/buy") return answers.buy?.(call.body);
    if (call.method === "POST" && call.path === "/api/cosmetic-packs/open") {
      return answers.open ?? { status: 200, body: openedCosmeticPack() };
    }
    return undefined;
  });
}

describe("R2378000 one spend at a time", () => {
  const BUSY = "your last purchase or opening is still going through; try again in a moment";

  let release: () => void = () => undefined;
  let outside: Promise<void> = Promise.resolve();

  /** Another spend of the tab's (a pack opening, say), out until `settleOutside`. */
  function spendOutside(): void {
    act(() => {
      outside = whileSpending(
        () =>
          new Promise<void>((resolve) => {
            release = resolve;
          }),
      );
    });
  }

  async function settleOutside(): Promise<void> {
    await act(async () => {
      release();
      await outside;
    });
  }

  afterEach(async () => {
    await settleOutside();
  });

  it("R2378000 Buy waits while another spend is out, turning a wheel, and a press sends nothing", async () => {
    const server = shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    expect(screen.getByTestId(T.buy("Core"))).toHaveAttribute("aria-busy", "false");

    spendOutside();
    expect(screen.getByTestId(T.buy("Core"))).toBeDisabled();
    expect(screen.getByTestId(T.buy("Core"))).toHaveAttribute("aria-busy", "true");
    expect(screen.getByTestId(T.buy("Core"))).toHaveClass("spend-wait");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    expect(screen.queryByRole("alertdialog"), "a held Buy asks nothing").toBeNull();
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(0);

    await settleOutside();
    expect(screen.getByTestId(T.buy("Core"))).toBeEnabled();
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(screen.getByTestId(T.buy("Core")), "its own press waits with the wheel too").toHaveAttribute("aria-busy", "true");
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    expect(screen.getByTestId(T.buy("Core"))).toHaveAttribute("aria-busy", "false");
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(1);
  });

  it("R2683000 cosmetic Open and chase Buy wait while another spend is out and send nothing", async () => {
    const server = cosmeticServer({ packs: { status: 200, body: cosmeticPacksFull() } });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.chasePick("table-astral"));
    expect(screen.getByTestId(T.open)).toHaveAttribute("aria-busy", "false");
    expect(screen.getByTestId(T.chasePick("table-astral"))).toHaveAttribute("aria-busy", "false");

    spendOutside();
    for (const id of [T.open, T.chasePick("table-astral")]) {
      expect(screen.getByTestId(id), id).toBeDisabled();
      expect(screen.getByTestId(id), id).toHaveAttribute("aria-busy", "true");
      expect(screen.getByTestId(id), id).toHaveClass("spend-wait");
      fireEvent.click(screen.getByTestId(id));
    }
    expect(screen.queryByRole("alertdialog"), "a held Buy asks nothing").toBeNull();
    expect(server.to("POST", "/api/cosmetic-packs/open")).toHaveLength(0);
    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);

    await settleOutside();
    expect(screen.getByTestId(T.open)).toBeEnabled();
    expect(screen.getByTestId(T.chasePick("table-astral"))).toBeEnabled();
  });

  it("R2683000 a spend out while the question is open holds Confirm and keeps the question", async () => {
    const server = cosmeticServer({ packs: { status: 200, body: cosmeticPacksFull() } });
    render(<CosmeticPacks token={TOKEN} />);
    fireEvent.click(await screen.findByTestId(T.chasePick("table-astral")));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    spendOutside();
    expect(screen.getByRole("button", { name: "Confirm" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(screen.getByRole("alertdialog"), "the question stays for when the spend settles").toBeInTheDocument();
    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);

    await settleOutside();
    expect(screen.getByRole("button", { name: "Confirm" })).toBeEnabled();
  });

  it("R2378000 a short wallet's Buy turns no wheel while a spend is out", async () => {
    shopServer();
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");

    spendOutside();
    expect(screen.getByTestId(T.buy("Core"))).toBeDisabled();
    expect(screen.getByTestId(T.buy("Core")), "it waits on the wallet, not the spend").toHaveAttribute("aria-busy", "false");
  });

  it("R2683000 a spend out while the pack question is open holds Confirm and keeps the question", async () => {
    const server = shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    spendOutside();
    expect(screen.getByTestId(T.confirm)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(screen.getByRole("alertdialog"), "the question stays for when the spend settles").toBeInTheDocument();
    expect(server.to("POST", "/api/packs/buy")).toHaveLength(0);

    await settleOutside();
    expect(screen.getByTestId(T.confirm)).toBeEnabled();
  });

  it("R2378000 a refusal past the ones waiting their turn shows the server's words, in the reader's language too", async () => {
    shopServer({ wallet: { status: 200, body: { jlore: 250 } }, buy: refusal(429, "rate_limited", BUSY) });
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.detailError)).toHaveTextContent(BUSY);
    expect(screen.getByTestId(T.buy("Core")), "nothing is out, so Buy can be pressed again").toBeEnabled();

    cleanup();
    await setLocale("zh-CN");
    render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.detailError)).toHaveTextContent("你上一次的购买或开包仍在处理中；请稍后再试");
  });
});

describe("#1309 the cosmetic packs", () => {
  it("the shard bar's choice appears only when full", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    expect(await screen.findByTestId(T.shardBar)).toHaveTextContent("19 / 20");
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
    expect(screen.queryByTestId(T.shardEmpty)).toBeNull();
    cleanup();
    // R2125000: the second visit is a first one, not a revisit that opens on the kept 19 / 20.
    clearReadCache();

    // Full, every Legendary and Mythic owned (every chase a starter, as before R1833000): the empty
    // sentence, still no choice.
    cosmeticServer({ packs: { status: 200, body: cosmeticPacksFull() } });
    render(<CosmeticPacks token={TOKEN} registry={REGISTRY.filter((cosmetic) => !cosmetic.chase || cosmetic.starter)} />);
    expect(await screen.findByTestId(T.shardBar)).toHaveTextContent("20 / 20");
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
    expect(screen.getByTestId(T.shardEmpty)).toHaveTextContent("Nothing to buy yet");
    expectEmptyState(screen.getByTestId(T.shardEmpty));
  });

  it("the panel shows no odds: they are on the Purchases screen", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    const panel = await screen.findByTestId(T.packsPanel);
    await screen.findByTestId(T.unopened);

    expect(panel).not.toHaveTextContent("%");
    expect(panel).not.toHaveTextContent(/each slot|guaranteed slot/i);
    expect(panel.querySelector('[data-testid*="odds"]')).toBeNull();
  });

  it("the unopened cosmetic pack is a PackObject above Open, and none is drawn with none unopened", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    const pack = await screen.findByTestId(T.cosmeticPackObject);
    expect(pack).toHaveAttribute("data-pack", "cosmetic");
    expect(pack).toHaveAttribute("data-size", "shelf");
    expect(pack.compareDocumentPosition(screen.getByTestId(T.open)) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    cleanup();
    // R3206000: another server: nothing the first one kept is fresh for it.
    clearReadCache();

    cosmeticServer({ packs: { status: 200, body: { ...cosmeticPacksInfo(), unopened: 0 } } });
    render(<CosmeticPacks token={TOKEN} />);
    const noPacks = await screen.findByText("No unopened packs.");
    expect(noPacks).toBeInTheDocument();
    expectEmptyState(noPacks);
    expect(screen.queryByTestId(T.cosmeticPackObject)).toBeNull();
    expect(screen.queryByTestId(T.open)).toBeNull();
  });

  it("#2115 the cosmetic packs wait as a panel skeleton, and the unopened count takes its place when the reads answer", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);

    expectSkeleton(screen.getByTestId(T.packsLoading), "panel");
    expect(screen.getByTestId(T.packsLoading)).toHaveTextContent("Loading your cosmetic packs…");
    expect(screen.queryByTestId(T.unopened)).toBeNull();

    expect(await screen.findByTestId(T.unopened)).toBeInTheDocument();
    expect(screen.queryByTestId(T.packsLoading)).toBeNull();
    expect(screen.queryByText("Loading your cosmetic packs…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("R1953000 an opened cosmetic pack pins both token bars at the top, its spent slot's points flying in before they fill", async () => {
    vi.useFakeTimers();
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    await flush();
    expect(screen.queryByTestId(T.openingBars)).toBeNull();

    fireEvent.click(screen.getByTestId(T.open));
    await flush();

    const bars = screen.getByTestId(T.openingBars);
    const card = (): HTMLElement => screen.getByTestId(`${T.openingBars}-card`);
    const cosmetic = (): HTMLElement => screen.getByTestId(`${T.openingBars}-cosmetic`);
    expect(bars).toHaveClass("opening-hud");
    expect(bars).toContainElement(card());
    expect(card()).toHaveTextContent("Card token bar");
    expect(cosmetic()).toHaveTextContent("Cosmetic token bar");
    // The bars wait where the opening found them.
    const flight = screen.getByTestId(`${T.openingBars}-flight-2`);
    expect(flight).toHaveTextContent("+4");
    expect(flight).toHaveAttribute("data-rarity", "Rare");
    expect(bars.querySelectorAll(".bar-flight")).toHaveLength(1);
    expect(card()).toHaveTextContent("3 / 12");
    expect(cosmetic()).toHaveTextContent("5 / 30");
    expect(text(T.slot(2))).toContain("Duplicate: +4 card token bar, +4 cosmetic token bar");

    advance(flightsMs(1));
    expect(bars.querySelector(".bar-flight")).toBeNull();
    expect(card()).toHaveTextContent("7 / 12");
    expect(cosmetic()).toHaveTextContent("9 / 30");
    cleanup();

    const still = { card: { before: 3, after: 3, size: 12, pays: 0 }, cosmetic: { before: 5, after: 5, size: 30, pays: 0 } };
    const opened = openedCosmeticPack();
    cosmeticServer({
      open: {
        status: 200,
        body: {
          ...opened,
          slots: opened.slots.slice(0, 2),
          bars: { ...still, cosmeticPaid: [], slotPoints: [0, 0] },
        },
      },
    });
    render(<CosmeticPacks token={TOKEN} />);
    await flush();
    fireEvent.click(screen.getByTestId(T.open));
    await flush();
    expect(screen.getByTestId(T.openingBars).querySelector(".bar-flight")).toBeNull();
    expect(screen.getByTestId(`${T.openingBars}-card`)).toHaveTextContent("3 / 12");
    expect(screen.getByTestId(`${T.openingBars}-cosmetic`)).toHaveTextContent("5 / 30");
  });

  it("an opened cosmetic pack reveals each slot, and tells the page", async () => {
    cosmeticServer();
    const onChanged = vi.fn<() => void>();
    render(<CosmeticPacks token={TOKEN} onChanged={onChanged} />);
    expect(await screen.findByTestId(T.unopened)).toHaveTextContent("Cosmetic pack: 2 unopened");

    fireEvent.click(screen.getByTestId(T.open));

    const reveal = await screen.findByTestId(T.reveal);
    expect(reveal).toBeInTheDocument();
    expect(text(T.slot(0))).toContain("New cosmetic: Mr. Vanilla full art");
    expect(text(T.slot(0))).toContain("Mr. Vanilla");
    expect(text(T.slot(0))).toContain("Its card was granted too");
    expect(text(T.slot(1))).toContain("New cosmetic: Wood");
    expect(text(T.slot(2))).toContain("Duplicate:");
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-rarity", "Epic");
    expect(await screen.findByTestId(T.unopened)).toHaveTextContent("Cosmetic pack: 1 unopened");
    expect(screen.getByTestId(T.shardBar)).toHaveTextContent("20 / 20");
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("R711000 a cosmetic pack slot names its Chinese name for a Chinese reader", async () => {
    await setLocale("zh-CN");
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);

    fireEvent.click(screen.getByTestId(T.open));

    await screen.findByTestId(T.reveal);
    expect(text(T.slot(0))).toContain("新外观：白板先生全画");
    expect(text(T.slot(1))).toContain("新外观：木纹");
  });

  it("R1827000 an opened cosmetic pack's portrait shows its name and its art", async () => {
    const opened = openedCosmeticPack();
    cosmeticServer({
      open: {
        status: 200,
        body: {
          ...opened,
          slots: [
            {
              rarity: "Epic",
              grant: { kind: "cosmetic", cosmeticId: "portrait-timmy", cosmeticRarity: "Epic", cardId: null, cardGranted: false },
            },
            ...opened.slots.slice(1),
          ],
        },
      },
    });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);
    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);

    const slot = screen.getByTestId(T.slot(0));
    expect(slot).toHaveTextContent("New cosmetic: Tempo Timmy portrait");
    expect(slot).not.toHaveTextContent("On ");
    const art = slot.querySelector('[data-portrait-art="timmy"]');
    expect(art).not.toBeNull();
    expect(art).toHaveClass("pack-slot__portrait");
    const outcome = slot.querySelector(".pack-slot__outcome");
    expect(outcome?.nextElementSibling).toBe(art);
    expect(screen.getByTestId(T.slot(1)).querySelector("[data-portrait-art]")).toBeNull();
  });

  it("R1833000 an opened cosmetic pack's new chase shows its name, rarity and look", async () => {
    const opened = openedCosmeticPack();
    cosmeticServer({
      open: {
        status: 200,
        body: {
          ...opened,
          slots: [
            {
              rarity: "Mythic",
              grant: { kind: "cosmetic", cosmeticId: "field-cosmic-drift", cosmeticRarity: "Mythic", cardId: null, cardGranted: false },
            },
            {
              rarity: "Legendary",
              grant: { kind: "cosmetic", cosmeticId: "border-filigree", cosmeticRarity: "Legendary", cardId: "core-004", cardGranted: false },
            },
            ...opened.slots.slice(2),
          ],
        },
      },
    });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);
    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);

    // A Mythic backdrop: a mini board on the default playmat, after the outcome's words.
    const drift = screen.getByTestId(T.slot(0));
    expect(drift).toHaveAttribute("data-rarity", "Mythic");
    expect(drift).toHaveTextContent("New cosmetic: Cosmic drift");
    expect(drift).not.toHaveTextContent("On ");
    const look = drift.querySelector(".cosmetic-look");
    expect(drift.querySelector(".pack-slot__outcome")?.nextElementSibling).toBe(look);
    expect(look?.querySelector(".board-backdrop")).toHaveAttribute("data-backdrop", "field-cosmic-drift");
    const filigree = screen.getByTestId(T.slot(1));
    expect(filigree).toHaveAttribute("data-rarity", "Legendary");
    expect(filigree).toHaveTextContent("New cosmetic: Filigree");
    expect(filigree.querySelector(".cosmetic-look .cf")).toHaveAttribute("data-frame", "border-filigree");
    expect(filigree).toHaveTextContent("On ");
  });

  it("R1833000 a full Chase Shard bar offers the new chases with their names, rarities and looks", async () => {
    cosmeticServer({ packs: { status: 200, body: cosmeticPacksFull() } });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.shardChoice);
    const astral = screen.getByTestId(T.chasePick("table-astral")).closest(".chase-tile");
    expect(astral).toHaveAttribute("data-rarity", "Mythic");
    expect(astral).toHaveTextContent("Astral · Mythic · Chase");
    expect(screen.getByTestId(T.chasePreview("table-astral")).querySelector(".collection-miniboard")).toHaveAttribute("data-table", "table-astral");
    const molten = screen.getByTestId(T.chasePick("foil-molten-gold")).closest(".chase-tile");
    expect(molten).toHaveTextContent("Molten gold · Legendary · Chase");
    expect(screen.getByTestId(T.chasePreview("foil-molten-gold")).querySelector(".cf")).toHaveAttribute("data-cosmetic-foil", "foil-molten-gold");
    expect(screen.getByTestId(T.chasePreview("card-back-nebula")).querySelector(".cf-back")).toHaveAttribute("data-card-back", "card-back-nebula");
    expect(screen.queryByTestId(T.chasePick("foil-cracked-ice"))).toBeNull();
  });

  it("R3349000 a cosmetic pack grant shows the card in its new level, rarest last", async () => {
    const opened = openedCosmeticPack();
    cosmeticServer({
      open: {
        status: 200,
        body: {
          ...opened,
          slots: [
            {
              rarity: "Rare",
              grant: { kind: "cosmetic", cosmeticId: "version-sketch", cosmeticRarity: "Rare", cardId: "core-001", cardGranted: false },
            },
            {
              rarity: "Legendary",
              grant: {
                kind: "cosmetic",
                cosmeticId: "version-full-art",
                cosmeticRarity: "Legendary",
                cardId: "core-001",
                cardGranted: false,
              },
            },
            { rarity: "Common", grant: { kind: "bars" } },
          ],
        } satisfies OpenedCosmeticPackResponse,
      },
    });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);
    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);

    const scene = await screen.findByTestId(G.scene);
    expect(scene).toHaveAttribute("data-treatment", "panel");
    expect(scene).toHaveAttribute("data-stage", "before");
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Sketch · Rare");

    fireEvent.click(scene);
    expect(scene).toHaveAttribute("data-stage", "after");
    expect(screen.getByTestId(G.after(0)).querySelector(".cf")).not.toBeNull();

    fireEvent.click(scene);
    expect(scene).toHaveAttribute("data-treatment", "grow");
    expect(scene).toHaveAttribute("data-stage", "before");
    expect(screen.getByTestId(G.name(1))).toHaveTextContent("Full art · Legendary");

    fireEvent.click(scene);
    expect(scene).toHaveAttribute("data-stage", "after");
    fireEvent.click(scene);
    await waitFor(() => {
      expect(screen.queryByTestId(G.scene)).toBeNull();
    });
    expect(screen.getByTestId(T.reveal)).toBeInTheDocument();
    expect(screen.getByTestId(T.slot(0))).toHaveTextContent("New cosmetic: Sketch");
  });

  it("R1579000 an opened cosmetic pack links to the Collection's cosmetics", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);
    expect(screen.queryByTestId(T.equipLink)).toBeNull();

    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);

    expect(screen.getByTestId(T.equipLink)).toHaveAttribute("href", "/collection?section=cosmetics");
  });

  it("#2053 a failed read says why in the reader's language", async () => {
    await setLocale("zh-CN");
    cosmeticServer({ packs: { status: 500 } });
    render(<CosmeticPacks token={TOKEN} />);
    // R7364000
    const failed = await screen.findByTestId(T.packsLoadError);
    expect(failed).toHaveTextContent("外观卡包未能加载。");
    expect(failed).toHaveTextContent("我们这边出了点问题。请稍后再试。");
    expect(failed).toHaveTextContent("错误 500");
  });

  it("#2053 a refused open says why in the reader's language", async () => {
    await setLocale("zh-CN");
    cosmeticServer({ open: { status: 500 } });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);

    fireEvent.click(screen.getByTestId(T.open));

    expect(await screen.findByTestId(T.packsError)).toHaveTextContent("服务器返回了 500");
  });

  it("#2053 an opened pack names the card its cosmetic went on in the reader's language", async () => {
    await setLocale("zh-CN");
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);

    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);

    // Only the card line: the outcome line holds the cosmetic's Chinese name (R711000).
    const card = screen.getByTestId(T.slot(0)).querySelector(".pack-slot__card");
    expect(card).toHaveTextContent(`用于${CHINESE["core-008"]!.name}`);
    expect(card).not.toHaveTextContent(CATALOG["core-008"]!.name);
  });

  it("a refused open shows its reason and changes nothing on screen", async () => {
    cosmeticServer({ open: refusal(409, "conflict", "no unopened cosmetic pack") });
    const onChanged = vi.fn<() => void>();
    render(<CosmeticPacks token={TOKEN} onChanged={onChanged} />);
    await screen.findByTestId(T.unopened);

    fireEvent.click(screen.getByTestId(T.open));

    expect(await screen.findByTestId(T.packsError)).toHaveTextContent("no unopened cosmetic pack");
    expect(screen.queryByTestId(T.reveal)).toBeNull();
    expect(text(T.unopened)).toContain("2 unopened");
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("#1485 a failed read that works on the page's next revision shows the shop and drops the alert", async () => {
    const answers: { packs?: Reply } = {
      packs: refusal(503, "unavailable", "the cosmetic packs are not reachable"),
    };
    cosmeticServer(answers);
    const { rerender } = render(<CosmeticPacks token={TOKEN} />);
    expect(await screen.findByTestId(T.packsLoadError)).toHaveTextContent("the cosmetic packs are not reachable");

    answers.packs = { status: 200, body: cosmeticPacksInfo() };
    rerender(<CosmeticPacks token={TOKEN} revision={1} />);

    expect(await screen.findByTestId(T.unopened)).toHaveTextContent("Cosmetic pack: 2 unopened");
    expect(screen.queryByTestId(T.packsLoadError)).toBeNull();
    expect(screen.queryByTestId(T.packsRetry)).toBeNull();
  });

  it("#1485 Try again reads once more, cannot be pressed twice while the read is out, and drops the alert once it works", async () => {
    const answers: { packs?: Reply } = {
      packs: refusal(503, "unavailable", "the cosmetic packs are not reachable"),
    };
    const server = cosmeticServer(answers);
    render(<CosmeticPacks token={TOKEN} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.packsRetry)).toBeEnabled();
    });
    expect(server.to("GET", "/api/cosmetic-packs")).toHaveLength(1);

    answers.packs = { status: 200, body: cosmeticPacksInfo() };
    fireEvent.click(screen.getByTestId(T.packsRetry));
    expect(screen.getByTestId(T.packsRetry)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.packsRetry));

    expect(await screen.findByTestId(T.unopened)).toHaveTextContent("Cosmetic pack: 2 unopened");
    expect(screen.queryByTestId(T.packsLoadError)).toBeNull();
    expect(server.to("GET", "/api/cosmetic-packs")).toHaveLength(2);
  });
});

/** A Legendary account cosmetic the fixture's account lacks. */
const AURORA: RegistryCosmetic = {
  id: "table-aurora",
  kind: "table",
  name: "Aurora table",
  rarity: "Legendary",
  default: false,
  starter: false,
  chase: true,
};

/** A per-card Legendary chase no offer places, so it fits every card held at `MAX_COPIES`. */
const FOIL: RegistryCosmetic = {
  id: "foil-legendary-test",
  kind: "foil",
  name: "Test foil",
  rarity: "Legendary",
  default: false,
  starter: false,
  chase: true,
};

/** Lets the stubbed requests answer and React render them, without moving a timer. */
async function flush(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

const shardBar = (): HTMLElement => screen.getByTestId(T.shardBar);
const shardFill = (): string => shardBar().querySelector<HTMLElement>(".fill-bar__fill")!.style.transform;
const chaseMoment = `${T.shardReveal}-chase`;

describe("#1667 the Chase Shard bar", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  /** The panel read (19 of 20), then the opening pressed. */
  async function opened(over: { packs?: Reply; open?: Reply } = {}): Promise<void> {
    cosmeticServer(over);
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();
    fireEvent.click(screen.getByTestId(T.open));
    await flush();
  }

  it("is a FillBar labeled Chase Shard, at rest on what the panel read", async () => {
    cosmeticServer();
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();

    expect(shardBar()).toHaveClass("fill-bar");
    expect(shardBar()).toHaveTextContent("Chase Shard");
    expect(shardBar()).toHaveTextContent("19 / 20");
    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(0.95)");
    expect(shardBar().querySelector("progress")).toHaveAttribute("max", "20");
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
  });

  it("fills from the points read before the opening to the answer's, and at full bursts and reveals the chase choice", async () => {
    await opened();

    expect(shardBar()).toHaveAttribute("data-state", "filling");
    expect(shardFill()).toBe("scaleX(0.95)");
    expect(shardBar().querySelector("progress")).toHaveAttribute("value", "20");
    expect(shardBar()).toHaveTextContent("20 / 20");
    expect(screen.queryByTestId(T.shardBurst), "it has not reached full yet").toBeNull();
    expect(screen.queryByTestId(T.shardChoice), "nor is the choice shown").toBeNull();
    expect(screen.queryByTestId(T.shardEmpty)).toBeNull();

    advance(segmentMs({ from: 19, to: 20, burst: false }, 20));

    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(1)");
    expect(screen.getByTestId(T.shardBurst)).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByTestId(T.shardChoice)).toBeInTheDocument();
    expect(screen.queryByTestId(chaseMoment), "it flies out after its stagger").toBeNull();
    expect(screen.getByTestId(T.shardChoice)).not.toHaveTextContent("pick a chase:");

    advance(REVEAL_STAGGER_MS);

    const moment = screen.getByTestId(chaseMoment);
    expect(moment).toHaveTextContent("The bar is full — pick a chase:");
    expect(screen.getByTestId(T.shardReveal)).toContainElement(moment);
    expect(screen.getByTestId(T.shardChoice)).toContainElement(screen.getByTestId(T.chasePick(AURORA.id)));
    expect(screen.getByTestId(T.shardChoice)).toHaveTextContent("Aurora table · Legendary · Chase");
  });

  it("an opening that leaves the bar short of full fills it and bursts nothing", async () => {
    cosmeticServer({
      packs: { status: 200, body: { ...cosmeticPacksInfo(), shardBar: { points: 5, size: 20 } } },
      open: { status: 200, body: { ...openedCosmeticPack(), shardBefore: 5, shardBar: { points: 6, size: 20 } } },
    });
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();
    fireEvent.click(screen.getByTestId(T.open));
    await flush();
    expect(shardFill()).toBe("scaleX(0.25)");

    advance(segmentMs({ from: 5, to: 6, burst: false }, 20));

    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(0.3)");
    expect(shardBar()).toHaveTextContent("6 / 20");
    expect(screen.queryByTestId(T.shardBurst)).toBeNull();
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
    expect(shardBar()).toHaveAttribute("data-bursts", "0");
  });

  it("fills from the points the server says the opening found, not from the panel's earlier read", async () => {
    // The panel read 5, but another tab opened packs since: the server found 12 and left 13.
    await opened({
      packs: { status: 200, body: { ...cosmeticPacksInfo(), shardBar: { points: 5, size: 20 } } },
      open: { status: 200, body: { ...openedCosmeticPack(), shardBefore: 12, shardBar: { points: 13, size: 20 } } },
    });
    expect(shardFill()).toBe("scaleX(0.6)");

    advance(segmentMs({ from: 12, to: 13, burst: false }, 20));

    expect(shardFill()).toBe("scaleX(0.65)");
    expect(shardBar()).toHaveTextContent("13 / 20");
  });

  it("a full bar holds: another opening leaves it full with no burst, and its choice stays", async () => {
    cosmeticServer({
      packs: { status: 200, body: cosmeticPacksFull() },
      open: { status: 200, body: { ...openedCosmeticPack(), shardBefore: 20 } },
    });
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();
    expect(shardBar()).toHaveTextContent("20 / 20");
    expect(screen.getByTestId(T.shardChoice), "read full, the choice is there at once").toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.open));
    await flush();
    advance(REVEAL_STAGGER_MS * 4);

    expect(shardBar()).toHaveTextContent("20 / 20");
    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(1)");
    expect(shardBar()).toHaveAttribute("data-bursts", "0");
    expect(screen.queryByTestId(T.shardBurst)).toBeNull();
    expect(screen.getByTestId(T.shardChoice)).toBeInTheDocument();
  });

  function chaseServer(): ReturnType<typeof stubServer> {
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/cosmetic-packs") return { status: 200, body: cosmeticPacksFull() };
      if (call.method === "GET" && call.path === "/api/collection") return { status: 200, body: collectionOf() };
      if (call.method === "GET" && call.path === "/api/cosmetics") return { status: 200, body: ownedCosmeticsOf() };
      if (call.method === "POST" && call.path === "/api/cosmetic-packs/chase") {
        return { status: 200, body: { shardBar: { points: 0, size: 20 }, unopened: 1, odds: cosmeticPacksFull().odds } };
      }
      return undefined;
    });
  }

  function chaseCardServer(collection: CollectionResponse, owned: OwnedCosmeticsResponse): ReturnType<typeof stubServer> {
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/cosmetic-packs") return { status: 200, body: cosmeticPacksFull() };
      if (call.method === "GET" && call.path === "/api/collection") return { status: 200, body: collection };
      if (call.method === "GET" && call.path === "/api/cosmetics") return { status: 200, body: owned };
      if (call.method === "POST" && call.path === "/api/cosmetic-packs/chase") {
        return { status: 200, body: { shardBar: { points: 0, size: 20 }, unopened: 1, odds: cosmeticPacksFull().odds } };
      }
      return undefined;
    });
  }

  it("R2683000 Confirm sends exactly one chase purchase, empties the bar, and takes the choice with it", async () => {
    const server = chaseServer();
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();
    expect(screen.getByTestId(T.shardChoice)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.chasePick(AURORA.id)));
    await flush();

    expect(server.to("POST", "/api/cosmetic-packs/chase"), "the first press sends nothing").toHaveLength(0);
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Buy Aurora table? This spends your full Chase Shard bar.");

    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await flush();

    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(server.to("POST", "/api/cosmetic-packs/chase")[0]?.body).toEqual({ cosmeticId: AURORA.id });

    // A playmat sits on no card, so it grows in instead.
    const reveal = screen.getByTestId(G.scene);
    expect(reveal).toHaveAttribute("data-treatment", "grow");
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Aurora table · Legendary · Chase");
    expect(shardBar()).toHaveTextContent("0 / 20");
    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(0)");
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("R3015004 a chase card list offers only cards that do not already wear the cosmetic", async () => {
    const collection = collectionOf({
      entries: [
        { cardId: "core-001", quantity: 1 },
        { cardId: "core-004", quantity: 1 },
        { cardId: "core-008", quantity: 1 },
      ],
    });
    const owned = ownedCosmeticsOf({ cards: [{ cardId: "core-001", cosmeticId: FOIL.id }] });
    const server = chaseCardServer(collection, owned);
    render(<CosmeticPacks token={TOKEN} registry={[FOIL]} />);
    await flush();

    expect(screen.getByTestId(T.chasePick(FOIL.id))).toBeInTheDocument();
    const select = screen.getByTestId(T.chaseCards(FOIL.id)) as HTMLSelectElement;
    expect(select.value).toBe("core-004");
    expect(Array.from(select.options).map((option) => option.value)).toEqual(["core-004", "core-008"]);

    fireEvent.click(screen.getByTestId(T.chasePick(FOIL.id)));
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await flush();

    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(server.to("POST", "/api/cosmetic-packs/chase")[0]?.body).toEqual({ cosmeticId: FOIL.id, cardId: "core-004" });
  });

  it("R3015004 with one buyable card the chase hides its card select and buys that card", async () => {
    // `CATALOG` holds the default fixture's `core-051-1` token ("KY's Empty Notebook"), so the collection
    // is pinned to two cards.
    const collection = collectionOf({
      entries: [
        { cardId: "core-001", quantity: 1 },
        { cardId: "core-004", quantity: 1 },
      ],
    });
    const owned = ownedCosmeticsOf({ cards: [{ cardId: "core-001", cosmeticId: FOIL.id }] });
    const server = chaseCardServer(collection, owned);
    render(<CosmeticPacks token={TOKEN} registry={[FOIL]} />);
    await flush();

    expect(screen.getByTestId(T.chasePick(FOIL.id))).toBeEnabled();
    expect(screen.queryByTestId(T.chaseCards(FOIL.id))).toBeNull();

    fireEvent.click(screen.getByTestId(T.chasePick(FOIL.id)));
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await flush();

    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(server.to("POST", "/api/cosmetic-packs/chase")[0]?.body).toEqual({ cosmeticId: FOIL.id, cardId: "core-004" });
  });

  it("R3349000 a chase buy takes the screen", async () => {
    const MOLTEN: RegistryCosmetic = {
      id: "foil-molten-gold",
      kind: "foil",
      name: "Molten gold",
      rarity: "Legendary",
      default: false,
      starter: false,
      chase: true,
    };
    const server = chaseServer();
    render(<CosmeticPacks token={TOKEN} registry={[MOLTEN]} />);
    await flush();

    fireEvent.click(screen.getByTestId(T.chasePick(MOLTEN.id)));
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await flush();

    // A Legendary chase on a card takes the screen; a tap moves on.
    const scene = screen.getByTestId(G.scene);
    expect(scene).toHaveAttribute("data-treatment", "takeover");
    expect(scene.querySelector('[data-testid="fullscreen-art"]')).not.toBeNull();
    expect(screen.getByTestId(G.name(0))).toHaveTextContent("Molten gold · Legendary · Chase");
    fireEvent.click(screen.getByTestId("fullscreen-art"));
    expect(screen.queryByTestId(G.scene)).toBeNull();
    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(1);
    expect(screen.queryByTestId(T.shardChoice)).toBeNull();
  });

  it("R2683000 the first Buy asks in the row, in the reader's language, with Cancel focused, and sends nothing", async () => {
    await setLocale("zh-CN");
    const server = chaseServer();
    render(<CosmeticPacks token={TOKEN} registry={[{ ...AURORA, name: "Cracked ice" }]} />);
    await flush();

    fireEvent.click(screen.getByTestId(T.chasePick(AURORA.id)));

    const dialog = screen.getByRole("alertdialog", { name: "购买碎冰？这将消耗整个追猎碎片进度条。" });
    expect(screen.getByTestId(T.chaseAsk(AURORA.id))).toBe(dialog);
    // R3221000: Cancel first and the close (no ✕), Confirm last.
    expect(within(dialog).getAllByRole("button").map((button) => button.dataset.testid)).toEqual([
      T.chaseCancel(AURORA.id),
      T.chaseConfirm(AURORA.id),
    ]);
    expect(screen.queryByTestId(T.chasePick(AURORA.id)), "the question takes the Buy's place").toBeNull();
    expect(screen.getByTestId(T.shardChoice)).toContainElement(dialog);
    expect(screen.getByRole("button", { name: "取消" })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "确认" })).toBeEnabled();
    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);
  });

  it("R711000 the chase row and its card label name the cosmetic in the reader's language", async () => {
    await setLocale("zh-CN");
    const ASTRAL = REGISTRY.find((entry) => entry.id === "table-astral")!;
    const MOLTEN: RegistryCosmetic = {
      id: "foil-molten-gold",
      kind: "foil",
      name: "Molten gold",
      rarity: "Legendary",
      default: false,
      starter: false,
      chase: true,
    };
    chaseServer();
    render(<CosmeticPacks token={TOKEN} registry={[ASTRAL, MOLTEN]} />);
    await flush();

    const choice = screen.getByTestId(T.shardChoice);
    expect(choice).toHaveTextContent(zhCN["Astral"]);
    expect(choice).toHaveTextContent(zhCN["Molten gold"]);
    expect(choice).toHaveTextContent("神话");
    expect(choice).toHaveTextContent("传说");
    expect(choice).toHaveTextContent("追猎");
    expect(choice).toHaveTextContent(`${zhCN["Molten gold"]}所属卡牌`);
    expect(choice).not.toHaveTextContent("Molten gold");
    expect(choice).not.toHaveTextContent("Astral");
  });

  it("R2683000 Cancel and Escape spend nothing and return focus to Buy", async () => {
    const server = chaseServer();
    render(<CosmeticPacks token={TOKEN} registry={[AURORA]} />);
    await flush();
    const keydown = vi.fn();
    window.addEventListener("keydown", keydown);

    fireEvent.click(screen.getByTestId(T.chasePick(AURORA.id)));
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.chasePick(AURORA.id)), "Cancel puts the focus back on Buy").toHaveFocus();
    expect(screen.getByTestId(T.chasePick(AURORA.id))).toBeEnabled();

    fireEvent.click(screen.getByTestId(T.chasePick(AURORA.id)));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("button", { name: "Cancel" }), { key: "Escape" });

    window.removeEventListener("keydown", keydown);
    expect(keydown, "Escape answers Cancel and goes no further").not.toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(screen.getByTestId(T.chasePick(AURORA.id)), "Escape puts the focus back on Buy").toHaveFocus();
    expect(server.to("POST", "/api/cosmetic-packs/chase")).toHaveLength(0);
    expect(shardBar()).toHaveTextContent("20 / 20");
  });

  it("under reduced motion the end state shows at once: the full bar, the choice and its moment", async () => {
    writeSettings({ reduceMotion: true });
    await opened();

    expect(shardBar()).toHaveAttribute("data-state", "resting");
    expect(shardFill()).toBe("scaleX(1)");
    expect(shardBar()).toHaveTextContent("20 / 20");
    expect(screen.queryByTestId(T.shardBurst), "nothing bursts").toBeNull();
    expect(screen.getByTestId(T.shardChoice)).toBeInTheDocument();
    expect(screen.getByTestId(chaseMoment)).toHaveTextContent("The bar is full — pick a chase:");
    expect(screen.getByTestId(`${T.openingBars}-card`)).toHaveAttribute("data-state", "resting");
    expect(screen.getByTestId(`${T.openingBars}-cosmetic`)).toHaveAttribute("data-state", "resting");
    expect(screen.getByTestId(T.cosmeticPackObject)).toHaveAttribute("data-motion", "reduce");
  });
});

/** R10188000: how many places on the stage hold a pack, the front one always among them. */
function packsOnStage(): number {
  const beside = Array.from({ length: STAGE_PACKS_MAX - 1 }, (_, index) => screen.getByTestId(T.stageSlot(index + 1)));
  return 1 + beside.filter((slot) => slot.getAttribute("data-on") === "true").length;
}

/** What a press shows at once: the number, the total and the packs, with nothing awaited. */
function expectAmount(count: number): void {
  expect(text(T.qty)).toBe(formatNumber(count));
  expect(text(T.total)).toContain(`${formatNumber(count * PACK_PRICE_JLORE)} Jlore`);
  expect(packsOnStage(), `packs on the stage for ${String(count)}`).toBe(Math.min(count, STAGE_PACKS_MAX));
}

async function openStage(jlore: number, pack = "Core"): Promise<void> {
  shopServer({ wallet: { status: 200, body: { jlore } } });
  render(<Shop token={TOKEN} />);
  await screen.findByTestId(T.wallet);
  await openDetail(pack);
}

const press = (id: string): void => {
  fireEvent.click(screen.getByTestId(id));
};

describe("R10188000 the pack's page shows the packs being bought on a stage", () => {
  it("R10188000 raising the amount puts another pack on the stage, and lowering it takes one away", async () => {
    await openStage(2500);
    expectAmount(1);
    press(T.inc);
    expectAmount(2);
    press(T.inc);
    expectAmount(3);
    press(T.dec);
    expectAmount(2);
    press(T.dec);
    expectAmount(1);
  });

  it("R10188000 a quick pick fills the stage at once, and quick presses leave only the last amount's packs", async () => {
    await openStage(2500);
    press(T.quick(10));
    expectAmount(10);
    press(T.quick(1));
    expectAmount(1);
    press(T.quick(5));
    expectAmount(5);
    for (const id of [T.inc, T.dec, T.dec, T.dec, T.inc]) press(id);
    expectAmount(4);
    expect(screen.getAllByTestId(/^shop-stage-slot-/u), "the places are fixed: nothing is queued").toHaveLength(STAGE_PACKS_MAX - 1);
  });

  it("R10188000 the stage holds at most STAGE_PACKS_MAX packs while the number goes on", async () => {
    await openStage((PACKS_BUY_MAX + 1) * PACK_PRICE_JLORE);
    for (let count = 2; count <= PACKS_BUY_MAX; count += 1) {
      press(T.inc);
      expectAmount(count);
    }
    expect(packsOnStage()).toBe(STAGE_PACKS_MAX);
    press(T.quick(1));
    for (let count = 2; count < STAGE_PACKS_MAX; count += 1) press(T.inc);
    expectAmount(STAGE_PACKS_MAX - 1);
  });

  it("R10188000 a wallet that covers one pack keeps one on the stage", async () => {
    for (const jlore of [PACK_PRICE_JLORE, 0]) {
      await openStage(jlore);
      expect(packsOnStage(), `${String(jlore)} Jlore`).toBe(1);
      expect(screen.getByTestId(T.inc)).toBeDisabled();
      cleanup();
      clearReadCache();
    }
  });

  it.each([
    ["the panel's switch", () => writeSettings({ reduceMotion: true })],
    ["the effects' motion setting", () => setFxSettings({ motion: "reduce" })],
  ])("R10188000 under reduced motion the packs change with no drop: %s", async (_name, reduce) => {
    reduce();
    await openStage(2500);
    // The stylesheet's transition needs `full` (pack-grid.css), so the packs change at once.
    expect(screen.getByTestId(T.stage)).toHaveAttribute("data-motion", "reduce");
    press(T.quick(5));
    expectAmount(5);
    press(T.dec);
    expectAmount(4);
  });

  it("R10188000 a screen reader meets one pack, and the stage wears its set's colors", async () => {
    await openStage(2500, "Meditative");
    press(T.quick(10));
    const stage = screen.getByTestId(T.stage);
    expect(stage).toHaveAttribute("data-pack", "Meditative");
    expect(stage).toHaveAttribute("data-motion", "full");
    for (let slot = 1; slot < STAGE_PACKS_MAX; slot += 1) {
      expect(screen.getByTestId(T.stageSlot(slot))).toHaveAttribute("aria-hidden", "true");
    }
    const front = screen.getByTestId(T.detailObject);
    expect(front.closest('[aria-hidden="true"]')).toBeNull();
    const read = [...stage.querySelectorAll(".pack-object")].filter((pack) => pack.closest('[aria-hidden="true"]') === null);
    expect(read).toEqual([front]);
  });

  it("R10188000 one pack flies from the front of the stage, however many were bought", async () => {
    await openStage(2500);
    press(T.quick(10));
    press(T.buy("Core"));
    press(T.confirm);
    expect(await screen.findByTestId(T.bought)).toBeInTheDocument();
    const copies = screen.getAllByTestId(T.fly("Core"));
    expect(copies).toHaveLength(1);
    expect(copies[0]!.parentElement, "it starts over the front pack").toContainElement(screen.getByTestId(T.detailObject));
    expect(copies[0]!.closest(".shop-stage__slot")).toBeNull();
  });
});

/* the stylesheet */

type Block = { prelude: string; body: string };

function blocks(text: string): Block[] {
  const out: Block[] = [];
  let depth = 0;
  let start = 0;
  let open = 0;
  for (let at = 0; at < text.length; at += 1) {
    const char = text[at];
    if (char === "{") {
      if (depth === 0) open = at;
      depth += 1;
    } else if (char === "}") {
      depth -= 1;
      if (depth === 0) {
        out.push({ prelude: text.slice(start, open).trim(), body: text.slice(open + 1, at) });
        start = at + 1;
      }
    }
  }
  return out;
}

function properties(body: string): string[] {
  return body
    .split(";")
    .map((declaration) => declaration.split(":")[0]!.trim())
    .filter((name) => name !== "");
}

/** vitest stubs CSS imports, so the file is read from the test's working directory. */
const sheet: string = (() => {
  for (const candidate of ["src/shop/pack-grid.css", "apps/web/src/shop/pack-grid.css"]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  }
  throw new Error(`pack-grid.css not found from ${process.cwd()}`);
})();
const top = blocks(sheet);
const keyframes = top.filter((block) => block.prelude.startsWith("@keyframes"));
const gates = top.filter((block) => block.prelude.startsWith("@media"));
const rules = top.filter((block) => !block.prelude.startsWith("@"));

describe("#5819 pack-grid.css", () => {
  it("its keyframes animate only transform and opacity", () => {
    expect(keyframes.map((block) => block.prelude)).toEqual(["@keyframes shop-pack-fly-up"]);
    for (const block of keyframes) {
      const animated = blocks(block.body).flatMap((stop) => properties(stop.body));
      expect(animated.length, block.prelude).toBeGreaterThan(0);
      for (const name of animated) expect(["transform", "opacity"], `${block.prelude}: ${name}`).toContain(name);
    }
  });

  it("reduce motion stills the lift and the flight: they play only inside the gate of both switches, the flight's length from SHOP_FLY_MS", () => {
    for (const rule of rules) {
      for (const name of properties(rule.body)) {
        expect(name, `${rule.prelude}: ${name}`).not.toMatch(/^(animation|transition)/);
      }
    }
    const phone = gates.filter((gate) => gate.prelude.includes("max-width"));
    expect(phone).toHaveLength(1);
    for (const rule of blocks(phone[0]!.body)) {
      for (const name of properties(rule.body)) {
        expect(name, `${phone[0]!.prelude}: ${name}`).not.toMatch(/^(animation|transition)/);
      }
    }
    const motion = gates.filter((gate) => !phone.includes(gate));
    expect(motion.map((gate) => gate.prelude)).toEqual(["@media (prefers-reduced-motion: no-preference)"]);

    const gated = blocks(motion[0]!.body);
    const flat = (prelude: string): string => prelude.replace(/\s+/gu, "");
    expect(gated.map((rule) => flat(rule.prelude))).toEqual([
      ':root:not([data-reduce-motion="true"]).shop-tile',
      ':root:not([data-reduce-motion="true"]).shop-tile:hover,:root:not([data-reduce-motion="true"]).shop-tile:focus-visible',
      ':root:not([data-reduce-motion="true"]).shop-stage[data-motion="full"].shop-stage__slot',
      ':root:not([data-reduce-motion="true"]).shop-fly',
    ]);
    const fly = gated.find((rule) => rule.prelude.endsWith(".shop-fly"))!;
    expect(fly.body).toMatch(/animation:\s*shop-pack-fly-up\s+var\(--shop-fly-ms\)/);
  });

  it("the tiles clear the tap area and pin their price and badge to the foot of an even row", () => {
    const tile = rules.find((rule) => rule.prelude === ".shop-tile")!;
    expect(tile.body).toMatch(/min-height:\s*44px/);
    const grid = rules.find((rule) => rule.prelude === ".shop-grid")!;
    expect(grid.body).toMatch(/grid-auto-rows:\s*1fr/);
    expect(grid.body).toMatch(/repeat\(auto-fill, minmax\(11rem, 1fr\)\)/);
    const phoneBody = gates.find((gate) => gate.prelude.includes("max-width"))!.body;
    expect(phoneBody).toMatch(/minmax\(8\.5rem, 1fr\)/);
  });

  it("the check would catch a layout property in a keyframe", () => {
    const [bad] = blocks("@keyframes x { from { transform: none } to { left: 4px; opacity: 0 } }");
    const animated = blocks(bad!.body).flatMap((stop) => properties(stop.body));
    expect(animated).toContain("left");
  });
});

describe("R1955000 a cosmetic pack's new cosmetic is equipped from its reveal", () => {
  type Slot = OpenedCosmeticPackResponse["slots"][number];

  beforeEach(() => {
    resetCosmeticsForTests();
  });

  afterEach(() => {
    resetCosmeticsForTests();
  });

  const cosmetic = (cosmeticId: string, cardId: string | null): Slot => ({
    rarity: "Epic",
    grant: { kind: "cosmetic", cosmeticId, cosmeticRarity: "Epic", cardId, cardGranted: false },
  });

  async function opened(slots?: Slot[]): Promise<void> {
    cosmeticServer({ open: { status: 200, body: { ...openedCosmeticPack(), ...(slots === undefined ? {} : { slots }) } } });
    render(<CosmeticPacks token={TOKEN} />);
    await screen.findByTestId(T.unopened);
    fireEvent.click(screen.getByTestId(T.open));
    await screen.findByTestId(T.reveal);
  }

  it("R1955000 a per-card cosmetic's Equip writes the pick of the card it was granted on, and the Collection link stays", async () => {
    await opened([
      cosmetic("border-filigree", "core-004"),
      openedCosmeticPack().slots[0]!,
      openedCosmeticPack().slots[2]!,
    ]);
    expect(screen.getByTestId(T.equip(0))).toHaveTextContent("Equip");

    fireEvent.click(screen.getByTestId(T.equip(0)));
    expect(readCardPicks("core-004").border).toBe("border-filigree");
    expect(readCosmetics().border, "the account's pick is not touched").toBe(DEFAULT_CARD_COSMETICS.border);
    expect(screen.getByTestId(T.equip(0))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(0))).toBeDisabled();

    // A full art goes on the card it was granted on, not the first slot's: a retired one, from before #3015,
    // as the level it maps to (R3015005).
    fireEvent.click(screen.getByTestId(T.equip(1)));
    expect(readCardPicks("core-008").fullArt).toBe("version-full-art");
    expect(readCardPicks("core-004").fullArt).toBeUndefined();

    expect(screen.queryByTestId(T.equip(2)), "bars offer none").toBeNull();
    expect(screen.getByTestId(T.equipLink)).toHaveAttribute("href", "/collection?section=cosmetics");
  });

  it("R1955000 an account cosmetic's Equip writes the account's pick of its kind, and a portrait offers none", async () => {
    await opened([
      cosmetic("table-wood", null),
      cosmetic("field-snow", null),
      cosmetic("card-back-tidal", null),
      cosmetic("portrait-timmy", null),
      openedCosmeticPack().slots[2]!,
    ]);
    for (const index of [0, 1, 2]) fireEvent.click(screen.getByTestId(T.equip(index)));
    expect(readCosmetics()).toMatchObject({ table: "table-wood", field: "field-snow", cardBack: "card-back-tidal" });
    for (const index of [0, 1, 2]) expect(screen.getByTestId(T.equip(index))).toHaveTextContent("Equipped");
    expect(screen.queryByTestId(T.equip(3)), "a portrait is a deck's pick").toBeNull();
    expect(screen.queryByTestId(T.equip(4))).toBeNull();
    expect(screen.getByTestId(T.equipLink)).toBeInTheDocument();
  });

  it("R3015003 an out-of-order pull says it granted every level below it, and equips its own level", async () => {
    const skip: Slot = {
      rarity: "Mythic",
      grant: {
        kind: "cosmetic",
        cosmeticId: "version-full-art-signed",
        cosmeticRarity: "Mythic",
        cardId: "core-004",
        cardGranted: false,
        below: ["version-full-art", "version-full-art-animated"],
      },
    };
    await opened([skip, cosmetic("version-animated", "core-008"), openedCosmeticPack().slots[2]!]);
    expect(screen.getByTestId(T.below(0))).toHaveTextContent("and every level below it");
    expect(screen.queryByTestId(T.below(1)), "an in-order pull, its next level alone").toBeNull();

    fireEvent.click(screen.getByTestId(T.equip(0)));
    expect(readCardPicks("core-004").fullArt).toBe("version-full-art-signed");
    fireEvent.click(screen.getByTestId(T.equip(1)));
    expect(readCardPicks("core-008").fullArt).toBe("version-animated");
  });

  it("R1955000 a cosmetic the store already holds shows Equipped from the reveal", async () => {
    writeCosmetics({ table: "table-wood" });
    await opened();
    expect(screen.getByTestId(T.equip(1))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(1))).toBeDisabled();
    expect(screen.getByTestId(T.equip(0))).toHaveTextContent("Equip");
    expect(screen.getByTestId(T.equip(0))).toBeEnabled();
  });
});

describe("R3211000 the panels fold the page's answers and read once what they leave out", () => {
  it("R3211000 withBought sets the bought kind's count, keeps the others and the shelf's order, and drops an empty kind", () => {
    const held = [
      { pack: GLOBAL_PACK_NAME, count: 1 },
      { pack: "Classic", count: 2 },
    ];
    expect(withBought(held, { pack: "Core", jlore: 9, unopened: 4 })).toEqual([
      { pack: GLOBAL_PACK_NAME, count: 1 },
      { pack: "Core", count: 4 },
      { pack: "Classic", count: 2 },
    ]);
    expect(withBought(held, { pack: "Classic", jlore: 9, unopened: 0 })).toEqual([{ pack: GLOBAL_PACK_NAME, count: 1 }]);
  });

  it("R3211000 an opened pack's answer folds into the shelf's count with no read", async () => {
    const server = shopServer();
    const { rerender } = render(<Shop token={TOKEN} />);
    await screen.findByTestId(T.wallet);
    expect(text(T.held("Core"))).toBe("2 owned");

    rerender(<Shop token={TOKEN} opened={openedPack()} />);
    await waitFor(() => {
      expect(text(T.held("Core"))).toBe("1 owned");
    });
    expect(text(T.held(GLOBAL_PACK_NAME)), "another kind is untouched").toBe("1 owned");

    rerender(<Shop token={TOKEN} opened={{ ...openedPack(), unopened: 0 }} />);
    await waitFor(() => {
      expect(screen.queryByTestId(T.held("Core")), "none held, no badge").toBeNull();
    });
    expect(text(T.wallet), "an opening spends no Jlore").toBe("37 Jlore");
    expect(server.to("GET", "/api/packs")).toHaveLength(1);
    expect(server.to("GET", "/api/wallet")).toHaveLength(1);
  });

  it("R3211000 a buy hands the page its answer", async () => {
    const onChanged = vi.fn<(bought: BoughtPackResponse) => void>();
    shopServer({ wallet: { status: 200, body: { jlore: 250 } } });
    render(<Shop token={TOKEN} onChanged={onChanged} />);
    await screen.findByTestId(T.wallet);

    await openDetail("Core");
    fireEvent.click(screen.getByTestId(T.buy("Core")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByText("150 Jlore")).toBeInTheDocument();
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(onChanged).toHaveBeenCalledWith({ pack: "Core", jlore: 150, unopened: 3 });
  });

  it("R3211000 a cosmetic opening reads the chase choice's inputs only when it leaves the bar full", async () => {
    // Short of full: neither the collection nor the cosmetics are read.
    const short = cosmeticServer({
      open: { status: 200, body: { ...openedCosmeticPack(), shardBefore: 5, shardBar: { points: 6, size: 20 } } },
    });
    const onChanged = vi.fn<(opened?: OpenedCosmeticPackResponse) => void>();
    render(<CosmeticPacks token={TOKEN} onChanged={onChanged} />);
    fireEvent.click(await screen.findByTestId(T.open));
    await screen.findByTestId(T.reveal);
    expect(await screen.findByTestId(T.shardBar)).toHaveTextContent("6 / 20");
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
    expect(short.to("GET", "/api/collection")).toHaveLength(1);
    expect(short.to("GET", "/api/cosmetics")).toHaveLength(1);
    expect(short.to("GET", "/api/cosmetic-packs")).toHaveLength(1);
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(onChanged).toHaveBeenCalledWith(expect.objectContaining({ unopened: 1, shardBar: { points: 6, size: 20 } }));
    cleanup();
    clearReadCache();

    // Full: both are read once each.
    const full = cosmeticServer();
    render(<CosmeticPacks token={TOKEN} />);
    fireEvent.click(await screen.findByTestId(T.open));
    await screen.findByTestId(T.reveal);
    await waitFor(() => {
      expect(full.to("GET", "/api/collection")).toHaveLength(2);
      expect(full.to("GET", "/api/cosmetics")).toHaveLength(2);
    });
  });

  it("R3211000 the page's settled count reads the packs again, and the choice's inputs only when the bar is full", async () => {
    const answers: { packs?: Reply } = {};
    const server = cosmeticServer(answers);
    const { rerender } = render(<CosmeticPacks token={TOKEN} />);
    expect(await screen.findByTestId(T.unopened)).toHaveTextContent("Cosmetic pack: 2 unopened");
    const reads = (path: string): number => server.to("GET", path).length;
    expect([reads("/api/cosmetic-packs"), reads("/api/collection"), reads("/api/cosmetics")]).toEqual([1, 1, 1]);

    // A card pack's opening paid a cosmetic pack: the bar is short, so only the packs are read.
    answers.packs = { status: 200, body: { ...cosmeticPacksInfo(), unopened: 3 } };
    expireRead(TOKEN, keptPaths.cosmeticPacks);
    rerender(<CosmeticPacks token={TOKEN} settled={1} />);
    await waitFor(() => {
      expect(text(T.unopened)).toBe("Cosmetic pack: 3 unopened");
    });
    expect([reads("/api/cosmetic-packs"), reads("/api/collection"), reads("/api/cosmetics")]).toEqual([2, 1, 1]);

    // One that filled the bar: its inputs are read too (an opening forgets the kept answers, R3206000).
    answers.packs = { status: 200, body: cosmeticPacksFull() };
    expireRead(TOKEN, keptPaths.cosmeticPacks);
    expireRead(TOKEN, keptPaths.collection);
    expireRead(TOKEN, keptPaths.cosmetics);
    rerender(<CosmeticPacks token={TOKEN} settled={2} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.shardBar)).toHaveTextContent("20 / 20");
    });
    await waitFor(() => {
      expect([reads("/api/collection"), reads("/api/cosmetics")]).toEqual([2, 2]);
    });
    expect(reads("/api/cosmetic-packs")).toBe(3);

    answers.packs = refusal(503, "unavailable", "the cosmetic packs are not reachable");
    expireRead(TOKEN, keptPaths.cosmeticPacks);
    rerender(<CosmeticPacks token={TOKEN} settled={3} />);
    expect(await screen.findByTestId(T.packsError)).toHaveTextContent("the cosmetic packs are not reachable");
    expect(screen.getByTestId(T.shardBar)).toHaveTextContent("20 / 20");
    expect(screen.queryByTestId(T.packsLoadError)).toBeNull();
  });

  it("R3211000 a page that never settled reads nothing beyond the mount's three and the balance", async () => {
    const server = cosmeticServer();
    render(<CosmeticPacks token={TOKEN} settled={0} />);
    await screen.findByTestId(T.unopened);
    expect(server.calls.filter((call) => call.method === "GET").map((call) => call.path).sort()).toEqual([
      "/api/collection",
      "/api/cosmetic-packs",
      "/api/cosmetics",
      "/api/wallet",
    ]);
  });
});

describe("R10042000 cosmetic packs for Jlore", () => {
  const TILE = T.tile("cosmetic");

  async function openDetail(): Promise<void> {
    const tile = await screen.findByTestId(TILE);
    await waitFor(() => {
      expect(tile).toBeEnabled();
    });
    fireEvent.click(tile);
  }

  it("R10042000 the tile shows the server's price, and several are bought in one spend, asked first", async () => {
    const onBought = vi.fn();
    let answer: (reply: Reply) => void = () => undefined;
    const server = cosmeticServer({
      jlore: 500,
      buy: () =>
        new Promise<Reply>((resolve) => {
          answer = resolve;
        }),
    });
    render(<CosmeticPacks token={TOKEN} onBought={onBought} />);
    expect(await screen.findByTestId(T.price("cosmetic"))).toHaveTextContent("70 Jlore");
    await openDetail();
    expect(screen.getByTestId(T.detail)).toHaveTextContent("Cosmetic pack");
    expect(screen.getByTestId(T.detail)).not.toHaveTextContent("pity");
    fireEvent.click(screen.getByTestId(T.quick(5)));
    expect(screen.getByTestId(T.total)).toHaveTextContent("350 Jlore");
    fireEvent.click(screen.getByTestId(T.buy("cosmetic")));
    expect(screen.getByTestId(T.ask)).toHaveTextContent("Buy 5 × Cosmetic pack for 350 Jlore?");
    expect(server.to("POST", "/api/cosmetic-packs/buy")).toHaveLength(0);
    const confirm = screen.getByTestId(T.confirm);
    fireEvent.click(confirm);
    fireEvent.click(confirm);
    await waitFor(() => {
      expect(server.to("POST", "/api/cosmetic-packs/buy").map((call) => call.body)).toEqual([{ count: 5 }]);
    });
    await act(async () => {
      answer({ status: 200, body: { jlore: 150, unopened: 7 } });
      await Promise.resolve();
    });
    expect(await screen.findByTestId(T.bought)).toHaveTextContent("5 × Cosmetic pack added to your unopened packs.");
    expect(text(T.unopened)).toContain("7 unopened");
    expect(onBought).toHaveBeenCalledWith({ jlore: 150, unopened: 7 });
    expect(announceWallet).toHaveBeenCalledWith(150);

    fireEvent.click(screen.getByTestId(T.openNow));
    await waitFor(() => {
      expect(screen.getByTestId(T.open), "Open now leads to this panel's Open").toHaveFocus();
    });
  });

  it("R10042000 a short wallet says how much is missing, and a refusal moves nothing", async () => {
    cosmeticServer({ jlore: 40 });
    render(<CosmeticPacks token={TOKEN} />);
    await openDetail();
    expect(screen.getByTestId(T.shortfall("cosmetic"))).toHaveTextContent("Short by 30 Jlore");
    expect(screen.getByTestId(T.buy("cosmetic"))).toBeDisabled();
    cleanup();
    clearReadCache();
    __resetWalletForTests();

    cosmeticServer({ jlore: 100, buy: () => refusal(409, "conflict", "not enough Jlore for a cosmetic pack") });
    render(<CosmeticPacks token={TOKEN} />);
    await openDetail();
    fireEvent.click(screen.getByTestId(T.buy("cosmetic")));
    fireEvent.click(screen.getByTestId(T.confirm));
    expect(await screen.findByTestId(T.detailError)).toHaveTextContent("not enough Jlore for a cosmetic pack");
    expect(text(T.unopened)).toContain("2 unopened");
  });
});
