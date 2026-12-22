// The Bot API's person-side screens and controls (SPEC §9.14, What a person sees; #7863): the bots page mints
// and shows a token once, lists, revokes after a confirmation and draws each token's standing in figures
// (R7863000); the Automated badge only where the server marked a seat or row; Report bot only after a match
// against an automated seat; `/arena` lists the leaderboard; and nothing of it while `BOT_API_LIVE` is false.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { BOT_TOKEN_MAX_DAYS, BOT_TOKEN_NAME_MAX_CHARS, BOT_TOKENS_MAX } from "@jackioh/server-config";

import { formatNumber } from "../i18n/i18n.ts";
import { settle } from "../test/settle.ts";
import { stubServer, refusal, type Call } from "../test/stubServer.ts";
import type { BotTokenHealth } from "../wire/generated/BotTokenHealth.ts";
import type { ConductReading } from "../wire/generated/ConductReading.ts";
import type { BotToken, Minted } from "./api.ts";
import ArenaPage from "./ArenaPage.tsx";
import { AutomatedBadge, AutomatedSeatsLine } from "./AutomatedBadge.tsx";
import { parseAutomated } from "./automated.ts";
import BotsPage, { BOT_SCOPES } from "./BotsPage.tsx";
import { ReportBot, useReportBot } from "./ReportBot.tsx";
import { arenaTestid, automatedTestid, botsTestid, reportBotTestid } from "./testids.ts";

const SESSION = "session-token";
const MINTED_TOKEN = `jkb_${"ab".repeat(32)}`;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function bot(id: string, name: string, extra: Partial<BotToken> = {}): BotToken {
  return {
    id,
    name,
    scopes: ["account:read", "play:arena"],
    standing: "good",
    createdAt: Date.UTC(2026, 10, 1),
    expiresAt: Date.UTC(2027, 1, 1),
    revokedAt: null,
    lastUsedAt: null,
    ...extra,
  };
}

function reading(signal: ConductReading["signal"], extra: Partial<ConductReading> = {}): ConductReading {
  return { signal, value: 0, of: 40, watch: 75, limit: 100, judged: true, level: "clear", ...extra };
}

function health(tokenId: string, extra: Partial<BotTokenHealth["standing"]> = {}): BotTokenHealth {
  return {
    standing: {
      tokenId,
      standing: "throttled",
      strikes: 0,
      suspendedUntil: null,
      reasons: [reading("refused", { value: 125, level: "breach" })],
      signals: [reading("refused", { value: 125, level: "breach" }), reading("gameMalformed", { of: null, watch: null, value: 3, limit: 20 })],
      ...extra,
    },
    qualifier: { games: 4, wins: 2, breached: 0, winsNeeded: 3, window: 10, qualified: false },
    arena: { tokenId, rating: 1042, deviation: 120, games: 7, wins: 4, losses: 3, draws: 0 },
  };
}

/** A bots server: `GET` lists `tokens`, `POST` mints, `DELETE` revokes, `/standing` answers `health`. */
function botsServer(tokens: BotToken[]): { calls: Call[] } {
  const live = [...tokens];
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: live } };
    if (call.method === "POST" && call.path === "/api/account/bots") {
      const body = call.body as { name: string };
      const made = bot(`minted-${String(live.length)}`, body.name, { standing: "probation" });
      live.unshift(made);
      const minted: Minted = { token: MINTED_TOKEN, bot: made };
      return { status: 200, body: minted };
    }
    const standing = /^\/api\/account\/bots\/([^/]+)\/standing$/u.exec(call.path);
    if (call.method === "GET" && standing !== null) return { status: 200, body: health(standing[1] ?? "") };
    const revoke = /^\/api\/account\/bots\/([^/]+)$/u.exec(call.path);
    if (call.method === "DELETE" && revoke !== null) {
      const at = live.findIndex((row) => row.id === revoke[1]);
      if (at >= 0) live[at] = { ...live[at], revokedAt: Date.UTC(2026, 11, 1) } as BotToken;
      return { status: 200, body: { revoked: revoke[1] } };
    }
    return undefined;
  });
}

describe("#7863 /account/bots", () => {
  it("lists the account's tokens and draws each one's standing, reasons and signals in figures (R7863000)", async () => {
    const server = botsServer([bot("t1", "Alpha"), bot("t2", "Beta", { revokedAt: Date.UTC(2026, 10, 20) })]);
    render(<BotsPage token={SESSION} live />);

    const rows = await screen.findAllByTestId(botsTestid.row);
    expect(rows.map((row) => row.getAttribute("data-bot"))).toEqual(["t1", "t2"]);
    const shown = await within(rows[0] as HTMLElement).findByTestId(botsTestid.health);
    expect(shown.getAttribute("data-standing")).toBe("throttled");
    const reasons = within(shown).getByTestId(botsTestid.reasons);
    expect(reasons.textContent).toContain("Refused actions");
    expect(reasons.textContent).toContain(`${formatNumber(125)} ‰ of ${formatNumber(40)}, limit ${formatNumber(100)} ‰`);
    const signals = within(shown).getAllByTestId(botsTestid.signal);
    expect(signals.map((signal) => signal.getAttribute("data-signal"))).toEqual(["refused", "gameMalformed"]);
    expect(signals[1]?.textContent).toContain(`${formatNumber(3)} of at most ${formatNumber(20)}`);
    expect(within(shown).getByTestId(botsTestid.qualifier).textContent).toContain(`won ${formatNumber(2)} of the ${formatNumber(3)} needed`);
    expect(within(shown).getByTestId(botsTestid.arena).textContent).toContain(formatNumber(1042));
    // A revoked token is listed, with no standing read and no Revoke.
    expect(within(rows[1] as HTMLElement).queryByTestId(botsTestid.revoke)).toBeNull();
    expect(server.calls.filter((call) => call.path.endsWith("/standing")).map((call) => call.path)).toEqual([
      "/api/account/bots/t1/standing",
    ]);
  });

  it("mints a token with its name, scopes and life, shows it once, and keeps no copy after Done", async () => {
    const server = botsServer([]);
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.empty);

    const name = screen.getByTestId(botsTestid.mintName);
    expect(name.getAttribute("maxlength")).toBe(String(BOT_TOKEN_NAME_MAX_CHARS));
    expect(screen.getByTestId(botsTestid.mintDays).getAttribute("max")).toBe(String(BOT_TOKEN_MAX_DAYS));
    expect(screen.getByTestId(botsTestid.mintForm).textContent).toContain(formatNumber(BOT_TOKENS_MAX));
    expect(screen.getAllByTestId(botsTestid.mintScope).map((box) => box.getAttribute("data-scope"))).toEqual([...BOT_SCOPES]);

    fireEvent.change(name, { target: { value: "Arena runner" } });
    const arena = screen.getAllByTestId(botsTestid.mintScope).find((box) => box.getAttribute("data-scope") === "play:arena");
    fireEvent.click(arena as HTMLElement);
    fireEvent.change(screen.getByTestId(botsTestid.mintDays), { target: { value: "30" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));

    const token = await screen.findByTestId(botsTestid.mintedToken);
    expect(token.textContent).toBe(MINTED_TOKEN);
    expect(screen.getByTestId(botsTestid.minted).textContent).toContain("won't be shown again");
    const mint = server.calls.find((call) => call.method === "POST");
    expect(mint?.body).toEqual({ name: "Arena runner", scopes: ["account:read", "play:arena"], expiresInDays: 30 });
    expect(mint?.headers["authorization"]).toBe(`Bearer ${SESSION}`);
    await screen.findAllByTestId(botsTestid.row);

    fireEvent.click(screen.getByTestId(botsTestid.mintedDone));
    expect(screen.queryByTestId(botsTestid.minted)).toBeNull();
    expect(document.body.textContent).not.toContain(MINTED_TOKEN);
    expect(screen.getByTestId(botsTestid.mintForm)).toBeTruthy();
  });

  it("shows the server's refusal of a mint in its words and drops it once the mint changes", async () => {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: [] } };
      if (call.method === "POST") return refusal(403, "forbidden", "This account is too new to mint a bot token.");
      return undefined;
    });
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.empty);
    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Early" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));
    expect((await screen.findByTestId(botsTestid.mintError)).textContent).toContain("too new");
    expect(screen.queryByTestId(botsTestid.minted)).toBeNull();
    // #6959: the refusal was about what it sent; changing that drops it.
    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Later" } });
    expect(screen.queryByTestId(botsTestid.mintError)).toBeNull();
  });

  it("revokes only after the confirmation, and Keep it sends nothing", async () => {
    const server = botsServer([bot("t1", "Alpha")]);
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.health);

    fireEvent.click(screen.getByTestId(botsTestid.revoke));
    fireEvent.click(screen.getByTestId(botsTestid.revokeCancel));
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);

    fireEvent.click(screen.getByTestId(botsTestid.revoke));
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);
    fireEvent.click(screen.getByTestId(botsTestid.revokeConfirm));
    await waitFor(() => {
      expect(screen.getByTestId(botsTestid.row).getAttribute("data-revoked")).toBe("true");
    });
    expect(server.calls.filter((call) => call.method === "DELETE").map((call) => call.path)).toEqual(["/api/account/bots/t1"]);
  });

  it("#8767 a token made after the list failed to load brings the list, and the failed line goes", async () => {
    let lists = 0;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") {
        lists += 1;
        if (lists === 1) return refusal(503, "unavailable", "The server is waking.");
        return { status: 200, body: { bots: [bot("t1", "Alpha")] } };
      }
      if (call.method === "POST") {
        const minted: Minted = { token: MINTED_TOKEN, bot: bot("t1", "Alpha") };
        return { status: 200, body: minted };
      }
      return { status: 200, body: health("t1") };
    });
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.error);
    expect(screen.getByTestId(botsTestid.retry)).toBeTruthy();

    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Alpha" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));

    expect((await screen.findByTestId(botsTestid.row)).getAttribute("data-bot")).toBe("t1");
    expect(screen.queryByTestId(botsTestid.error)).toBeNull();
    expect(screen.queryByTestId(botsTestid.retry)).toBeNull();
  });

  it("draws nothing and asks nothing while the Bot API is off", () => {
    const server = botsServer([bot("t1", "Alpha")]);
    const { container } = render(<BotsPage token={SESSION} live={false} />);
    expect(container.innerHTML).toBe("");
    expect(server.calls).toEqual([]);
  });
});

describe("#7863 the Automated badge", () => {
  it("appears only on a seat or row the server marked automated, naming who runs it", () => {
    const { rerender } = render(<AutomatedBadge automated owner="Ada" live />);
    const badge = screen.getByTestId(automatedTestid.badge);
    expect(badge.textContent).toContain("Automated");
    expect(badge.getAttribute("title")).toBe("This player is a bot run by Ada through the Bot API");
    rerender(<AutomatedBadge automated={false} owner="Ada" live />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
    rerender(<AutomatedBadge automated={undefined} owner="Ada" live />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
    rerender(<AutomatedBadge automated owner="Ada" live={false} />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
  });

  it("R7859002 marks each seat the frame marks, by side, and no seat when the mark is absent or malformed", () => {
    const own = { label: "You", username: "Me" };
    const other = { label: "Opponent", username: "Rival" };
    const { container, rerender } = render(
      <AutomatedSeatsLine automated={parseAutomated({ p1: false, p2: true })} viewer="p1" own={own} other={other} live />,
    );
    const lines = [...container.querySelectorAll(".match-automated")];
    expect(lines.map((line) => line.getAttribute("data-seat"))).toEqual(["p2"]);
    expect(lines[0]?.textContent).toContain("Opponent");
    expect(screen.getByTestId(automatedTestid.badge).getAttribute("title")).toContain("Rival");

    rerender(<AutomatedSeatsLine automated={parseAutomated({ p1: true, p2: true })} viewer="p2" own={own} other={other} live />);
    expect([...container.querySelectorAll(".match-automated")].map((line) => line.getAttribute("data-seat"))).toEqual(["p2", "p1"]);

    for (const raw of [undefined, null, { p1: true }, { p1: "yes", p2: false }, [true, false]]) {
      rerender(<AutomatedSeatsLine automated={parseAutomated(raw)} viewer="p1" own={own} other={other} live />);
      expect(container.querySelectorAll(".match-automated").length, JSON.stringify(raw)).toBe(0);
    }
    rerender(<AutomatedSeatsLine automated={{ p1: true, p2: true }} viewer="p1" own={own} other={other} live={false} />);
    expect(container.querySelectorAll(".match-automated").length).toBe(0);
  });
});

describe("#7863 Report bot", () => {
  /** `ReportBot` over its hook, as the match route holds them. */
  function Reporting({
    matchId = "m1",
    over = true,
    opponentAutomated = true,
    live = true,
    send,
  }: {
    matchId?: string;
    over?: boolean;
    opponentAutomated?: boolean;
    live?: boolean;
    send?: (token: string, matchId: string) => Promise<void>;
  }): ReactElement {
    const report = useReportBot(SESSION, matchId, send);
    return <ReportBot over={over} opponentAutomated={opponentAutomated} live={live} report={report} />;
  }

  it("R7862007 shows only after a match against an automated seat, sends once and thanks", async () => {
    const send = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Reporting over={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
    rerender(<Reporting opponentAutomated={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
    rerender(<Reporting live={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();

    rerender(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith(SESSION, "m1");
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
  });

  it("shows the server's refusal in its words and lets the person try again", async () => {
    let refuse = true;
    const server = stubServer(() =>
      refuse ? refusal(429, "rate_limited", "You've reported enough bots for now.") : { status: 200, body: {} },
    );
    render(<Reporting matchId="m 1" />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    expect((await screen.findByTestId(reportBotTestid.error)).textContent).toContain("reported enough");
    expect(server.calls.map((call) => [call.method, call.path])).toEqual([["POST", "/api/matches/m%201/report-bot"]]);
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(false);

    refuse = false;
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(screen.queryByTestId(reportBotTestid.error)).toBeNull();
  });

  it("#8768 a 409 shows the thanks and no error", async () => {
    stubServer(() => refusal(409, "conflict", "you have already reported this match's bot"));
    render(<Reporting />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(screen.queryByTestId(reportBotTestid.error)).toBeNull();
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
  });

  it("#8768 a new match starts with the button again", async () => {
    const send = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);

    rerender(<Reporting matchId="m2" send={send} />);
    expect(screen.queryByTestId(reportBotTestid.done)).toBeNull();
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(false);
  });

  it("#8768 an answer that lands after another match was reported leaves that match's report alone", async () => {
    const releases: Array<() => void> = [];
    const send = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          releases.push(resolve);
        }),
    );
    const { rerender } = render(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));

    rerender(<Reporting matchId="m2" send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    releases[0]?.();
    await settle();
    expect(screen.queryByTestId(reportBotTestid.done)).toBeNull();
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("#7863 /arena", () => {
  it("R7861009 renders the public leaderboard, each row badged with its owner, and links /developers", async () => {
    const server = stubServer((call) =>
      call.path === "/api/arena/leaderboard"
        ? {
            status: 200,
            body: {
              entries: [
                { botName: "Crusher", ownerUsername: "Ada", rating: 1310 },
                { botName: "Nibbler", ownerUsername: "Grace", rating: 1180 },
              ],
            },
          }
        : undefined,
    );
    render(<ArenaPage live />);
    const rows = await screen.findAllByTestId(arenaTestid.row);
    expect(rows).toHaveLength(2);
    expect(rows[0]?.textContent).toContain("Crusher");
    expect(rows[0]?.textContent).toContain(formatNumber(1310));
    expect(within(rows[1] as HTMLElement).getByTestId(automatedTestid.badge).getAttribute("title")).toContain("Grace");
    expect(screen.getByTestId(arenaTestid.developers).getAttribute("href")).toBe("/developers");
    expect(server.calls[0]?.headers["authorization"]).toBeUndefined();
  });

  it("says so when no bot has played, and draws nothing while the Bot API is off", async () => {
    const server = stubServer(() => ({ status: 200, body: { entries: [] } }));
    const { unmount } = render(<ArenaPage live />);
    await screen.findByTestId(arenaTestid.empty);
    unmount();
    const asked = server.calls.length;
    const { container } = render(<ArenaPage live={false} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(container.innerHTML).toBe("");
    expect(server.calls.length).toBe(asked);
  });
});
