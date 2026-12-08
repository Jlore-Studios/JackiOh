// The token picker (#1309, #2251), from fixture responses: both bars and the cycle's next step, the
// held counts and the link to the Collection where each token is spent (R2730000), and the page's next
// revision reading the bars again. R1953001: no token is picked here (collection/TokenOffer.test.tsx
// holds the offers).

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { keptPaths, type TokenBarsResponse } from "../net/api.ts";
import { expireRead } from "../net/readCache.ts";
import { paths } from "../net/navigate.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { expectSkeleton } from "../test/skeleton.ts";
import { refusal, stubServer, type Reply } from "../test/stubServer.ts";
import { openedPack } from "../packs/fixtures.ts";
import { collectionOf, tokenBars } from "./fixtures.ts";
import { fittingCards, quantitiesOf, shopTestid as T, withOpeningBars, type RegistryCosmetic } from "./shop.ts";
import TokenPicker, { tokenPickerTestid } from "./TokenPicker.tsx";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  resetLocaleForTests();
});

const TOKEN = "token-1";

function entry(over: Partial<RegistryCosmetic> & { id: string }): RegistryCosmetic {
  return {
    kind: "foil",
    name: over.id,
    rarity: "Common",
    default: false,
    starter: false,
    chase: false,
    ...over,
  };
}

describe("#1309 the picker model", () => {
  it("a full art fits only its named card, owned", () => {
    const fullArt = entry({ id: "fa", kind: "fullArt", rarity: "Epic", card: "core-001" });
    expect(fittingCards(fullArt, quantitiesOf(collectionOf()))).toEqual(["core-001"]);
    expect(fittingCards(fullArt, quantitiesOf(collectionOf({ entries: [{ cardId: "core-002", quantity: 1 }] })))).toEqual(
      [],
    );
  });
});

/** The picker's reads, answered from the fixtures unless a test says otherwise. */
function tokenServer(answers: { bars?: Reply } = {}): ReturnType<typeof stubServer> {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/tokens") {
      return answers.bars ?? { status: 200, body: tokenBars() };
    }
    return undefined;
  });
}

describe("#1309 the token picker", () => {
  it("R1953001 R2730000 the shop shows the bars, the next step and the held counts, lists no card, offers no Unlock and links to the Collection", async () => {
    const bars = tokenBars();
    const server = tokenServer({
      bars: {
        status: 200,
        body: { ...bars, tokens: { ...bars.tokens, cosmeticRare: 2, cosmeticEpic: 1 } } satisfies TokenBarsResponse,
      },
    });
    render(<TokenPicker token={TOKEN} />);

    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");
    const cardCard = screen.getByTestId(tokenPickerTestid.card);
    const cosmeticCard = screen.getByTestId(tokenPickerTestid.cosmetic);
    // Two cards, one per bar: each holds its bar and its counts.
    expect(cardCard).toContainElement(screen.getByTestId(T.cardBar));
    expect(cardCard).toContainElement(screen.getByTestId(T.heldCard));
    expect(cosmeticCard).toContainElement(screen.getByTestId(T.cosmeticBar));
    expect(cosmeticCard).toContainElement(screen.getByTestId(T.nextStep));
    expect(screen.getByTestId(T.cosmeticBar)).toHaveTextContent("30 / 150");
    expect(screen.getByTestId(T.nextStep)).toHaveTextContent("Epic token");
    expect(screen.getByTestId(T.heldCard)).toHaveTextContent("Card tokens held: 1");
    // The held cosmetic tokens still show.
    expect(screen.getByTestId(T.heldRare)).toHaveTextContent("Rare tokens held: 2");
    expect(screen.getByTestId(T.heldEpic)).toHaveTextContent("Epic tokens held: 1");
    // Each card says where its tokens are spent, and links there.
    expect(screen.getByTestId(tokenPickerTestid.cardSpend)).toHaveAttribute("href", paths.collectionSection("cards"));
    expect(screen.getByTestId(tokenPickerTestid.cardSpend)).toHaveTextContent("Spend card tokens in the Collection");
    expect(cardCard).toContainElement(screen.getByTestId(tokenPickerTestid.cardSpend));
    expect(screen.getByTestId(T.cosmeticSpend)).toHaveAttribute("href", paths.collectionSection("cosmetics"));
    expect(screen.getByTestId(T.cosmeticSpend)).toHaveTextContent("Spend cosmetic tokens in the Collection");
    expect(cosmeticCard).toContainElement(screen.getByTestId(T.cosmeticSpend));
    // No card is listed and no Unlock offered: the Collection's previews spend the tokens.
    expect(document.querySelector('[data-testid^="card-pool-"]')).toBeNull();
    expect(document.querySelector('[data-testid^="token-card-pick-"]')).toBeNull();
    expect(screen.queryByRole("button", { name: "Unlock" })).toBeNull();
    expect(server.to("GET", "/api/collection"), "the shop reads no collection").toHaveLength(0);
  });

  it("with no card token the shop says how one is paid", async () => {
    const bars = tokenBars();
    tokenServer({
      bars: { status: 200, body: { ...bars, tokens: { ...bars.tokens, card: 0 } } satisfies TokenBarsResponse },
    });
    render(<TokenPicker token={TOKEN} />);

    expect(await screen.findByTestId(T.heldCard)).toHaveTextContent("Card tokens held: 0");
    expect(screen.getByTestId(T.cardHint)).toHaveTextContent("A full card token bar pays a card token.");
  });

  it("#2115 the picker waits as a panel skeleton, and the bars take its place when the reads answer", async () => {
    tokenServer();
    render(<TokenPicker token={TOKEN} />);

    expectSkeleton(screen.getByTestId(T.tokenLoading), "panel");
    expect(screen.getByTestId(T.tokenLoading)).toHaveTextContent("Loading your tokens…");
    expect(screen.queryByTestId(T.cardBar)).toBeNull();

    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");
    expect(screen.queryByTestId(T.tokenLoading)).toBeNull();
    expect(screen.queryByText("Loading your tokens…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("#2053 a failed read says why in the reader's language", async () => {
    await setLocale("zh-CN");
    tokenServer({ bars: { status: 500 } });
    render(<TokenPicker token={TOKEN} />);
    expect(await screen.findByTestId(T.tokenLoadError)).toHaveTextContent("服务器返回了 500");
  });

  it("#1658 both bars are FillBars at the server's points and size, the next step beside the cosmetic bar", async () => {
    tokenServer();
    render(<TokenPicker token={TOKEN} />);

    const card = await screen.findByTestId(T.cardBar);
    const cosmetic = screen.getByTestId(T.cosmeticBar);
    expect(card).toHaveClass("fill-bar");
    expect(card).toHaveTextContent("Card token bar");
    expect(card.querySelector("progress")).toHaveProperty("value", 149);
    expect(card.querySelector("progress")).toHaveProperty("max", 150);
    expect(cosmetic).toHaveClass("fill-bar");
    expect(cosmetic).toHaveTextContent("Cosmetic token bar");
    expect(cosmetic.querySelector("progress")).toHaveProperty("value", 30);
    expect(cosmetic.querySelector("progress")).toHaveProperty("max", 150);
    expect(card).toHaveAttribute("data-state", "resting");
    expect(cosmetic).toHaveAttribute("data-state", "resting");
    expect(cosmetic.querySelector<HTMLElement>(".fill-bar__fill")?.style.transform).toBe("scaleX(0.2)");
    // #5821: each bar sits in its own card; the next step stands in the cosmetic bar's.
    const cosmeticCard = screen.getByTestId(tokenPickerTestid.cosmetic);
    expect(cosmeticCard).toContainElement(cosmetic);
    expect(cosmeticCard).toContainElement(screen.getByTestId(T.nextStep));
    expect(cosmeticCard).not.toContainElement(card);
  });

  // R2730000 removed the shop's card browser, so main's card-picker tests went with it. The
  // R2728000 Legendary readout they surrounded stays: the shop still shows it.
  it("R2728000 the shop shows Legendary tokens held and a Legendary next step at its size", async () => {
    const bars = tokenBars();
    tokenServer({
      bars: {
        status: 200,
        body: {
          ...bars,
          cosmeticBar: { points: 40, size: 100 },
          nextStep: "legendary",
          tokens: { ...bars.tokens, cosmeticLegendary: 2 },
        } satisfies TokenBarsResponse,
      },
    });
    render(<TokenPicker token={TOKEN} />);

    const cosmetic = await screen.findByTestId(T.cosmeticBar);
    expect(cosmetic).toHaveTextContent("40 / 100");
    expect(cosmetic.querySelector("progress")).toHaveProperty("max", 100);
    expect(screen.getByTestId(T.nextStep)).toHaveTextContent("Legendary token");
    expect(screen.getByTestId(T.heldLegendary)).toHaveTextContent("Legendary tokens held: 2");
  });

  it("the page's next revision reads the bars again", async () => {
    // The bars move at the server after the first read (another panel opened a pack).
    let bars = tokenBars();
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: bars };
      return undefined;
    });
    const { rerender } = render(<TokenPicker token={TOKEN} />);
    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");

    bars = { ...bars, cardBar: { ...bars.cardBar, points: 3 } };
    // R3206000: a fresh answer needs no read; the openings that move the bars drop it, and this one has aged out.
    expireRead(TOKEN, keptPaths.tokens);
    rerender(<TokenPicker token={TOKEN} revision={1} />);

    await waitFor(() => {
      expect(screen.getByTestId(T.cardBar)).toHaveTextContent("3 / 150");
    });
    expect(server.to("GET", "/api/tokens")).toHaveLength(2);
  });

  it("#1485 a failed read that works on the page's next revision shows the shop and drops the alert", async () => {
    const answers: { bars?: Reply } = { bars: refusal(503, "unavailable", "the token bars are not reachable") };
    tokenServer(answers);
    const { rerender } = render(<TokenPicker token={TOKEN} />);
    expect(await screen.findByTestId(T.tokenLoadError)).toHaveTextContent("the token bars are not reachable");

    answers.bars = { status: 200, body: tokenBars() };
    rerender(<TokenPicker token={TOKEN} revision={1} />);

    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");
    expect(screen.queryByTestId(T.tokenLoadError)).toBeNull();
    expect(screen.queryByTestId(T.tokenRetry)).toBeNull();
  });

  it("#1485 Try again reads once more, cannot be pressed twice while the read is out, and drops the alert once it works", async () => {
    const answers: { bars?: Reply } = { bars: refusal(503, "unavailable", "the token bars are not reachable") };
    const server = tokenServer(answers);
    render(<TokenPicker token={TOKEN} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.tokenRetry)).toBeEnabled();
    });
    expect(server.to("GET", "/api/tokens")).toHaveLength(1);

    answers.bars = { status: 200, body: tokenBars() };
    fireEvent.click(screen.getByTestId(T.tokenRetry));
    expect(screen.getByTestId(T.tokenRetry)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.tokenRetry));

    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");
    expect(screen.queryByTestId(T.tokenLoadError)).toBeNull();
    expect(server.to("GET", "/api/tokens")).toHaveLength(2);
  });
});

describe("R3211000 the picker folds an opening's bars", () => {
  it("R3211000 withOpeningBars takes the bars' points and sizes and keeps the held counts", () => {
    const before = tokenBars();
    const { bars } = openedPack();
    const after = withOpeningBars(before, bars);
    expect(after.cardBar).toEqual({ points: bars.card.after, size: bars.card.size });
    expect(after.cosmeticBar).toEqual({ points: bars.cosmetic.after, size: bars.cosmetic.size });
    // The answer does not carry these, and the server decides them (CLAUDE.md rule 7).
    expect(after.tokens).toBe(before.tokens);
    expect(after.nextStep).toBe(before.nextStep);
    expect(before.cardBar, "the bars read are not changed in place").toEqual({ points: 149, size: 150 });
  });

  it("R3211000 an opening's bars fold into the picker with no read, and the revision's read brings the held counts", async () => {
    const answers: { bars?: Reply } = {};
    const server = tokenServer(answers);
    const { rerender } = render(<TokenPicker token={TOKEN} />);
    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");

    const { bars } = openedPack();
    rerender(<TokenPicker token={TOKEN} opening={bars} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.cardBar)).toHaveTextContent("7 / 12");
    });
    expect(screen.getByTestId(T.cosmeticBar)).toHaveTextContent("9 / 30");
    expect(screen.getByTestId(T.heldCard), "the held counts wait for the read").toHaveTextContent("Card tokens held: 1");
    expect(server.to("GET", "/api/tokens"), "the fold is no read").toHaveLength(1);

    // The page reads once what the answer left out: the server's held counts replace the fold.
    const read = tokenBars();
    answers.bars = {
      status: 200,
      body: {
        ...read,
        cardBar: { points: 7, size: 12 },
        cosmeticBar: { points: 9, size: 30 },
        tokens: { ...read.tokens, card: 2 },
      } satisfies TokenBarsResponse,
    };
    expireRead(TOKEN, keptPaths.tokens);
    rerender(<TokenPicker token={TOKEN} opening={bars} revision={1} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.heldCard)).toHaveTextContent("Card tokens held: 2");
    });
    expect(screen.getByTestId(T.cardBar)).toHaveTextContent("7 / 12");
    expect(server.to("GET", "/api/tokens")).toHaveLength(2);
  });

  it("R3211000 an opening that arrives before the first read lands is not folded into nothing", async () => {
    tokenServer();
    const { bars } = openedPack();
    render(<TokenPicker token={TOKEN} opening={bars} />);
    // The panel has nothing to fold into yet: the read is what it shows, the server's numbers.
    expect(await screen.findByTestId(T.cardBar)).toHaveTextContent("149 / 150");
  });
});
