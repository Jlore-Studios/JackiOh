// R765: the one banner the menus show while the player has a game to go back to (GameBanner.tsx),
// and the "Match found!" notice a pairing shows on any screen; R3729001: that notice names the opponent and their rank.

import { cleanup, fireEvent, render, screen, within, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DISCONNECT_GRACE_SECONDS } from "@jackioh/server-config";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { setReducedMotion } from "../test/setup.ts";
import { MATCH_FOUND_STATUS, useLiveGame } from "../net/liveGame.ts";
import { __resetWalletForTests } from "../economy/wallet.ts";
import JlorePill, { jlorePillTestid } from "../economy/JlorePill.tsx";
import { ABANDON_REFUSED_REASON, ABANDON_TIMEOUT_REASON, type AbandonableGame } from "../net/abandon.ts";
import type { Account } from "../net/gate.ts";
import { navigate, paths } from "../net/navigate.ts";
import { settle } from "../test/settle.ts";
import { refusal, signIn, stubServer, type Reply } from "../test/stubServer.ts";
import type { MeResponse } from "../net/api.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { GameBanner, LiveGameBanner, OpponentLine, QueueFound, gameBannerTestid } from "./GameBanner.tsx";

vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

afterEach(() => {
  cleanup();
  vi.mocked(navigate).mockReset();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

describe("R765 the menus' game banner", () => {
  it("R765 is a notice named by its title, with its line and one way back: a button, or a link", () => {
    const onPress = vi.fn();
    render(
      <GameBanner
        testId="banner"
        title="Game in progress"
        action={{ label: "Resume", testId: "banner-go", onPress }}
        data={{ difficulty: "hard" }}
      >
        Your Hard game is saved.
      </GameBanner>,
    );
    const banner = screen.getByRole("region", { name: "Game in progress" });
    expect(banner).toHaveAttribute("data-testid", "banner");
    expect(banner).toHaveClass("notice");
    expect(banner).toHaveAttribute("data-difficulty", "hard");
    expect(banner).toHaveTextContent("Your Hard game is saved.");
    const go = screen.getByTestId("banner-go");
    expect(go.tagName).toBe("BUTTON");
    fireEvent.click(go);
    expect(onPress).toHaveBeenCalledTimes(1);
  });

  it("R765 the live banner names a match, its grace and Rejoin, a real link to the board that moves in place", () => {
    render(<LiveGameBanner game={{ kind: "match", id: "m-1", path: paths.match("m-1") }} />);
    const banner = screen.getByTestId(gameBannerTestid.live);
    expect(banner).toHaveAttribute("data-kind", "match");
    expect(banner).toHaveTextContent("You're in a game");
    expect(banner).toHaveTextContent(`${String(DISCONNECT_GRACE_SECONDS)} seconds`);
    const rejoin = screen.getByTestId(gameBannerTestid.rejoin);
    expect(rejoin.tagName).toBe("A");
    expect(rejoin).toHaveAttribute("href", "/match/m-1");
    expect(rejoin).toHaveTextContent("Rejoin");
    fireEvent.click(rejoin);
    expect(navigate).toHaveBeenCalledWith("/match/m-1");
  });

  it("R765 between the games of a series it names the series and rejoins it on the series screen", () => {
    render(<LiveGameBanner game={{ kind: "series", id: "s-1", path: paths.series("s-1") }} />);
    expect(screen.getByTestId(gameBannerTestid.live)).toHaveAttribute("data-kind", "series");
    expect(screen.getByTestId(gameBannerTestid.live)).toHaveTextContent("Conquest series");
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", "/series/s-1");
  });

  it("R1566000 a live co-op game names the co-op game and the grace, and Rejoin links /duos/<id>", () => {
    render(<LiveGameBanner game={{ kind: "duos", id: "d-1", path: paths.duos("d-1") }} />);
    const banner = screen.getByTestId(gameBannerTestid.live);
    expect(banner).toHaveAttribute("data-kind", "duos");
    expect(banner).toHaveTextContent("You're in a co-op game");
    expect(banner).toHaveTextContent(`${String(DISCONNECT_GRACE_SECONDS)} seconds`);
    const rejoin = screen.getByTestId(gameBannerTestid.rejoin);
    expect(rejoin.tagName).toBe("A");
    expect(rejoin).toHaveAttribute("href", "/duos/d-1");
    fireEvent.click(rejoin);
    expect(navigate).toHaveBeenCalledWith("/duos/d-1");
  });

  it("R765 no live game, no banner; no pairing, no notice", () => {
    const { container } = render(
      <>
        <LiveGameBanner game={null} />
        <QueueFound game={null} />
      </>,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("R765 a pairing is announced in /play's own words, as a status", () => {
    render(<QueueFound game={{ kind: "match", id: "m-2", path: paths.match("m-2") }} />);
    const found = screen.getByTestId(gameBannerTestid.queueFound);
    expect(found).toHaveAttribute("role", "status");
    expect(found).toHaveTextContent(MATCH_FOUND_STATUS);
  });

  it("R6371000 a pairing queued in a format wears its badge; All sets and a Random pick (drawn on the board) wear none", () => {
    const game = { kind: "match", id: "m-2", path: paths.match("m-2") } as const;
    const { rerender } = render(<QueueFound game={{ ...game, format: "classic" }} />);
    expect(screen.getByTestId(gameBannerTestid.queueFoundFormat)).toHaveTextContent("Classic");
    rerender(<QueueFound game={{ ...game, format: "random" }} />);
    expect(screen.queryByTestId(gameBannerTestid.queueFoundFormat)).toBeNull();
    rerender(<QueueFound game={game} />);
    expect(screen.queryByTestId(gameBannerTestid.queueFoundFormat)).toBeNull();
  });

  it("R765 the testids are the strings e2e/support/testids.ts mirrors", () => {
    expect(gameBannerTestid).toEqual({
      practice: "practice-resume-banner",
      practiceResume: "practice-resume",
      live: "live-game-banner",
      rejoin: "live-game-rejoin",
      abandon: "live-game-abandon",
      abandonDialog: "live-game-abandon-dialog",
      abandonConfirm: "live-game-abandon-confirm",
      abandonCancel: "live-game-abandon-cancel",
      abandonFailed: "live-game-abandon-failed",
      bot: "bot-game-banner",
      queueFound: "queue-found",
      queueFoundOpponent: "queue-found-opponent",
      queueFoundFormat: "queue-found-format",
    });
  });
});

describe("R8982000 the player's bot is in a game", () => {
  it("R8982000 the bot line has the bot's name and no button or link", async () => {
    const notice = (): HTMLElement => screen.getByTestId(gameBannerTestid.bot);
    const { unmount } = render(<LiveGameBanner game={{ kind: "bot", name: "runner" }} />);
    expect(notice()).toHaveTextContent(/^Your bot runner is playing online\. You can queue when its game ends\.$/u);
    expect(notice().querySelector("a, button")).toBeNull();
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    unmount();
    try {
      await setLocale("zh-CN");
      render(<LiveGameBanner game={{ kind: "bot", name: "runner" }} />);
      expect(notice()).toHaveTextContent(/机器人runner正在进行在线对局/u);
    } finally {
      resetLocaleForTests();
    }
  });
});

describe("R5381000 Abandon beside Rejoin", () => {
  const MATCH = { kind: "match", id: "m-1", path: paths.match("m-1") } as const;
  const SERIES = { kind: "series", id: "s-1", path: paths.series("s-1") } as const;

  it("R5381000 a match's and a series' banner offer Abandon before Rejoin; a co-op game's keeps Rejoin alone", () => {
    const { rerender } = render(<LiveGameBanner game={MATCH} abandon={vi.fn()} />);
    const abandon = screen.getByTestId(gameBannerTestid.abandon);
    expect(abandon.tagName).toBe("BUTTON");
    expect(abandon).toHaveTextContent("Abandon");
    expect(abandon.compareDocumentPosition(screen.getByTestId(gameBannerTestid.rejoin)) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    rerender(<LiveGameBanner game={SERIES} abandon={vi.fn()} />);
    expect(screen.getByTestId(gameBannerTestid.abandon)).toBeInTheDocument();
    rerender(<LiveGameBanner game={{ kind: "duos", id: "d-1", path: paths.duos("d-1") }} abandon={vi.fn()} />);
    expect(screen.queryByTestId(gameBannerTestid.abandon)).toBeNull();
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toBeInTheDocument();
  });

  it("R5381000 Abandon asks first, Stay is the default, and Stay sends nothing and gives Abandon the focus back", () => {
    const abandon = vi.fn(() => Promise.resolve());
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    // A press focuses the button it presses, as a browser's click or a keyboard's Enter does.
    screen.getByTestId(gameBannerTestid.abandon).focus();
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    const dialog = screen.getByTestId(gameBannerTestid.abandonDialog);
    expect(dialog).toHaveTextContent("Abandon this game?");
    expect(dialog).toHaveTextContent("You concede it, and your opponent wins.");
    expect(screen.getByTestId(gameBannerTestid.abandonCancel)).toHaveFocus();
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonCancel));
    expect(screen.queryByTestId(gameBannerTestid.abandonDialog)).toBeNull();
    expect(screen.getByTestId(gameBannerTestid.abandon)).toHaveFocus();
    expect(abandon).not.toHaveBeenCalled();
  });

  it("R5381000 confirmed, it gives the game up, waits for the server, and the banner goes", async () => {
    let finish: () => void = () => undefined;
    const abandon = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          finish = () => {
            resolve();
          };
        }),
    );
    render(<LiveGameBanner game={SERIES} abandon={abandon} />);
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    expect(screen.getByTestId(gameBannerTestid.abandonDialog)).toHaveTextContent("Abandon this series?");
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
    expect(abandon).toHaveBeenCalledWith(SERIES);
    const waiting = screen.getByTestId(gameBannerTestid.abandon);
    expect(waiting).toBeDisabled();
    expect(waiting).toHaveAttribute("aria-busy", "true");
    expect(waiting).toHaveTextContent("Abandoning…");
    finish();
    await waitFor(() => {
      expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    });
  });

  it("R5381000 when it could not be given up the banner stays, with Rejoin, and says the game is still on", async () => {
    const abandon = vi.fn(() => Promise.reject(new Error("The server didn't end the match in time.")));
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
    const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
    expect(failed).toHaveAttribute("role", "alert");
    expect(failed).toHaveTextContent("It couldn't be abandoned, and it's still on.");
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", "/match/m-1");
    expect(screen.getByTestId(gameBannerTestid.abandon)).toBeEnabled();
  });
});

describe("R5489000 Abandon pays onto the menus", () => {
  const TOKEN = "tok-5489";

  /** The balance the stubbed server holds; a test moves it to say what the next read answers. */
  let balance = 120;

  function me(currentMatchId: string | null): MeResponse {
    return {
      profile: { id: "p1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId,
      email: "player@example.com",
    };
  }

  /** The menus as the test holds them: the live-game hook feeding the banner, beside the Jlore pill. */
  function Menus({
    answer,
    abandon,
  }: {
    answer: MeResponse;
    abandon: (game: AbandonableGame) => Promise<void>;
  }) {
    const account: Account = { kind: "ready", token: TOKEN, me: answer };
    const game = useLiveGame(account);
    return (
      <>
        <LiveGameBanner game={game} abandon={abandon} />
        <JlorePill />
      </>
    );
  }

  function serve() {
    signIn(TOKEN);
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/wallet") return { status: 200, body: { jlore: balance } };
      return undefined;
    });
  }

  beforeEach(() => {
    balance = 120;
    setReducedMotion(true);
    __resetWalletForTests();
  });

  afterEach(() => {
    setReducedMotion(false);
  });

  it("R5489000 confirmed Abandon whose next account read names no game shows the new pill balance with no navigation", async () => {
    const server = serve();
    const abandon = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Menus answer={me("m-1")} abandon={abandon} />);
    expect(await screen.findByTestId(jlorePillTestid)).toHaveTextContent("120");
    expect(screen.getByTestId(gameBannerTestid.live)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
    await waitFor(() => {
      expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    });

    // The gate's read after `announceAccountChange()` no longer names the match: it paid.
    balance = 175;
    rerender(<Menus answer={me(null)} abandon={abandon} />);
    await waitFor(() => {
      expect(screen.getByTestId(jlorePillTestid)).toHaveTextContent("175");
    });
    expect(server.to("GET", "/api/wallet")).toHaveLength(2);
    expect(navigate).not.toHaveBeenCalled();
  });

  it("R5489000 a failed Abandon announces nothing", async () => {
    serve();
    const abandon = vi.fn(() => Promise.reject(new Error("The server didn't end the match in time.")));
    render(<Menus answer={me("m-1")} abandon={abandon} />);
    expect(await screen.findByTestId(jlorePillTestid)).toBeInTheDocument();

    let announced = 0;
    const onChanged = (): void => {
      announced += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    try {
      fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
      fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
      expect(await screen.findByTestId(gameBannerTestid.abandonFailed)).toHaveTextContent(
        "It couldn't be abandoned, and it's still on.",
      );
      await settle();
      expect(announced).toBe(0);
    } finally {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    }
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", "/match/m-1");
  });
});

describe("R3729001 the reveal names the opponent and their rank", () => {
  const RANKS_PATH = "/api/matches/m-2/ranks";
  const GAME = { kind: "match", id: "m-2", path: paths.match("m-2") } as const;
  const you = {
    profileId: "11111111-1111-4111-8111-111111111111",
    username: "Ana",
    rank: { tier: "golden", division: 1, pips: 1, pipsPerDivision: 3, floor: "large" },
    streak: 0,
    you: true,
  };
  const them = {
    profileId: "22222222-2222-4222-8222-222222222222",
    username: "Bo#2",
    rank: { tier: "normal", division: 2, pips: 1, pipsPerDivision: 3, floor: "rotten" },
    streak: 0,
    you: false,
  };

  /** A server that answers the ranks read with `reply`. */
  function serve(reply: Reply) {
    signIn("tok-reveal");
    return stubServer((call) => (call.method === "GET" && call.path === RANKS_PATH ? reply : undefined));
  }

  it("R3729001 names the seat that is not the player's, with its rank, whichever seat it holds", async () => {
    const server = serve({ status: 200, body: { ranked: true, ladder: "constructed", seats: { p1: you, p2: them } } });
    render(<QueueFound game={GAME} />);
    const opponent = await screen.findByTestId(gameBannerTestid.queueFoundOpponent);
    expect(opponent).toHaveTextContent("You face Bo#2, Normal Grape II.");
    expect(opponent.querySelector("bdi.username")).not.toBeNull();
    // It stands in the notice that says the match was found, and the player is not named.
    expect(screen.getByTestId(gameBannerTestid.queueFound)).toHaveTextContent(`${MATCH_FOUND_STATUS} You face Bo#2, Normal Grape II.`);
    expect(screen.getByTestId(gameBannerTestid.queueFound)).not.toHaveTextContent("Ana");
    expect(server.to("GET", RANKS_PATH)).toHaveLength(1);
    expect(server.to("GET", RANKS_PATH)[0]?.headers["authorization"]).toBe("Bearer tok-reveal");
    cleanup();

    // The seats the other way round: the opponent is p1 this time.
    serve({ status: 200, body: { ranked: true, ladder: "constructed", seats: { p1: them, p2: you } } });
    render(<QueueFound game={GAME} />);
    expect(await screen.findByTestId(gameBannerTestid.queueFoundOpponent)).toHaveTextContent("You face Bo#2, Normal Grape II.");
  });

  it("R3729001 an unranked match names the opponent alone, and a Raisin is named as one", async () => {
    serve({ status: 200, body: { ranked: false, ladder: "constructed", seats: { p1: you, p2: them } } });
    render(<OpponentLine matchId="m-2" />);
    const plain = await screen.findByTestId(gameBannerTestid.queueFoundOpponent);
    expect(plain).toHaveTextContent(/^You face Bo#2\.$/);
    cleanup();

    const raisin = { ...them, rank: { tier: "raisin", placementsPlayed: 1, placementGames: 5 } };
    serve({ status: 200, body: { ranked: true, ladder: "random", seats: { p1: you, p2: raisin } } });
    render(<OpponentLine matchId="m-2" />);
    expect(await screen.findByTestId(gameBannerTestid.queueFoundOpponent)).toHaveTextContent("You face Bo#2, Raisin.");
  });

  it("R10039002 the opponent's picture stands in the found notice, the default when the answer has none or holds nonsense", async () => {
    const pictureOf = async (face: unknown): Promise<string | null> => {
      serve({ status: 200, body: { ranked: true, ladder: "constructed", seats: { p1: you, p2: { ...them, face } } } });
      render(<OpponentLine matchId="m-2" />);
      const line = await screen.findByTestId(gameBannerTestid.queueFoundOpponent);
      const picture = within(line).getByTestId(faceTestid).getAttribute("data-picture");
      cleanup();
      return picture;
    };
    expect(await pictureOf({ picture: "picture-void", frame: "frame-prism" })).toBe("picture-void");
    expect(await pictureOf(undefined)).toBe("picture-standard");
    expect(await pictureOf({ picture: 7 })).toBe("picture-standard");
  });

  it("R3729001 falls back to the plain line when the read fails, answers nonsense or has no session", async () => {
    const failed = serve(refusal(404, "not_found", "no such match"));
    render(<QueueFound game={GAME} />);
    await waitFor(() => {
      expect(failed.to("GET", RANKS_PATH)).toHaveLength(1);
    });
    await settle();
    expect(screen.queryByTestId(gameBannerTestid.queueFoundOpponent)).toBeNull();
    expect(screen.getByTestId(gameBannerTestid.queueFound)).toHaveTextContent(MATCH_FOUND_STATUS);
    cleanup();

    for (const body of [{ ranked: true }, "nope", null, { ranked: true, seats: { p1: you, p2: { ...you } } }, { ranked: true, seats: { p1: { ...them, username: "" }, p2: you } }]) {
      const odd = serve({ status: 200, body });
      render(<QueueFound game={GAME} />);
      await waitFor(() => {
        expect(odd.to("GET", RANKS_PATH)).toHaveLength(1);
      });
      await settle();
      expect(screen.queryByTestId(gameBannerTestid.queueFoundOpponent), JSON.stringify(body)).toBeNull();
      expect(screen.getByTestId(gameBannerTestid.queueFound)).toHaveTextContent(MATCH_FOUND_STATUS);
      cleanup();
    }

    // Signed out: no read is made, and nothing throws.
    window.localStorage.clear();
    const signedOut = stubServer(() => undefined);
    render(<QueueFound game={GAME} />);
    await settle();
    expect(signedOut.calls).toHaveLength(0);
    expect(screen.getByTestId(gameBannerTestid.queueFound)).toHaveTextContent(MATCH_FOUND_STATUS);
  });

  it("R3729001 a series or a co-op game has no match to read, and the line is never drawn before the answer", async () => {
    const server = serve({ status: 200, body: { ranked: true, ladder: "constructed", seats: { p1: you, p2: them } } });
    render(<QueueFound game={{ kind: "series", id: "s-1", path: paths.series("s-1") }} />);
    await settle();
    expect(server.calls).toHaveLength(0);
    expect(screen.queryByTestId(gameBannerTestid.queueFoundOpponent)).toBeNull();
    cleanup();

    render(<QueueFound game={GAME} />);
    // The notice is up at once; the opponent joins it when the server has answered.
    expect(screen.getByTestId(gameBannerTestid.queueFound)).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(screen.queryByTestId(gameBannerTestid.queueFoundOpponent)).toBeNull();
    expect(await screen.findByTestId(gameBannerTestid.queueFoundOpponent)).toBeInTheDocument();
  });
});

describe("abandon states 6533", () => {
  const MATCH = { kind: "match", id: "m-1", path: paths.match("m-1") } as const;
  const NEXT = { kind: "match", id: "m-2", path: paths.match("m-2") } as const;

  /** An Abandon the test settles by hand, once per press. */
  function heldAbandon() {
    const outcomes: { resolve: () => void; reject: () => void; rejectWith: (error: Error) => void }[] = [];
    const abandon = vi.fn(
      () =>
        new Promise<void>((resolve, reject) => {
          outcomes.push({
            resolve,
            reject: () => reject(new Error("The server didn't end the match in time.")),
            rejectWith: reject,
          });
        }),
    );
    return { abandon, outcomes };
  }

  function confirmAbandon(): void {
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
  }

  it("R5381000 Escape closes the question and sends nothing", () => {
    const abandon = vi.fn(() => Promise.resolve());
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(gameBannerTestid.abandonDialog)).toBeNull();
    expect(screen.getByTestId(gameBannerTestid.abandon)).toHaveTextContent("Abandon");
    expect(abandon).not.toHaveBeenCalled();
  });

  it("R5381000 R765 a poll naming the same game while sending keeps Abandoning…, and once gone the same game re-polled stays hidden", async () => {
    const { abandon, outcomes } = heldAbandon();
    const { rerender } = render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    // The poll answers a fresh object for the same game: the banner is keyed by its path.
    rerender(<LiveGameBanner game={{ ...MATCH }} abandon={abandon} />);
    expect(screen.getByTestId(gameBannerTestid.abandon)).toHaveTextContent("Abandoning…");
    expect(screen.getByTestId(gameBannerTestid.abandon)).toBeDisabled();
    outcomes[0]!.resolve();
    await waitFor(() => {
      expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    });
    // A poll that left before the server ended the game still names it: the banner stays gone.
    rerender(<LiveGameBanner game={{ ...MATCH }} abandon={abandon} />);
    await settle();
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    expect(abandon).toHaveBeenCalledTimes(1);
  });

  // #8870, implicit-states §28 AB21: the restarted game has the voided one's id, so the account's read decides.
  it("R765 R679 a voided game leaves the banner up, unpressed, until the account's read says the game is gone", async () => {
    const abandon = vi.fn(() => Promise.resolve("voided" as const));
    const { rerender } = render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    await settle();
    rerender(<LiveGameBanner game={{ ...MATCH }} abandon={abandon} />);
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", "/match/m-1");
    expect(screen.getByTestId(gameBannerTestid.abandon)).toBeEnabled();
    expect(screen.getByTestId(gameBannerTestid.abandon)).toHaveTextContent("Abandon");
    rerender(<LiveGameBanner game={null} abandon={abandon} />);
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
  });

  it("R5381000 R765 a poll naming another game while sending starts its banner unpressed, and the first game's outcome leaves it on screen", async () => {
    for (const outcome of ["resolve", "reject"] as const) {
      const { abandon, outcomes } = heldAbandon();
      const { rerender, unmount } = render(<LiveGameBanner game={MATCH} abandon={abandon} />);
      confirmAbandon();
      rerender(<LiveGameBanner game={NEXT} abandon={abandon} />);
      const fresh = screen.getByTestId(gameBannerTestid.abandon);
      expect(fresh).toHaveTextContent("Abandon");
      expect(fresh).toBeEnabled();
      expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", "/match/m-2");
      outcomes[0]![outcome]();
      await settle();
      expect(screen.getByTestId(gameBannerTestid.live)).toBeInTheDocument();
      expect(screen.queryByTestId(gameBannerTestid.abandonFailed)).toBeNull();
      expect(screen.getByTestId(gameBannerTestid.abandon)).toBeEnabled();
      expect(abandon).toHaveBeenCalledTimes(1);
      unmount();
    }
  });

  it("R5381000 R765 a poll naming no game takes the banner and its question away", () => {
    const abandon = vi.fn(() => Promise.resolve());
    const { rerender } = render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    expect(screen.getByTestId(gameBannerTestid.abandonDialog)).toBeInTheDocument();
    rerender(<LiveGameBanner game={null} abandon={abandon} />);
    expect(screen.queryByTestId(gameBannerTestid.abandonDialog)).toBeNull();
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    expect(abandon).not.toHaveBeenCalled();
  });

  it("R5381000 a refused or elsewhere socket names why on the failed line", async () => {
    const abandon = vi.fn(() => Promise.reject(new Error(ABANDON_REFUSED_REASON)));
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
    expect(failed).toHaveTextContent("It couldn't be abandoned, and it's still on.");
    expect(failed).toHaveTextContent(ABANDON_REFUSED_REASON);
    expect(failed).not.toHaveTextContent(ABANDON_TIMEOUT_REASON);
  });

  it("R5381000 a timeout names why on the failed line", async () => {
    const abandon = vi.fn(() => Promise.reject(new Error(ABANDON_TIMEOUT_REASON)));
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
    expect(failed).toHaveTextContent("It couldn't be abandoned, and it's still on.");
    expect(failed).toHaveTextContent(ABANDON_TIMEOUT_REASON);
    expect(failed).not.toHaveTextContent(ABANDON_REFUSED_REASON);
  });

  it("R5381000 a server-sent reason is not shown, the generic line only", async () => {
    const abandon = vi.fn(() => Promise.reject(new Error("not your match")));
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
    expect(failed).toHaveTextContent("It couldn't be abandoned, and it's still on.");
    expect(failed).not.toHaveTextContent("not your match");
    expect(failed.textContent).toBe("It couldn't be abandoned, and it's still on.");
  });

  it("R5381000 the reason goes while Abandon asks again, and the next failure names its own", async () => {
    const { abandon, outcomes } = heldAbandon();
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    outcomes[0]!.rejectWith(new Error(ABANDON_TIMEOUT_REASON));
    expect(await screen.findByTestId(gameBannerTestid.abandonFailed)).toHaveTextContent(ABANDON_TIMEOUT_REASON);
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    expect(screen.queryByTestId(gameBannerTestid.abandonFailed)).toBeNull();
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
    outcomes[1]!.rejectWith(new Error("not your match"));
    const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
    expect(failed).not.toHaveTextContent(ABANDON_TIMEOUT_REASON);
  });

  it("R5381000 the failed line reads in Chinese", async () => {
    try {
      await setLocale("zh-CN");
      for (const reason of [ABANDON_REFUSED_REASON, ABANDON_TIMEOUT_REASON]) {
        const abandon = vi.fn(() => Promise.reject(new Error(reason)));
        const { unmount } = render(<LiveGameBanner game={MATCH} abandon={abandon} />);
        confirmAbandon();
        const failed = await screen.findByTestId(gameBannerTestid.abandonFailed);
        expect(failed.textContent).toMatch(/无法放弃.*服务器/u);
        expect(failed).not.toHaveTextContent(reason);
        unmount();
      }
    } finally {
      resetLocaleForTests();
    }
  });

  it("R5381000 a failed Abandon can be pressed again: it asks again, and the line goes while it asks", async () => {
    const { abandon, outcomes } = heldAbandon();
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    outcomes[0]!.reject();
    expect(await screen.findByTestId(gameBannerTestid.abandonFailed)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandon));
    expect(screen.getByTestId(gameBannerTestid.abandonDialog)).toBeInTheDocument();
    expect(screen.queryByTestId(gameBannerTestid.abandonFailed)).toBeNull();
    fireEvent.click(screen.getByTestId(gameBannerTestid.abandonConfirm));
    expect(abandon).toHaveBeenCalledTimes(2);
    outcomes[1]!.resolve();
    await waitFor(() => {
      expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    });
  });

  it("R5381000 Rejoin stays a link to the board while Abandon is out", () => {
    const { abandon } = heldAbandon();
    render(<LiveGameBanner game={MATCH} abandon={abandon} />);
    confirmAbandon();
    expect(screen.getByTestId(gameBannerTestid.abandon)).toBeDisabled();
    const rejoin = screen.getByTestId(gameBannerTestid.rejoin);
    expect(rejoin.tagName).toBe("A");
    expect(rejoin).toHaveAttribute("href", "/match/m-1");
  });
});
