// The hero portraits and the emote menus (issue #75, SPEC §10.10, R641–R644, R1343): the portrait
// art and badges, your menu of your dealt hand, the opponent's one-item mute, and every way the menu
// must leave; and the hero's inspect view, with the same menu in it (#544, R1330–R1331): a click (or
// Enter) on a portrait hangs its menu off the portrait and a hold opens the view (R1449). The harness
// is the route's own wiring: `useEmotes` is the api `MatchHotseatRoute` and `PracticeRoute` hand `Game`.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { useLayoutEffect, useMemo, type ReactElement, type RefObject } from "react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import type { ActionBody, EmoteId, PlayerId, PlayerView, PortraitId } from "@jackioh/shared";
import { DEALT_PORTRAIT_IDS, EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, EMOTE_IDS, PORTRAIT_IDS, PORTRAITS } from "@jackioh/shared";

import { loadSoundTables } from "../audio/soundTablesLoader.ts";

import { flavourFor, loadFlavour } from "../cards/flavour.ts";
import { LONG_PRESS_MS, LONG_PRESS_SLOP_PX } from "../cards/inspect/constants.ts";
import { PORTRAIT_REACT_MS } from "../emotes/config.ts";
import { DEFAULT_EMOTE_HAND, type EmoteHands } from "../emotes/hand.ts";
import { portraitDefs } from "../emotes/portraits.ts";
import { useEmotes, type EmotesApi } from "../emotes/useEmotes.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { baseView, card, emptySide, fullBoardView } from "../test/fixtures.ts";
import { REDUCED_MOTION_QUERY } from "./animations.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";

function EmoteGame(props: {
  view: PlayerView;
  legal: readonly ActionBody[];
  onAction: (body: ActionBody) => void;
  apiRef: RefObject<EmotesApi | null>;
  portraits?: { p1: PortraitId; p2: PortraitId } | null;
  hands?: EmoteHands | null;
  globalMute?: boolean;
  /** R7097000: an online match's `connection === "open"`; omitted, a local game's. */
  canSend?: boolean;
  onSend?: (player: PlayerId, emote: EmoteId) => void;
}): ReactElement {
  const emotes = useEmotes({
    engine: null,
    you: props.view.viewer,
    portraits: props.portraits,
    hands: props.hands,
    globalMute: props.globalMute,
    canSend: props.canSend,
  });
  const { apiRef } = props;
  useLayoutEffect(() => {
    apiRef.current = emotes;
  }, [apiRef, emotes]);
  // Wrap `emotes.send` so the test sees the (player, emote) pair while the local echo still runs the real session. The api
  // stays one object while `useEmotes`'s does, as the routes hand it: a board that draws a show only for a new api fails here.
  const { onSend } = props;
  const api = useMemo(
    () => ({
      ...emotes,
      send: (player: PlayerId, emote: EmoteId): boolean => {
        onSend?.(player, emote);
        return emotes.send(player, emote);
      },
    }),
    [emotes, onSend],
  );
  return (
    <Game
      view={props.view}
      legal={props.legal}
      onAction={props.onAction}
      emotes={api}
    />
  );
}

const END_TURN: ActionBody = { type: "endTurn" };

/** Two dealt hands (R1341): p1's is the engine's for "seed-actor". */
const HANDS: EmoteHands = {
  p1: ["greetings", "thanks", "threaten", "laugh", "wahWah", "wave", "thumbsUp", "party"],
  p2: ["wellPlayed", "oops", "thanks", "sob", "clap", "skull", "cool", "gasp"],
};

/** The M5-T1 full board: u1–u5 are your units, u6–u10 the opponent's. */
const BOARD: PlayerView = fullBoardView();
/** An attacker on your board that may hit either hero — the candidates list both heroes legal. */
const FACE_ATTACK: readonly ActionBody[] = [
  { type: "attack", attackerId: "u1", targetId: "hero-p1" },
  { type: "attack", attackerId: "u1", targetId: "hero-p2" },
  END_TURN,
];

beforeAll(async () => {
  await loadSoundTables();
  await loadFlavour();
});

afterEach(() => {
  cleanup();
});

describe("the hero portraits (R641)", () => {
  it.each(PORTRAIT_IDS)(
    "R641 the %s portrait draws its art inside each seat's hero element",
    (portrait) => {
      const api = { current: null as EmotesApi | null };
      render(
        <EmoteGame
          view={BOARD}
          legal={[END_TURN]}
          onAction={vi.fn()}
          apiRef={api}
          portraits={{ p1: portrait, p2: portrait }}
        />,
      );
      for (const side of [testid.hero("you"), testid.hero("opponent")] as const) {
        const hero = screen.getByTestId(side);
        const frame = hero.querySelector<HTMLElement>(".hero-portrait");
        expect(frame, `portrait frame inside ${side}`).not.toBeNull();
        expect(frame).toHaveAttribute("data-portrait", portrait);
        // CardArt's oval is the shape R641 fixes for the first six; a later hero draws its own bust (R10040001).
        const drawn = (DEALT_PORTRAIT_IDS as readonly string[]).includes(portrait) ? ".cf-art--oval" : ".hero-bust";
        expect(frame?.querySelector(drawn)).not.toBeNull();
        expect(hero).toHaveAttribute("data-legal", "false");
      }
    },
  );

  it("R641 the portrait carries the seat's health and armor badges, armor only above zero", () => {
    const api = { current: null as EmotesApi | null };
    // The full board's heroes: yours carries 21/3, the opponent's 30/0 — both badge cases.
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);

    const you = screen.getByTestId("hero-you");
    const health = you.querySelector<HTMLElement>(".hero-health");
    expect(health).not.toBeNull();
    expect(health).toHaveAttribute("data-health", "21");
    expect(health?.textContent).toBe("21");
    const armor = you.querySelector<HTMLElement>(".hero-armor");
    expect(armor).not.toBeNull();
    expect(armor).toHaveAttribute("data-armor", "3");
    expect(armor?.textContent).toBe("3");

    const opponent = screen.getByTestId("hero-opponent");
    expect(opponent.querySelector(".hero-health")?.textContent).toBe("30");
    expect(opponent.querySelector(".hero-armor")).toBeNull();
  });

  it("R641 the badges hang on the oval's lower corners — health right, armor left", () => {
    const css = readFileSync(
      join(dirname(fileURLToPath(import.meta.url)), "../emotes/emotes.css"),
      "utf8",
    );
    expect(css).toMatch(/\.hero-portrait \.hero-health[^{}]*\{[^}]*\bright:/);
    expect(css).toMatch(/\.hero-portrait \.hero-armor[^{}]*\{[^}]*\bleft:/);
    expect(css).toMatch(/\.hero-portrait \.hero-health[^{}]*\{[^}]*\bbottom:/);
    expect(css).toMatch(/\.hero-portrait \.hero-armor[^{}]*\{[^}]*\bbottom:/);
  });
});

describe("your portrait's emote menu (R643)", () => {
  it("R643 R1343 R1449 clicking your portrait opens the menu of your dealt hand on your hero", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} hands={HANDS} />);
    expect(screen.queryByTestId("emote-menu")).toBeNull();

    fireEvent.click(screen.getByTestId("hero-you"));

    // A click hangs the menu off your portrait (R1449); only a hold opens the inspect view.
    const menu = within(screen.getByTestId("hero-you")).getByTestId("emote-menu");
    expect(menu).not.toHaveClass("emote-menu--inline");
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    expect(within(menu).getAllByRole("menuitem")).toHaveLength(EMOTE_HAND_SIZE);
    const arc = menu.querySelector<HTMLElement>(".emote-voice-arc");
    const row = menu.querySelector<HTMLElement>(".emote-emoji-row");
    expect(arc).not.toBeNull();
    expect(row).not.toBeNull();
    expect(within(arc as HTMLElement).getAllByRole("menuitem")).toHaveLength(EMOTE_HAND_VOICE);
    expect(within(row as HTMLElement).getAllByRole("menuitem")).toHaveLength(EMOTE_HAND_SIZE - EMOTE_HAND_VOICE);
    expect(within(arc as HTMLElement).getByRole("menuitem", { name: "Greetings" })).toBeInTheDocument();
    expect(within(row as HTMLElement).getByRole("menuitem", { name: "Party" })).toBeInTheDocument();
    for (const emote of EMOTE_IDS) {
      const held = (HANDS.p1 ?? []).includes(emote);
      expect(within(menu).queryByTestId(`emote-${emote}`) !== null, emote).toBe(held);
    }
  });

  it("R1343 with no hand dealt yet the menu shows the default hand", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    const menu = screen.getByTestId("emote-menu");
    expect(within(menu).getAllByRole("menuitem").map((item) => item.dataset.testid)).toEqual(
      DEFAULT_EMOTE_HAND.map((emote) => `emote-${emote}`),
    );
  });

  it("R643 a picked voice line is sent as the viewer and shows its bubble on your hero", () => {
    const api = { current: null as EmotesApi | null };
    const onSend = vi.fn();
    render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} onSend={onSend} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    fireEvent.click(screen.getByTestId("emote-greetings"));

    expect(onSend).toHaveBeenCalledWith("p1", "greetings");
    // The sender sees their own locally, without waiting for the wire (R643, issue §5).
    const bubble = within(screen.getByTestId("hero-you")).getByTestId("emote-bubble");
    expect(bubble).toHaveClass("emote-bubble");
    expect(bubble.textContent).not.toBe("");
  });

  it("R7097000 the offline online-match menu is disabled and shows no bubble", () => {
    const api = { current: null as EmotesApi | null };
    const onSend = vi.fn();
    const { rerender } = render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} onSend={onSend} canSend={false} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toHaveAttribute("data-offline", "true");
    expect(screen.getByTestId("emote-greetings")).toBeDisabled();

    fireEvent.click(screen.getByTestId("emote-greetings"));
    expect(onSend).not.toHaveBeenCalled();
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
    expect(within(screen.getByTestId("hero-you")).queryByTestId("emote-bubble")).toBeNull();

    // The socket comes back: the open menu lives again and the pick shows as it always did.
    rerender(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} onSend={onSend} canSend />);
    expect(screen.getByTestId("emote-greetings")).toBeEnabled();
    fireEvent.click(screen.getByTestId("emote-greetings"));
    expect(onSend).toHaveBeenCalledWith("p1", "greetings");
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-bubble")).toBeInTheDocument();
  });

  it("R643 a picked emoji pops its sticker out of the portrait and sends", () => {
    const api = { current: null as EmotesApi | null };
    const onSend = vi.fn();
    render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} onSend={onSend} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    fireEvent.click(screen.getByTestId("emote-laugh"));

    expect(onSend).toHaveBeenCalledWith("p1", "laugh");
    const sticker = within(screen.getByTestId("hero-you")).getByTestId("emote-bubble");
    expect(sticker).toHaveClass("emote-sticker");
    expect(sticker).toHaveAttribute("data-emoji", "laugh");
  });

  /**
   * SPEC §10.10 / issue §2: the menu "closes on a pick". The item's click is stopped inside
   * `[data-emote-menu]` (ui.tsx), or the hero's own onClick would reopen the just-closed menu.
   */
  it("R643 the emote menu closes on a pick", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    fireEvent.click(screen.getByTestId("emote-greetings"));
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("the menu closes on Escape", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("the menu closes on a press outside it", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R1449 a second click on the portrait closes the menu the first one opened", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    const open = screen.getByRole("button", { name: /^Emotes for Mr\. Vanilla, your hero/ });
    fireEvent.pointerDown(open, { pointerType: "mouse", button: 0 });
    fireEvent.pointerUp(open, { pointerType: "mouse", button: 0 });
    fireEvent.click(open);
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    // The press on the portrait is not an outside press: the click toggles the menu shut, rather
    // than the press closing it and the click opening it again.
    fireEvent.pointerDown(open, { pointerType: "mouse", button: 0 });
    fireEvent.pointerUp(open, { pointerType: "mouse", button: 0 });
    fireEvent.click(open);
    expect(screen.queryByTestId("emote-menu")).toBeNull();

    fireEvent.click(screen.getByTestId("hero-opponent"));
    expect(within(screen.getByTestId("hero-opponent")).getByTestId("emote-mute-menu")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("hero-opponent"));
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
  });

  it("R643 selecting an attacker shuts an open menu — targeting wins", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={FACE_ATTACK} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("card-u1"));

    // "…or the start of any drag or targeting" (issue §2): the open menu is gone at once.
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    expect(api.current).not.toBeNull();
  });

  it("R643 starting a card play shuts an open menu and makes the portrait click inert", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    const view = baseView({
      you: {
        ...emptySide("p1"),
        hand: [card({ instanceId: "c1", defId: "core-002" })],
      },
    });
    // Two plays of c1 that differ only in the zone: the click starts a build (a zone prompt), which
    // is targeting, so the menu must close and the portrait stay inert.
    const legal: ActionBody[] = [
      { type: "play", instanceId: "c1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "c1", zone: { row: "units", lane: 2 } },
      END_TURN,
    ];
    render(<EmoteGame view={view} legal={legal} onAction={onAction} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("hand-card-c1"));
    expect(screen.queryByTestId("emote-menu")).toBeNull();

    // With a pick outstanding, the portrait click belongs to targeting, not to the menu
    // (Game.tsx's `onPortrait` returns while `interaction !== IDLE`).
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R643 the end of the match closes an open menu", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    const { rerender } = render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={onAction} apiRef={api} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    const over: PlayerView = { ...BOARD, result: { winner: "p1", reason: "hero-death" } };
    rerender(<EmoteGame view={over} legal={[]} onAction={onAction} apiRef={api} />);

    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R643 a hotseat seat change closes the previous seat's open menu", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    const p2View = baseView({
      viewer: "p2",
      active: "p2",
      you: { ...emptySide("p2"), hand: [card({ defId: "core-001" })] },
      opponent: emptySide("p1", { hand: { count: 4 } }),
    });
    const { rerender } = render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={onAction} apiRef={api} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    // The device handed to p2: p1's open menu is another seat's now and must be gone.
    rerender(<EmoteGame view={p2View} legal={[END_TURN]} onAction={onAction} apiRef={api} />);
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
  });

  it("R1343 in hotseat each seat's menu offers that seat's own hand", () => {
    const api = { current: null as EmotesApi | null };
    const onSend = vi.fn();
    const p2View = baseView({
      viewer: "p2",
      active: "p2",
      you: { ...emptySide("p2"), hand: [card({ defId: "core-001" })] },
      opponent: emptySide("p1", { hand: { count: 4 } }),
    });
    const { rerender } = render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} hands={HANDS} onSend={onSend} />,
    );
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-party")).toBeInTheDocument();
    expect(screen.queryByTestId("emote-skull")).toBeNull();

    rerender(<EmoteGame view={p2View} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} hands={HANDS} onSend={onSend} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.queryByTestId("emote-party")).toBeNull();
    fireEvent.click(screen.getByTestId("emote-skull"));
    expect(onSend).toHaveBeenCalledWith("p2", "skull");
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-bubble")).toHaveAttribute("data-emoji", "skull");
  });
});

describe("targeting wins over the menus (R643)", () => {
  it("R643 a legal hero takes the click as a target — the menu never opens", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    render(<EmoteGame view={BOARD} legal={FACE_ATTACK} onAction={onAction} apiRef={api} />);
    fireEvent.click(screen.getByTestId("card-u1"));

    const you = screen.getByTestId("hero-you");
    expect(you).toHaveAttribute("data-legal", "true");
    fireEvent.click(you);
    expect(onAction).toHaveBeenCalledWith({
      type: "attack",
      attackerId: "u1",
      targetId: "hero-p1",
    });
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R643 the opponent's legal hero fires the attack, not the mute menu", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    render(<EmoteGame view={BOARD} legal={FACE_ATTACK} onAction={onAction} apiRef={api} />);
    fireEvent.click(screen.getByTestId("card-u1"));

    const opponent = screen.getByTestId("hero-opponent");
    expect(opponent).toHaveAttribute("data-legal", "true");
    fireEvent.click(opponent);
    expect(onAction).toHaveBeenCalledWith({
      type: "attack",
      attackerId: "u1",
      targetId: "hero-p2",
    });
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R643 a hero click while an attacker's targets are lit still wins over the menu", () => {
    const api = { current: null as EmotesApi | null };
    const onAction = vi.fn();
    render(<EmoteGame view={BOARD} legal={FACE_ATTACK} onAction={onAction} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-you"));
    fireEvent.click(screen.getByTestId("card-u1"));
    fireEvent.click(screen.getByTestId("hero-opponent"));
    expect(onAction).toHaveBeenCalledWith({
      type: "attack",
      attackerId: "u1",
      targetId: "hero-p2",
    });
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
  });
});

describe("an emote with nothing else on the board changing (#8852)", () => {
  it.each(["p1", "p2"] as const)("R643 %s's bubble shows as it comes and leaves when its hold ends", (player) => {
    vi.useFakeTimers();
    try {
      const api = { current: null as EmotesApi | null };
      render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
      const hero = screen.getByTestId(testid.hero(player === "p1" ? "you" : "opponent"));
      expect(hero.querySelector(".emote-bubble")).toBeNull();
      act(() => {
        expect(api.current?.receive(player, "greetings")).toBe(true);
      });
      expect(hero.querySelector(".emote-bubble")).not.toBeNull();
      const show = api.current?.visible(player) ?? null;
      if (show === null) throw new Error("the session shows the emote");
      act(() => {
        vi.advanceTimersByTime(show.until - Date.now() + 1);
      });
      expect(hero.querySelector(".emote-bubble")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("the opponent's mute (R643)", () => {
  it("R643 the opponent's portrait opens a one-item Mute emotes menu, never the picker", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);

    fireEvent.click(screen.getByTestId("hero-opponent"));

    const menu = within(screen.getByTestId("hero-opponent")).getByTestId("emote-mute-menu");
    expect(within(menu).getAllByRole("menuitem")).toHaveLength(1);
    expect(within(menu).getByTestId("emote-mute").textContent).toContain("Mute emotes");
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R643 muting the opponent hides their emotes for the rest of the match", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    act(() => {
      expect(api.current?.receive("p2", "greetings")).toBe(true);
    });
    expect(
      within(screen.getByTestId("hero-opponent")).getByTestId("emote-bubble"),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("hero-opponent"));
    fireEvent.click(screen.getByTestId("emote-mute"));

    expect(api.current?.muted("p2")).toBe(true);
    expect(
      screen.getByTestId("hero-opponent").querySelector('[data-testid="emote-bubble"]'),
    ).toBeNull();
    act(() => {
      expect(api.current?.receive("p2", "laugh")).toBe(false);
    });
    expect(
      screen.getByTestId("hero-opponent").querySelector('[data-testid="emote-bubble"]'),
    ).toBeNull();
    expect(api.current?.muted("p1")).toBe(false);
  });

  /** Same bubbling guard as the picker's pick: `onPortrait` never reopens the just-closed mute menu. */
  it("R643 the mute menu closes once the mute is set — and shows it as done next time", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    fireEvent.click(screen.getByTestId("hero-opponent"));
    fireEvent.click(screen.getByTestId("emote-mute"));
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
    // Re-opened, the same slot reads "Emotes muted", disabled — the menu is the state.
    fireEvent.click(screen.getByTestId("hero-opponent"));
    const item = screen.getByTestId("emote-mute");
    expect(item.textContent).toContain("Emotes muted");
    expect(item).toBeDisabled();
  });

  it("R643 a muted opponent's menu item shows it is done", () => {
    const api = { current: null as EmotesApi | null };
    render(<EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} />);
    act(() => {
      api.current?.mute("p2");
    });
    fireEvent.click(screen.getByTestId("hero-opponent"));
    const item = screen.getByTestId("emote-mute");
    expect(item.textContent).toContain("Emotes muted");
    expect(item).toBeDisabled();
  });

  it("R643 the device's Mute opponent emotes setting mutes the other seat on its own", () => {
    const api = { current: null as EmotesApi | null };
    render(
      <EmoteGame view={BOARD} legal={[END_TURN]} onAction={vi.fn()} apiRef={api} globalMute />,
    );
    // Every player that isn't `you` (useEmotes reads the setting live) is muted for the match.
    expect(api.current?.muted("p2")).toBe(true);
    expect(api.current?.muted("p1")).toBe(false);
    act(() => {
      expect(api.current?.receive("p2", "oops")).toBe(false);
    });
    expect(
      screen.getByTestId("hero-opponent").querySelector('[data-testid="emote-bubble"]'),
    ).toBeNull();
  });
});

/** Both seats' portraits are told apart by their words, so the view's text can be checked. */
const PORTRAITS_VG = { p1: "vanilla", p2: "gary" } as const;

/** The two attacks that leave a selected attacker with units to hit and no hero to hit. */
const UNIT_ATTACKS: readonly ActionBody[] = [
  { type: "attack", attackerId: "u1", targetId: "u6" },
  { type: "attack", attackerId: "u1", targetId: "u7" },
  END_TURN,
];

function renderVG(options: { legal?: readonly ActionBody[]; onAction?: () => void; onSend?: () => void } = {}) {
  const api = { current: null as EmotesApi | null };
  const utils = render(
    <EmoteGame
      view={BOARD}
      legal={options.legal ?? [END_TURN]}
      onAction={options.onAction ?? vi.fn()}
      apiRef={api}
      portraits={PORTRAITS_VG}
      onSend={options.onSend}
    />,
  );
  return { api, ...utils };
}

/** The portrait's open button on `side`, named for the hero it opens (R1449). */
function portraitButton(side: "you" | "opponent"): HTMLElement {
  const button = screen.getByTestId(testid.hero(side)).querySelector<HTMLElement>("button.hero-portrait-open");
  if (button === null) throw new Error(`no portrait button on ${side}`);
  return button;
}

/** Opens `side`'s inspect view the quickest way a test can: a right-click on its portrait (R1449). */
function inspectHero(side: "you" | "opponent"): void {
  fireEvent.contextMenu(portraitButton(side));
}

/** The hero's `.hero-portrait` frame, which carries `data-reacting` while the oval reacts. */
function frameOf(side: "you" | "opponent"): HTMLElement {
  const frame = screen.getByTestId(testid.hero(side)).querySelector<HTMLElement>(".hero-portrait");
  if (frame === null) throw new Error(`no portrait frame on ${side}`);
  return frame;
}

describe("MN02 the hero's inspect view (R1330)", () => {
  it("R1330 your portrait's view shows the portrait large, its name, title, flavour line, health and Armor", () => {
    renderVG();
    expect(screen.queryByTestId("hero-inspect")).toBeNull();

    inspectHero("you");

    const view = screen.getByRole("dialog", { name: "Mr. Vanilla" });
    expect(view).toBe(screen.getByTestId("hero-inspect"));
    expect(view).toHaveAttribute("aria-modal", "true");
    expect(view).toHaveAttribute("data-side", "you");
    expect(view.querySelector('.hero-inspect-portrait .portrait-art[data-portrait-art="vanilla"]')).not.toBeNull();
    expect(within(view).getByTestId("hero-inspect-name")).toHaveTextContent("Mr. Vanilla");
    expect(within(view).getByTestId("hero-inspect-title")).toHaveTextContent("Flat, polite, unbothered");
    expect(within(view).getByTestId("hero-inspect-flavour")).toHaveTextContent("No tricks, no text, no regrets.");
    expect(within(view).getByTestId("hero-inspect-health")).toHaveAttribute("data-health", "21");
    expect(within(view).getByTestId("hero-inspect-health")).toHaveTextContent("21");
    expect(within(view).getByTestId("hero-inspect-armor")).toHaveAttribute("data-armor", "3");
    expect(within(view).getByTestId("hero-inspect-armor")).toHaveTextContent("3");
    // The view sits in a portal over a scrim, not inside the 44px hero.
    expect(screen.getByTestId("hero-you").contains(view)).toBe(false);
    expect(screen.getByTestId("hero-inspect-scrim")).toBeInTheDocument();
  });

  it("R1330 the opponent's view shows their portrait's words, health 30 and Armor 0", () => {
    renderVG();

    inspectHero("opponent");

    const view = screen.getByTestId("hero-inspect");
    expect(view).toHaveAttribute("data-side", "opponent");
    expect(view.querySelector('.portrait-art[data-portrait-art="gary"]')).not.toBeNull();
    expect(within(view).getByTestId("hero-inspect-name")).toHaveTextContent("Gary the Gambler");
    expect(within(view).getByTestId("hero-inspect-title")).toHaveTextContent(PORTRAITS.gary.flavour);
    const flavour = flavourFor(portraitDefs().gary.defId)?.flavour;
    expect(flavour).toBeDefined();
    expect(within(view).getByTestId("hero-inspect-flavour")).toHaveTextContent(flavour as string);
    expect(within(view).getByTestId("hero-inspect-health")).toHaveAttribute("data-health", "30");
    expect(within(view).getByTestId("hero-inspect-armor")).toHaveAttribute("data-armor", "0");
    expect(within(view).getByTestId("hero-inspect-armor")).toHaveTextContent("0");
    expect(within(view).getByTestId("emote-mute-menu")).toBeInTheDocument();
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R1330 your view holds the emote menu: a pick sends, shows the bubble on your hero and closes the view", () => {
    const onSend = vi.fn();
    renderVG({ onSend });
    inspectHero("you");
    const view = screen.getByTestId("hero-inspect");
    const menu = within(view).getByTestId("emote-menu");
    expect(menu).toHaveClass("emote-menu--inline");
    expect(within(menu).getAllByRole("menuitem")).toHaveLength(EMOTE_HAND_SIZE);

    fireEvent.click(within(menu).getByTestId("emote-greetings"));

    expect(onSend).toHaveBeenCalledWith("p1", "greetings");
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-bubble")).toHaveClass("emote-bubble");
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    // The click that picked did not reach the hero and reopen the view.
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R1330 their view holds Mute emotes: muting mutes them and closes the view", () => {
    const { api } = renderVG();
    inspectHero("opponent");
    const menu = within(screen.getByTestId("hero-inspect")).getByTestId("emote-mute-menu");
    expect(menu).toHaveClass("emote-menu--inline");

    fireEvent.click(within(menu).getByTestId("emote-mute"));

    expect(api.current?.muted("p2")).toBe(true);
    expect(api.current?.muted("p1")).toBe(false);
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
  });

  it("R1330 Close and Escape close the view, and a press inside it does not", () => {
    renderVG();
    inspectHero("you");
    expect(screen.getByTestId("hero-inspect-close")).toHaveFocus();

    const name = screen.getByTestId("hero-inspect-name");
    fireEvent.pointerDown(name);
    fireEvent.click(name);
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("hero-inspect-close"));
    expect(screen.queryByTestId("hero-inspect")).toBeNull();

    inspectHero("opponent");
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("hero-inspect")).toBeNull();

    inspectHero("you");
    const scrim = screen.getByTestId("hero-inspect-scrim");
    fireEvent.pointerDown(scrim);
    fireEvent.click(scrim);
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R3221000 the hero's view closes by the shared ✕ at its top right, named Close", () => {
    renderVG();
    inspectHero("you");
    const close = screen.getByTestId("hero-inspect-close");
    expect(close).toHaveClass("dialog__close");
    expect(close).toHaveAccessibleName("Close");
    expect(close.querySelector(".icon--close")).not.toBeNull();
    expect(close).toHaveFocus();
    // Last in the view, so Tab ends on it.
    expect(screen.getByTestId("hero-inspect").lastElementChild).toBe(close);

    fireEvent.click(close);
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
  });

  it("R1330 targeting wins: a legal hero's click is the attack, on either side, and no view opens", () => {
    for (const [hero, targetId] of [
      ["hero-you", "hero-p1"],
      ["hero-opponent", "hero-p2"],
    ] as const) {
      const onAction = vi.fn();
      const { unmount } = renderVG({ legal: FACE_ATTACK, onAction });
      fireEvent.click(screen.getByTestId("card-u1"));
      const target = screen.getByTestId(hero);
      expect(target).toHaveAttribute("data-legal", "true");

      fireEvent.click(target);

      expect(onAction).toHaveBeenCalledWith({ type: "attack", attackerId: "u1", targetId });
      expect(screen.queryByTestId("hero-inspect")).toBeNull();
      expect(screen.queryByTestId("emote-menu")).toBeNull();
      expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
      unmount();
    }
  });

  it("R1330 R1449 with a card selected neither a click nor a right-click on a portrait opens anything", () => {
    const onAction = vi.fn();
    renderVG({ legal: UNIT_ATTACKS, onAction });
    fireEvent.click(screen.getByTestId("card-u1"));
    expect(screen.getByTestId("hero-you")).toHaveAttribute("data-legal", "false");

    fireEvent.click(screen.getByTestId("hero-you"));
    fireEvent.click(screen.getByTestId("hero-opponent"));
    expect(screen.getByTestId("card-u1")).toHaveAttribute("data-selected", "true");
    // A right-click while a card is selected is the board's cancel (the drag layer's), not a hold.
    inspectHero("opponent");

    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
    expect(screen.getByTestId("card-u1")).not.toHaveAttribute("data-selected");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R1330 a hero that is a target is the one tab stop, and its button is not", () => {
    renderVG({ legal: FACE_ATTACK });
    fireEvent.click(screen.getByTestId("card-u1"));
    const hero = screen.getByTestId("hero-you");
    expect(hero).toHaveAttribute("tabindex", "0");
    expect(portraitButton("you")).toHaveAttribute("tabindex", "-1");
    // The hero's own Enter is still the target pick.
    expect(fireEvent.keyDown(hero, { key: "Enter" })).toBe(false);
  });
});

describe("R1449 a click opens the portrait's menu, a hold its inspect view", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  for (const pointerType of ["mouse", "touch"] as const) {
    it(`R1449 a ${pointerType} held on your portrait opens the view, and the lift's click neither closes it nor opens the menu`, () => {
      vi.useFakeTimers();
      renderVG();
      const open = portraitButton("you");

      fireEvent.pointerDown(open, { pointerType, button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS - 1);
      });
      expect(screen.queryByTestId("hero-inspect")).toBeNull();
      act(() => {
        vi.advanceTimersByTime(2);
      });
      const view = screen.getByTestId("hero-inspect");
      expect(within(view).getByTestId("emote-menu")).toHaveClass("emote-menu--inline");

      // The lift's click lands on the button (swallowed) or on the scrim now over it (ignored this
      // soon): the view stays, and no second menu hangs off the portrait.
      fireEvent.pointerUp(open, { pointerType, button: 0, clientX: 10, clientY: 10 });
      fireEvent.click(open, { detail: 1 });
      fireEvent.click(screen.getByTestId("hero-inspect-scrim"), { detail: 1 });
      expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
      expect(screen.getAllByTestId("emote-menu")).toHaveLength(1);
      expect(within(screen.getByTestId("hero-you")).queryByTestId("emote-menu")).toBeNull();
    });

    it(`R1449 a ${pointerType} that lets go before the hold is a click: the menu on the portrait, no view`, () => {
      vi.useFakeTimers();
      renderVG();
      const open = portraitButton("you");
      fireEvent.pointerDown(open, { pointerType, button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS / 2);
      });
      fireEvent.pointerUp(open, { pointerType, button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS);
      });
      expect(screen.queryByTestId("hero-inspect")).toBeNull();

      fireEvent.click(open);

      expect(within(screen.getByTestId("hero-you")).getByTestId("emote-menu")).toBeInTheDocument();
      expect(screen.queryByTestId("hero-inspect")).toBeNull();
    });
  }

  it("R1449 a hold on the opponent's portrait opens their view, with the mute item in it", () => {
    vi.useFakeTimers();
    renderVG();
    fireEvent.pointerDown(portraitButton("opponent"), { pointerType: "mouse", button: 0, clientX: 5, clientY: 5 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    const view = screen.getByTestId("hero-inspect");
    expect(view).toHaveAttribute("data-side", "opponent");
    expect(within(view).getByTestId("emote-mute-menu")).toHaveClass("emote-menu--inline");
    expect(within(screen.getByTestId("hero-opponent")).queryByTestId("emote-mute-menu")).toBeNull();
  });

  it("R1449 a hold on a portrait whose menu is open turns the menu into the view", () => {
    vi.useFakeTimers();
    renderVG();
    const open = portraitButton("you");
    fireEvent.click(open);
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-menu")).toBeInTheDocument();

    fireEvent.pointerDown(open, { pointerType: "mouse", button: 0, clientX: 10, clientY: 10 });
    // The press on the portrait is not an outside press: the menu waits for the hold.
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-menu")).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });

    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    expect(screen.getAllByTestId("emote-menu")).toHaveLength(1);
    expect(within(screen.getByTestId("hero-you")).queryByTestId("emote-menu")).toBeNull();
  });

  it("R1449 a mouse that drags off the portrait before the hold opens nothing, and a right button holds nothing", () => {
    vi.useFakeTimers();
    renderVG();
    const open = portraitButton("you");
    fireEvent.pointerDown(open, { pointerType: "mouse", button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(open, { pointerType: "mouse", clientX: 10 + LONG_PRESS_SLOP_PX + 5, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
    });
    expect(screen.queryByTestId("hero-inspect")).toBeNull();

    fireEvent.pointerDown(open, { pointerType: "mouse", button: 2, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
    });
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
  });

  it("R1449 a hold on a hero that is a target opens nothing: the hold is the player aiming", () => {
    vi.useFakeTimers();
    renderVG({ legal: FACE_ATTACK });
    fireEvent.click(screen.getByTestId("card-u1"));
    expect(screen.getByTestId("hero-opponent")).toHaveAttribute("data-legal", "true");
    fireEvent.pointerDown(portraitButton("opponent"), { pointerType: "mouse", button: 0, clientX: 5, clientY: 5 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
    });
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
  });

  it("R1449 the keyboard reaches both: Enter is the click's menu, Shift+F10 and the context-menu key the view, focus on Close and back on Escape", () => {
    renderVG({ legal: FACE_ATTACK });
    const open = screen.getByRole("button", { name: /^Emotes for Mr\. Vanilla, your hero; hold, or Shift\+F10, to inspect$/ });
    expect(open).toHaveAttribute("aria-haspopup", "menu");
    expect(open).toHaveAttribute("aria-expanded", "false");
    expect(open).not.toHaveAttribute("data-testid");
    expect(screen.getByRole("button", { name: /^Mute emotes for Gary the Gambler, the opponent's hero/ })).toBe(
      portraitButton("opponent"),
    );
    // The button is the hero's one tab stop while it is not a target.
    expect(open).not.toHaveAttribute("tabindex");
    // The hero's own key handler leaves a key on the button to the button, so Enter and Space
    // reach their native click.
    expect(fireEvent.keyDown(open, { key: "Enter" })).toBe(true);
    expect(fireEvent.keyDown(open, { key: " " })).toBe(true);

    open.focus();
    fireEvent.click(open);
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-menu")).toBeInTheDocument();
    expect(open).toHaveAttribute("aria-expanded", "true");
    expect(screen.queryByTestId("hero-inspect")).toBeNull();

    expect(fireEvent.keyDown(open, { key: "F10", shiftKey: true })).toBe(false);
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    expect(open).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByTestId("hero-inspect-close")).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    expect(open).toHaveFocus();
    expect(open).toHaveAttribute("aria-expanded", "false");

    expect(fireEvent.keyDown(open, { key: "F10" })).toBe(true);
    expect(screen.queryByTestId("hero-inspect")).toBeNull();
    fireEvent.keyDown(open, { key: "ContextMenu" });
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
  });

  it("R1449 a right-click on the portrait opens the view and keeps the browser's menu shut", () => {
    renderVG();
    expect(fireEvent.contextMenu(portraitButton("you"))).toBe(false);
    expect(screen.getByTestId("hero-inspect")).toHaveAttribute("data-side", "you");
    expect(within(screen.getByTestId("hero-inspect")).getByTestId("emote-menu")).toBeInTheDocument();
  });
});

describe("MN02 the portrait's reaction (R1331)", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    window.localStorage.clear();
    __resetSettingsForTests();
  });

  it("R1331 R1449 opening the menu makes the portrait react, and the reaction ends after PORTRAIT_REACT_MS", () => {
    vi.useFakeTimers();
    renderVG();
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");

    fireEvent.click(screen.getByTestId("hero-you"));

    expect(frameOf("you")).toHaveAttribute("data-reacting", "true");
    expect(frameOf("you").querySelector(".hero-portrait-glint")).not.toBeNull();
    expect(frameOf("opponent")).not.toHaveAttribute("data-reacting");
    act(() => {
      vi.advanceTimersByTime(PORTRAIT_REACT_MS - 1);
    });
    expect(frameOf("you")).toHaveAttribute("data-reacting", "true");
    act(() => {
      vi.advanceTimersByTime(2);
    });
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
    expect(frameOf("you").querySelector(".hero-portrait-glint")).toBeNull();
    // The menu stays up after the reaction; turning it into the view does not react again, and
    // neither does closing the view.
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
    inspectHero("you");
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
    fireEvent.click(screen.getByTestId("hero-inspect-close"));
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
  });

  it("R1331 R1449 opening the view straight from a hold makes the portrait react", () => {
    vi.useFakeTimers();
    renderVG();
    fireEvent.pointerDown(portraitButton("opponent"), { pointerType: "touch", button: 0, clientX: 5, clientY: 5 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    expect(frameOf("opponent")).toHaveAttribute("data-reacting", "true");
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
  });

  it("R1331 under the panel's Reduce motion the menu and the view open and the portrait does not react", () => {
    vi.useFakeTimers();
    writeSettings({ reduceMotion: true });
    renderVG();

    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
    fireEvent.keyDown(window, { key: "Escape" });
    inspectHero("you");

    expect(screen.getByTestId("hero-inspect")).toBeInTheDocument();
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
    expect(frameOf("you").querySelector(".hero-portrait-glint")).toBeNull();
    act(() => {
      vi.advanceTimersByTime(PORTRAIT_REACT_MS * 2);
    });
    expect(frameOf("you")).not.toHaveAttribute("data-reacting");
  });

  it("R1331 the OS's reduced-motion preference stills it too", () => {
    vi.useFakeTimers();
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query: string) =>
        ({
          media: query,
          matches: query === REDUCED_MOTION_QUERY,
          onchange: null,
          addListener: () => {},
          removeListener: () => {},
          addEventListener: () => {},
          removeEventListener: () => {},
          dispatchEvent: () => false,
        }) as unknown as MediaQueryList,
    );
    renderVG();

    fireEvent.click(screen.getByTestId("hero-opponent"));

    expect(screen.getByTestId("emote-mute-menu")).toBeInTheDocument();
    expect(frameOf("opponent")).not.toHaveAttribute("data-reacting");
    expect(frameOf("opponent").querySelector(".hero-portrait-glint")).toBeNull();
  });
});
