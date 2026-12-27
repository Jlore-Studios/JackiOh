// #936 S8 B58: `ChatPanel`, the conversation with one friend. A refusal (B53: empty, too long, not
// friends, rate-limited) shows in the server's words without adding a message. The Friends button's
// panel (#1831) lists friends, each opening this panel. #1898: a failed read says why with Try again.
// R3214000: while the tab's social socket (a fake, `test/fakeSocket.ts`) is live the panel sends no poll.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CHAT_POLL_MS } from "@jackioh/server-config";

import { formatDateTime, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import type { ChatMessage, Friend, PlayerRef } from "../net/social.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { pressFriendMenuItem } from "../test/friendMenu.ts";
import { pressBack } from "../test/history.ts";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { at, must, refusal, signIn, stubServer, wholeText, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { ChatPanel } from "./ChatPanel.tsx";
import { CHAT_PIN_TOLERANCE_PX, SOCIAL_POLL_MS } from "./config.ts";
import { ChallengeToast } from "./ChallengeToast.tsx";
import { FriendsButton } from "./FriendsButton.tsx";
import { friendsDrawerChunk } from "./friendsDrawerChunk.ts";

// #4444: the drawer arrives in its own chunk; warmed once here so the panel tests below measure
// the drawer, not the code's arrival.
await friendsDrawerChunk.load();
import { useSocialPoll } from "./socialPoll.ts";
import { setSocialSocketFactory } from "./socialSocket.ts";
import { friendsTestid, togetherTestid } from "./testids.ts";

const SLOW = { timeout: 5_000 } as const;

const ME: PlayerRef = { profileId: "profile-1", username: "Me#1" };
const ANN: PlayerRef = { profileId: "f-ann", username: "Ann#2" };
const SINCE = "2026-10-01T00:00:00.000Z";

function message(id: string, from: string, body: string, minute: number): ChatMessage {
  const to = from === ME.profileId ? ANN.profileId : ME.profileId;
  return { id, from, to, body, createdAt: `2026-10-14T09:${String(minute).padStart(2, "0")}:00.000Z`, read: true };
}

function conversation(): ChatMessage[] {
  return [message("msg-1", ANN.profileId, "good luck", 1), message("msg-2", ME.profileId, "you too", 2)];
}

/** Messages `from..to` (inclusive), one a minute apart: `msg-1` at 09:01, as `conversation()` reads them. */
function sequence(from: number, to: number, fromId: string = ANN.profileId): ChatMessage[] {
  const out: ChatMessage[] = [];
  for (let id = from; id <= to; id += 1) {
    const toId = fromId === ME.profileId ? ANN.profileId : ME.profileId;
    out.push({
      id: `msg-${String(id)}`,
      from: fromId,
      to: toId,
      body: `message ${String(id)}`,
      createdAt: new Date(Date.UTC(2026, 9, 14, 9, 0, 0) + id * 60_000).toISOString(),
      read: true,
    });
  }
  return out;
}

function serve(messages: ChatMessage[], special?: (call: Call) => Reply | Promise<Reply> | undefined): StubServer {
  let next = 100;
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    if (call.path === "/api/auth/me") {
      return {
        status: 200,
        body: { profile: { id: ME.profileId, status: "active" }, needsInviteCode: false, emailVerified: true, currentMatchId: null, email: null },
      };
    }
    if (call.method === "GET" && call.path === `/api/chat/${ANN.profileId}`) return { status: 200, body: { messages, nextCursor: null } };
    if (call.method === "POST" && call.path === `/api/chat/${ANN.profileId}`) {
      next += 1;
      const text = (call.body as { body?: unknown } | undefined)?.body;
      const sent = message(`msg-${String(next)}`, ME.profileId, typeof text === "string" ? text.trim() : "", 30);
      messages.push(sent);
      return { status: 201, body: { message: sent } };
    }
    if (call.method === "GET" && call.path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
    return undefined;
  });
}

function shown(): string[] {
  return screen.queryAllByTestId("chat-message").map((element) => element.textContent ?? "");
}

function type(text: string): void {
  fireEvent.change(screen.getByTestId("chat-input"), { target: { value: text } });
}

function send(): void {
  const button = screen.getByTestId("chat-send");
  if ((button as HTMLButtonElement).disabled !== true) fireEvent.click(button);
}

const CHAT = `/api/chat/${ANN.profileId}`;

const UUID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

function pending(): HTMLElement[] {
  return screen.queryAllByTestId("chat-pending");
}

function bodies(): string[] {
  return Array.from(document.querySelectorAll('[data-testid="chat-message"], [data-testid="chat-pending"]')).map(
    (element) => element.querySelector(".chat-message__body")?.textContent ?? "",
  );
}

/** From now on the stub takes each POST when it is made, but its answer waits for `release()`, oldest first (R2120000). */
function holdSends(): () => void {
  const answer = globalThis.fetch;
  const held: (() => void)[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const reply = answer(input, init);
      if (init?.method !== "POST") return reply;
      return new Promise<Response>((resolve) => {
        held.push(() => {
          resolve(reply);
        });
      });
    }),
  );
  return () => {
    held.shift()?.();
  };
}

async function opened(): Promise<void> {
  for (let round = 0; round < 3; round += 1) await settle({ advance: 0 });
}

beforeEach(() => {
  window.localStorage.clear();
  signIn("tok-chat");
});

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("R1384000 earlier pages", () => {
  const FIRST = "1760432400000_00000000-0000-4000-8000-000000000001";
  const SECOND = "1760432400000_00000000-0000-4000-8000-000000000002";

  it("R1384000 Show earlier asks for each earlier page by the cursor the last page answered, and goes once one answers none", async () => {
    const server = serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      switch (call.query.get("before")) {
        case null:
          return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        case FIRST:
          return { status: 200, body: { messages: [message("msg-0c", ANN.profileId, "are you there", 0)], nextCursor: SECOND } };
        case SECOND:
          return {
            status: 200,
            body: { messages: [message("msg-0a", ANN.profileId, "hello", 0), message("msg-0b", ME.profileId, "hi", 0)], nextCursor: null },
          };
        default:
          return refusal(400, "bad_request", "not a cursor");
      }
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    fireEvent.click(await screen.findByTestId("chat-earlier"));
    await waitFor(() => {
      expect(shown()).toHaveLength(3);
    }, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("chat-earlier")).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId("chat-earlier"));
    await waitFor(() => {
      expect(shown()).toHaveLength(5);
    }, SLOW);

    expect(screen.queryByTestId("chat-earlier")).toBeNull();
    expect(must(shown()[0], "the oldest")).toContain("hello");
    const asked = server
      .to("GET", `/api/chat/${ANN.profileId}`)
      .map((call) => call.query.get("before"))
      .filter((before) => before !== null);
    expect(asked).toEqual([FIRST, SECOND]);
  });

  it("R1384000 a newest page that does not reach the held messages replaces them and Show earlier reads the gap", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const GAP = "1760432400000_00000000-0000-4000-8000-0000000000aa";
    let newestReads = 0;
    const server = serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      const before = call.query.get("before");
      if (before === null) {
        newestReads += 1;
        if (newestReads === 1) return { status: 200, body: { messages: conversation(), nextCursor: null } };
        return { status: 200, body: { messages: sequence(60, 109), nextCursor: GAP } };
      }
      if (before === GAP) return { status: 200, body: { messages: sequence(55, 59), nextCursor: null } };
      return refusal(400, "bad_request", "not a cursor");
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    expect(must(shown()[0], "the oldest held")).toContain("good luck");

    // More than a page arrived while the player was away: one newest-page poll.
    await settle({ advance: CHAT_POLL_MS });
    await waitFor(() => {
      expect(shown()).toHaveLength(50);
    }, SLOW);
    expect(shown().some((text) => text.includes("good luck"))).toBe(false);
    expect(must(shown()[0], "the oldest of the newest page")).toContain("message 60");

    // "Show earlier" carries on under the newest page, asking for its cursor.
    fireEvent.click(await screen.findByTestId("chat-earlier", undefined, SLOW));
    await waitFor(() => {
      expect(shown()).toHaveLength(55);
    }, SLOW);
    expect(must(shown()[0], "the oldest after Show earlier")).toContain("message 55");
    expect(must(shown()[5], "where the newest page starts")).toContain("message 60");
    const asked = server
      .to("GET", `/api/chat/${ANN.profileId}`)
      .map((call) => call.query.get("before"))
      .filter((before) => before !== null);
    expect(asked).toEqual([GAP]);
  });

  it("R1384000 a newest page that overlaps the held messages keeps them", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const OVERLAP = "1760432400000_00000000-0000-4000-8000-0000000000bb";
    let newestReads = 0;
    const server = serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      const before = call.query.get("before");
      if (before === null) {
        newestReads += 1;
        if (newestReads === 1) return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        // A full page whose oldest is the newest held message: it reaches the held rows.
        return {
          status: 200,
          body: { messages: [message("msg-2", ME.profileId, "you too", 2), ...sequence(3, 51)], nextCursor: OVERLAP },
        };
      }
      if (before === FIRST)
        return { status: 200, body: { messages: [message("msg-0", ANN.profileId, "hello", 0)], nextCursor: null } };
      return refusal(400, "bad_request", "not a cursor");
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    await settle({ advance: CHAT_POLL_MS });
    await waitFor(() => {
      expect(shown()).toHaveLength(51);
    }, SLOW);
    expect(must(shown()[0], "the older held message")).toContain("good luck");

    // "Show earlier" still asks for the first read's cursor, not the overlapping page's.
    fireEvent.click(await screen.findByTestId("chat-earlier", undefined, SLOW));
    await waitFor(() => {
      expect(shown()).toHaveLength(52);
    }, SLOW);
    expect(must(shown()[0], "the oldest after Show earlier")).toContain("hello");
    const asked = server
      .to("GET", `/api/chat/${ANN.profileId}`)
      .map((call) => call.query.get("before"))
      .filter((before) => before !== null);
    expect(asked).toEqual([FIRST]);
  });

  it("R1384000 while a send is open a full newest page is still judged as reaching when only the player's own messages bridge it", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const OVERLAP = "1760432400000_00000000-0000-4000-8000-0000000000cc";
    let newestReads = 0;
    const server = serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      const before = call.query.get("before");
      if (before === null) {
        newestReads += 1;
        if (newestReads === 1) return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        // A full page whose only bridge to the held rows is the player's own msg-2, which the
        // R2120000 filter drops while the send is open: judged on the unfiltered page it reaches.
        return {
          status: 200,
          body: { messages: [message("msg-2", ME.profileId, "you too", 2), ...sequence(3, 51)], nextCursor: OVERLAP },
        };
      }
      if (before === FIRST)
        return { status: 200, body: { messages: [message("msg-0", ANN.profileId, "hello", 0)], nextCursor: null } };
      return refusal(400, "bad_request", "not a cursor");
    });
    // After the server stub: held sends wrap its fetch, so the POST waits for a release (R2120000).
    holdSends();
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    // A send is open, so newest-page reads filter the player's own messages (R2120000).
    type("hello again");
    send();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(1);

    await settle({ advance: CHAT_POLL_MS });
    await waitFor(() => {
      expect(shown()).toHaveLength(51);
    }, SLOW);
    expect(must(shown()[0], "the older held message")).toContain("good luck");
    expect(shown().some((text) => text.includes("you too"))).toBe(true);
    expect(pending()).toHaveLength(1);

    // "Show earlier" still asks for the first read's cursor, not the overlapping page's.
    fireEvent.click(await screen.findByTestId("chat-earlier", undefined, SLOW));
    await waitFor(() => {
      expect(shown()).toHaveLength(52);
    }, SLOW);
    const asked = server
      .to("GET", `/api/chat/${ANN.profileId}`)
      .map((call) => call.query.get("before"))
      .filter((before) => before !== null);
    expect(asked).toEqual([FIRST]);
  });

  it("#4444 scrolling the message list to its top loads the earlier page by its cursor", async () => {
    const server = serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      switch (call.query.get("before")) {
        case null:
          return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        case FIRST:
          return { status: 200, body: { messages: [message("msg-0c", ANN.profileId, "are you there", 0)], nextCursor: null } };
        default:
          return refusal(400, "bad_request", "not a cursor");
      }
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    const messages = must(document.querySelector("ol.chat-panel__messages"), "the message list");
    fireEvent.scroll(messages, { target: { scrollTop: 0 } });
    await waitFor(() => {
      expect(shown()).toHaveLength(3);
    }, SLOW);
    expect(must(shown()[0], "the oldest")).toContain("are you there");
    expect(screen.queryByTestId("chat-earlier")).toBeNull();
    const asked = server
      .to("GET", `/api/chat/${ANN.profileId}`)
      .map((call) => call.query.get("before"))
      .filter((before) => before !== null);
    expect(asked).toEqual([FIRST]);

    // With no earlier page left `loadEarlier` returns at once and sends nothing: the stub records
    // the `fetch` synchronously, so this holds without a wait.
    fireEvent.scroll(messages, { target: { scrollTop: 0 } });
    expect(shown()).toHaveLength(3);
    expect(server.to("GET", `/api/chat/${ANN.profileId}`).map((call) => call.query.get("before")).filter((before) => before !== null)).toEqual([
      FIRST,
    ]);
  });

  it("#4444 a failed earlier-page read arms no scroll restore for the next read", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      switch (call.query.get("before")) {
        case null:
          return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        default:
          return refusal(503, "unavailable", "Try again later.");
      }
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    // jsdom has no layout, so stand in fixed geometry: the list is 1000 high
    // with its top 400 down, and every scrollTop write is recorded.
    const list = must(document.querySelector("ol.chat-panel__messages"), "the message list");
    Object.defineProperty(list, "scrollHeight", { value: 1000, configurable: true });
    let top = 400;
    const writes: number[] = [];
    Object.defineProperty(list, "scrollTop", {
      get: () => top,
      set: (value: number) => {
        writes.push(value);
        top = value;
      },
      configurable: true,
    });

    fireEvent.scroll(list, { target: { scrollTop: 0 } });
    await screen.findByTestId("chat-error", undefined, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("chat-earlier")).toBeEnabled();
    }, SLOW);

    // The failed read settled: the next poll re-reads the same newest page,
    // whose newest id is unchanged, so neither the bottom scroll nor a stale
    // restore may move the list.
    writes.length = 0;
    await settle({ advance: CHAT_POLL_MS + 1 });
    expect(shown()).toHaveLength(2);
    expect(writes).toEqual([]);
  });

  it("#6936 a failed earlier-page load's banner clears when the load is tried again, before the retry answers", async () => {
    let earlierCalls = 0;
    let releaseRetry = (): void => undefined;
    serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      switch (call.query.get("before")) {
        case null:
          return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        case FIRST:
          earlierCalls += 1;
          if (earlierCalls === 1) return refusal(503, "unavailable", "Try again later.");
          return new Promise<Reply>((resolve) => {
            releaseRetry = () =>
              resolve({
                status: 200,
                body: { messages: [message("msg-0c", ANN.profileId, "are you there", 0)], nextCursor: null },
              });
          });
        default:
          return refusal(400, "bad_request", "not a cursor");
      }
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    fireEvent.click(await screen.findByTestId("chat-earlier"));
    await screen.findByTestId("chat-error", undefined, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("chat-earlier")).toBeEnabled();
    }, SLOW);

    fireEvent.click(screen.getByTestId("chat-earlier"));
    await waitFor(() => {
      expect(screen.queryByTestId("chat-error")).toBeNull();
    }, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("chat-earlier")).toBeDisabled();
    }, SLOW);

    releaseRetry();
    await waitFor(() => {
      expect(shown()).toHaveLength(3);
    }, SLOW);
    expect(screen.queryByTestId("chat-error")).toBeNull();
  });

  it("#6936 a failed earlier-page load's banner stays gone once a retry succeeds", async () => {
    let earlierCalls = 0;
    serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== `/api/chat/${ANN.profileId}`) return undefined;
      switch (call.query.get("before")) {
        case null:
          return { status: 200, body: { messages: conversation(), nextCursor: FIRST } };
        case FIRST:
          earlierCalls += 1;
          if (earlierCalls === 1) return refusal(503, "unavailable", "Try again later.");
          return { status: 200, body: { messages: [message("msg-0c", ANN.profileId, "are you there", 0)], nextCursor: null } };
        default:
          return refusal(400, "bad_request", "not a cursor");
      }
    });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);

    fireEvent.click(await screen.findByTestId("chat-earlier"));
    await screen.findByTestId("chat-error", undefined, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("chat-earlier")).toBeEnabled();
    }, SLOW);

    // The banner stays until the load is tried again.
    expect(screen.getByTestId("chat-error")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("chat-earlier"));
    await waitFor(() => {
      expect(shown()).toHaveLength(3);
    }, SLOW);
    expect(must(shown()[0], "the oldest")).toContain("are you there");
    expect(screen.queryByTestId("chat-error")).toBeNull();
  });
});

describe("B58 the conversation", () => {
  it("B58 opens on the friend's conversation, one chat-message per message, newest last", async () => {
    const server = serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    expect(must(shown()[0], "first")).toContain("good luck");
    expect(must(shown()[1], "second")).toContain("you too");
    expect(server.to("GET", `/api/chat/${ANN.profileId}`).length).toBeGreaterThan(0);
  });

  it("B58 an empty conversation shows no message", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = serve([]);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(server.to("GET", `/api/chat/${ANN.profileId}`).length).toBeGreaterThan(0);
    }, SLOW);
    await settle({ advance: CHAT_POLL_MS + 1 });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(2);
    expect(shown()).toHaveLength(0);
    expect(screen.getByTestId("chat-input")).toBeInTheDocument();
  });

  it("B58 a conversation the server refuses to read (no longer friends) shows no message", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = serve(conversation(), (call) =>
      call.method === "GET" && call.path === `/api/chat/${ANN.profileId}` ? refusal(404, "not_found", "You can only chat with friends.") : undefined,
    );
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(server.to("GET", `/api/chat/${ANN.profileId}`).length).toBeGreaterThan(0);
    }, SLOW);
    await settle({ advance: CHAT_POLL_MS + 1 });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(2);
    expect(shown()).toHaveLength(0);
  });

  it("B58 sends what is typed as POST /api/chat/:friendId {body, id} and shows it", async () => {
    const server = serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("well played");
    send();
    await waitFor(() => {
      expect(server.to("POST", `/api/chat/${ANN.profileId}`)).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", `/api/chat/${ANN.profileId}`)[0]?.body).toEqual({ body: "well played", id: expect.stringMatching(UUID) as unknown });
    await waitFor(() => {
      expect(shown()).toHaveLength(3);
    }, SLOW);
    expect(must(shown()[2], "the sent message")).toContain("well played");
  });

  it("B58 a too-long message adds no message; one the server refuses is refused in its words", async () => {
    const words = "That message is too long.";
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = serve(conversation(), (call) => (call.method === "POST" ? refusal(422, "too_long", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("x".repeat(501));
    send();
    await settle({ advance: CHAT_POLL_MS + 1 });
    if (server.to("POST", `/api/chat/${ANN.profileId}`).length > 0) {
      await waitFor(() => {
        expect(document.body).toHaveTextContent(words);
      }, SLOW);
    }
    expect(shown()).toHaveLength(2);
  });

  it("B58 a blank message adds no message, whether the panel holds it back or the server refuses it", async () => {
    const words = "Type a message first.";
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = serve(conversation(), (call) => (call.method === "POST" ? refusal(422, "empty", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("    ");
    send();
    await settle({ advance: CHAT_POLL_MS + 1 });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(2);
    expect(shown()).toHaveLength(2);
  });

  it("B58 a message past the per-minute limit (429) is refused in the server's words and adds no message", async () => {
    const words = "You are sending messages too fast.";
    serve(conversation(), (call) => (call.method === "POST" ? refusal(429, "rate_limited", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("hello again");
    send();
    await waitFor(() => {
      expect(document.body).toHaveTextContent(words);
    }, SLOW);
    expect(shown()).toHaveLength(2);
  });

  it("B58 chat to someone who is no longer a friend (404) is refused in the server's words", async () => {
    const words = "You can only chat with friends.";
    serve(conversation(), (call) => (call.method === "POST" ? refusal(404, "not_found", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("still there?");
    send();
    await waitFor(() => {
      expect(document.body).toHaveTextContent(words);
    }, SLOW);
    expect(shown()).toHaveLength(2);
  });

  it("B58 the panel's close control calls onClose", async () => {
    serve(conversation());
    const onClose = vi.fn();
    render(<ChatPanel friend={ANN} onClose={onClose} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    fireEvent.click(screen.getByRole("button", { name: /close/i }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

describe("B58 polling while open", () => {
  it("B58 reads the conversation again every CHAT_POLL_MS while open", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    const reads = (): number => server.to("GET", `/api/chat/${ANN.profileId}`).length;
    const first = reads();
    expect(first).toBeGreaterThan(0);

    await settle({ advance: CHAT_POLL_MS });
    const second = reads();
    expect(second).toBeGreaterThan(first);
    await settle({ advance: CHAT_POLL_MS });
    expect(reads()).toBeGreaterThan(second);
  });

  it("B58 does not read again before CHAT_POLL_MS has passed", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    const first = server.to("GET", `/api/chat/${ANN.profileId}`).length;
    await settle({ advance: Math.floor(CHAT_POLL_MS / 2) });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(first);
  });

  it("B58 a message the friend sends between polls appears on the next poll", async () => {
    vi.useFakeTimers();
    const messages = conversation();
    serve(messages);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    expect(shown()).toHaveLength(2);

    messages.push(message("msg-3", ANN.profileId, "rematch?", 3));
    await settle({ advance: CHAT_POLL_MS });
    expect(shown()).toHaveLength(3);
    expect(must(shown()[2], "the new message")).toContain("rematch?");
  });

  it("B58 a closed panel stops polling", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    const { unmount } = render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    await settle({ advance: CHAT_POLL_MS });
    unmount();
    const before = server.to("GET", `/api/chat/${ANN.profileId}`).length;
    await settle({ advance: CHAT_POLL_MS * 3 });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(before);
  });

  it("R3205000 a hidden tab's open chat reads nothing, reads once when the tab shows, and goes on at its pace", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    const reads = (): number => server.to("GET", `/api/chat/${ANN.profileId}`).length;
    const first = reads();
    expect(first).toBeGreaterThan(0);

    setVisibility("hidden");
    await settle({ advance: 3 * CHAT_POLL_MS });
    expect(reads()).toBe(first);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads()).toBe(first + 1);

    await settle({ advance: CHAT_POLL_MS });
    expect(reads()).toBe(first + 2);
  });
});

describe("R3214000 the open chat while the social socket is live", () => {
  let sockets: FakeSocket[] = [];
  const socket = (): FakeSocket => must(sockets.at(-1), "the tab's social socket");
  const chatReads = (server: StubServer): number => server.to("GET", CHAT).length;

  function SocialPoll(): null {
    useSocialPoll();
    return null;
  }

  async function openLive(server: StubServer): Promise<number> {
    render(
      <>
        <SocialPoll />
        <ChatPanel friend={ANN} onClose={vi.fn()} />
      </>,
    );
    await opened();
    const before = chatReads(server);
    expect(before).toBeGreaterThan(0);
    socket().open();
    socket().deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
    await settle({ advance: 0 });
    expect(chatReads(server), "the socket came up: one read for what came meanwhile").toBe(before + 1);
    return before + 1;
  }

  beforeEach(() => {
    const fake = fakeSockets();
    sockets = fake.sockets;
    setSocialSocketFactory(fake.factory);
  });

  afterEach(() => {
    setSocialSocketFactory(null);
  });

  it("R3214000 while the connection is up the open chat sends no poll and reads once on its friend's chat push", async () => {
    vi.useFakeTimers();
    const messages = conversation();
    const server = serve(messages);
    const live = await openLive(server);

    await settle({ advance: 5 * CHAT_POLL_MS });
    expect(chatReads(server)).toBe(live);

    socket().deliver({ type: "chat", friendId: "f-bob" });
    await settle({ advance: 0 });
    expect(chatReads(server), "another friend's message reads nothing here").toBe(live);

    messages.push(message("msg-3", ANN.profileId, "rematch?", 3));
    socket().deliver({ type: "chat", friendId: ANN.profileId });
    await settle({ advance: 0 });
    expect(chatReads(server)).toBe(live + 1);
    expect(must(shown()[2], "the pushed message")).toContain("rematch?");
  });

  it("R3214000 a hidden tab's chat push and drop read nothing until it shows, then once (R3205000)", async () => {
    vi.useFakeTimers();
    const messages = conversation();
    const server = serve(messages);
    const live = await openLive(server);

    setVisibility("hidden");
    messages.push(message("msg-3", ANN.profileId, "rematch?", 3));
    socket().deliver({ type: "chat", friendId: ANN.profileId });
    await settle({ advance: 0 });
    expect(chatReads(server), "hidden: a read would mark it read unseen").toBe(live);
    setVisibility("visible");
    await settle({ advance: 0 });
    expect(chatReads(server), "shown: the held read").toBe(live + 1);
    expect(must(shown()[2], "the pushed message")).toContain("rematch?");
    setVisibility("hidden");
    setVisibility("visible");
    await settle({ advance: 0 });
    expect(chatReads(server), "live, a wake with nothing held reads nothing").toBe(live + 1);

    setVisibility("hidden");
    socket().drop(1006);
    await settle({ advance: 3 * CHAT_POLL_MS });
    expect(chatReads(server), "hidden: no read on the drop, nor at the poll's pace").toBe(live + 1);
    setVisibility("visible");
    await settle({ advance: 0 });
    expect(chatReads(server), "shown: one read").toBe(live + 2);
  });

  it("R3214000 after the connection drops the chat poll resumes", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    const live = await openLive(server);

    socket().drop(1006);
    await settle({ advance: 0 });
    expect(chatReads(server), "the drop reads at once").toBe(live + 1);
    await settle({ advance: CHAT_POLL_MS });
    expect(chatReads(server), "then at its pace").toBe(live + 2);
    await settle({ advance: CHAT_POLL_MS });
    expect(chatReads(server)).toBe(live + 3);
  });
});

describe("#1898 a failed read of the conversation", () => {
  /** The newest page's read is refused while `refused.read` holds; a test turns it off. */
  function serveRefusing(messages: ChatMessage[], refused: { read: boolean }): StubServer {
    return serve(messages, (call) =>
      refused.read && call.method === "GET" && call.path === `/api/chat/${ANN.profileId}`
        ? refusal(500, "internal", "Something went wrong.")
        : undefined,
    );
  }

  it("#1898 a failed first read says why and offers Try again, and never says the conversation is empty", async () => {
    vi.useFakeTimers();
    serveRefusing([], { read: true });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();

    expect(screen.getByTestId("chat-read-error")).toHaveTextContent("Something went wrong.");
    expect(screen.getByTestId("chat-retry")).toBeEnabled();
    expect(screen.queryByText("No messages yet. Say hello!")).toBeNull();
    expect(shown()).toHaveLength(0);

    await settle({ advance: CHAT_POLL_MS });
    expect(screen.getByTestId("chat-read-error")).toHaveTextContent("Something went wrong.");
    expect(screen.queryByText("No messages yet. Say hello!")).toBeNull();
  });

  it("#1898 a later poll that answers clears the failure and shows the conversation", async () => {
    vi.useFakeTimers();
    const refused = { read: true };
    serveRefusing(conversation(), refused);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    expect(screen.getByTestId("chat-read-error")).toBeInTheDocument();

    refused.read = false;
    await settle({ advance: CHAT_POLL_MS });
    expect(screen.queryByTestId("chat-read-error")).toBeNull();
    expect(screen.queryByTestId("chat-retry")).toBeNull();
    expect(shown()).toHaveLength(2);
  });

  it("#1898 Try again reads the conversation at once and clears the failure", async () => {
    vi.useFakeTimers();
    const refused = { read: true };
    const server = serveRefusing([], refused);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    const before = server.to("GET", `/api/chat/${ANN.profileId}`).length;

    refused.read = false;
    fireEvent.click(screen.getByTestId("chat-retry"));
    await settle({ advance: 0 });
    expect(server.to("GET", `/api/chat/${ANN.profileId}`)).toHaveLength(before + 1);
    expect(screen.queryByTestId("chat-read-error")).toBeNull();
    expect(screen.getByText("No messages yet. Say hello!")).toBeInTheDocument();
  });

  it("#1898 a read that answers leaves a refused send's words on screen", async () => {
    const words = "You are sending messages too fast.";
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    serve(conversation(), (call) => (call.method === "POST" ? refusal(429, "rate_limited", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(2);
    }, SLOW);
    type("hello again");
    send();
    await waitFor(() => {
      expect(screen.getByTestId("chat-pending")).toHaveTextContent(words);
    }, SLOW);

    await settle({ advance: CHAT_POLL_MS + 1 });
    expect(screen.getByTestId("chat-pending")).toHaveTextContent(words);
    expect(screen.getByTestId("chat-pending")).toHaveAttribute("data-state", "failed");
    expect(screen.queryByTestId("chat-read-error")).toBeNull();
  });
});

describe("R9566000 a message delivered though its answer was lost", () => {
  /** The server stores each message under the id it came with; the first answer is lost (`refusal` 503) while `lost`. */
  function serveById(lost: { answer: boolean }): StubServer {
    const messages = conversation();
    return serve(messages, (call) => {
      if (call.method !== "POST" || call.path !== CHAT) return undefined;
      const { body, id } = call.body as { body: string; id: string };
      const stored = messages.find((held) => held.id === id) ?? message(id, ME.profileId, body, 30);
      if (!messages.includes(stored)) messages.push(stored);
      return lost.answer ? refusal(503, "unavailable", "No answer.") : { status: 201, body: { message: stored } };
    });
  }

  it("R9566000 Try again sends the same id, two messages have two, and the message shows once", async () => {
    vi.useFakeTimers();
    const lost = { answer: true };
    const server = serveById(lost);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    type("gg");
    send();
    await settle({ advance: 0 });
    const row = must(pending()[0], "the failed message");
    expect(row).toHaveAttribute("data-state", "failed");

    lost.answer = false;
    fireEvent.click(within(row).getByTestId("chat-pending-retry"));
    await settle({ advance: 0 });
    type("gg");
    send();
    await settle({ advance: 0 });
    const ids = server.to("POST", CHAT).map((call) => (call.body as { id: string }).id);
    expect(ids).toHaveLength(3);
    expect(ids[1]).toBe(ids[0]);
    expect(ids[2]).not.toBe(ids[0]);
    expect(pending()).toHaveLength(0);
    expect(bodies().filter((body) => body === "gg")).toHaveLength(2);
  });

  it("R9566000 a failed message clears when a read brings its id", async () => {
    vi.useFakeTimers();
    const server = serveById({ answer: true });
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    type("gg");
    send();
    await settle({ advance: 0 });
    expect(must(pending()[0], "the failed message")).toHaveAttribute("data-state", "failed");
    await settle({ advance: CHAT_POLL_MS });
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(3);
    expect(bodies().filter((body) => body === "gg")).toHaveLength(1);
    expect(server.to("POST", CHAT)).toHaveLength(1);
  });

  it("R9566000 a read while the message is sending shows it once, and its lost answer leaves no failed row", async () => {
    vi.useFakeTimers();
    serveById({ answer: true });
    const release = holdSends();
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    type("gg");
    send();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(1);
    await settle({ advance: CHAT_POLL_MS });
    expect(pending()).toHaveLength(0);
    expect(bodies().filter((body) => body === "gg")).toHaveLength(1);
    release();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(3);
  });
});

describe("R2120000 a message shows at once while it sends", () => {
  it("R2120000 a sent message shows at once as sending, the draft clears, and the player can write the next", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    const release = holdSends();
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();

    type("well played");
    send();
    expect(pending()).toHaveLength(1);
    const row = must(pending()[0], "the sending message");
    expect(row).toHaveAttribute("data-state", "sending");
    expect(row).toHaveTextContent("well played");
    expect(row).toHaveTextContent("Sending…");
    expect(screen.getByTestId("chat-input")).toHaveValue("");
    expect(shown()).toHaveLength(2);

    type("gg");
    expect(screen.getByTestId("chat-send")).toBeEnabled();

    await settle({ advance: 0 });
    expect(server.to("POST", CHAT)).toHaveLength(1);
    release();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(3);
    expect(must(shown()[2], "the answered message")).toContain("well played");
  });

  it("R2120000 the answer replaces the sending message with no duplicate, even when a poll brings it back first", async () => {
    vi.useFakeTimers();
    const server = serve(conversation());
    const release = holdSends();
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    const once = (): number => bodies().filter((body) => body === "well played").length;

    type("well played");
    send();
    await settle({ advance: 0 });
    const reads = server.to("GET", CHAT).length;
    await settle({ advance: CHAT_POLL_MS });
    expect(server.to("GET", CHAT).length).toBeGreaterThan(reads);
    expect(once()).toBe(1);
    expect(pending()).toHaveLength(1);

    release();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(0);
    expect(once()).toBe(1);
    expect(shown()).toHaveLength(3);
    await settle({ advance: CHAT_POLL_MS });
    expect(once()).toBe(1);
  });

  it("R2120000 a refused send shows failed in the server's words, and Retry sends the same body and id again (R9566000)", async () => {
    vi.useFakeTimers();
    const words = "You are sending messages too fast.";
    const refused = { send: true };
    const server = serve(conversation(), (call) => (refused.send && call.method === "POST" ? refusal(429, "rate_limited", words) : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();

    type("hello again");
    send();
    await settle({ advance: 0 });
    const row = must(pending()[0], "the failed message");
    expect(row).toHaveAttribute("data-state", "failed");
    expect(row).toHaveTextContent(words);
    expect(shown()).toHaveLength(2);
    expect(screen.queryByTestId("chat-error")).toBeNull();

    refused.send = false;
    fireEvent.click(within(row).getByTestId("chat-pending-retry"));
    await settle({ advance: 0 });
    const [first, again] = server.to("POST", CHAT).map((call) => call.body);
    expect(first).toEqual({ body: "hello again", id: expect.stringMatching(UUID) as unknown });
    expect(again).toEqual(first);
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(3);
    expect(must(shown()[2], "the retried message")).toContain("hello again");
  });

  it("R2120000 Discard drops a failed send and sends nothing more", async () => {
    vi.useFakeTimers();
    const server = serve(conversation(), (call) => (call.method === "POST" ? refusal(404, "not_found", "You can only chat with friends.") : undefined));
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();

    type("still there?");
    send();
    await settle({ advance: 0 });
    expect(must(pending()[0], "the failed message")).toHaveAttribute("data-state", "failed");

    fireEvent.click(screen.getByTestId("chat-pending-discard"));
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(2);
    expect(server.to("POST", CHAT)).toHaveLength(1);
  });

  it("R2120000 two quick sends stay in the order sent, after every message the server has, and reach it in that order", async () => {
    vi.useFakeTimers();
    const messages = conversation();
    const server = serve(messages);
    const release = holdSends();
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();

    type("first");
    send();
    type("second");
    send();
    await settle({ advance: 0 });
    expect(pending().map((row) => row.getAttribute("data-state"))).toEqual(["sending", "sending"]);
    expect(server.to("POST", CHAT)).toHaveLength(1);

    messages.push(message("msg-3", ANN.profileId, "rematch?", 3));
    await settle({ advance: CHAT_POLL_MS });
    expect(bodies()).toEqual(["good luck", "you too", "rematch?", "first", "second"]);

    release();
    await settle({ advance: 0 });
    expect(server.to("POST", CHAT)).toHaveLength(2);
    release();
    await settle({ advance: 0 });
    expect(server.to("POST", CHAT).map((call) => (call.body as { body: string }).body)).toEqual(["first", "second"]);
    expect(pending()).toHaveLength(0);
    expect(bodies()).toEqual(["good luck", "you too", "rematch?", "first", "second"]);
  });
});

describe("#8887 a chat its reader scrolled up stays where it is", () => {
  const CURSOR = "1760432400000_00000000-0000-4000-8000-000000000001";
  /** The list's height as drawn; jsdom has no layout, so a test states it, and raises it as rows arrive. */
  const VIEW = 400;

  function box(): HTMLElement {
    return must(document.querySelector<HTMLElement>("ol.chat-panel__messages"), "the message list");
  }

  function sized(scrollHeight: number): void {
    Object.defineProperty(box(), "scrollHeight", { value: scrollHeight, configurable: true });
    Object.defineProperty(box(), "clientHeight", { value: VIEW, configurable: true });
  }

  /** The reader scrolls the list to `top`. */
  function scrolledTo(top: number): void {
    box().scrollTop = top;
    fireEvent.scroll(box());
  }

  /** A read of the newest page brings one more message from the friend, the list growing to `scrollHeight`. */
  async function arrives(messages: ChatMessage[], scrollHeight: number): Promise<void> {
    const id = messages.length + 1;
    const before = shown().length;
    messages.push(message(`msg-${String(id)}`, ANN.profileId, `message ${String(id)}`, id));
    sized(scrollHeight);
    await settle({ advance: CHAT_POLL_MS });
    expect(shown()).toHaveLength(before + 1);
  }

  /** An open chat at the end of a list 1000 high. */
  async function openedAtEnd(messages: ChatMessage[]): Promise<void> {
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await opened();
    expect(shown()).toHaveLength(messages.length);
    sized(1000);
    scrolledTo(1000 - VIEW);
  }

  beforeEach(() => {
    vi.useFakeTimers();
  });

  it("#8887 a friend's message leaves a chat its reader scrolled up where it is", async () => {
    const messages = conversation();
    serve(messages);
    await openedAtEnd(messages);
    scrolledTo(100);
    await arrives(messages, 1050);
    expect(box().scrollTop).toBe(100);
  });

  it("#8887 a friend's message scrolls a chat at its end to it", async () => {
    const messages = conversation();
    serve(messages);
    await openedAtEnd(messages);
    await arrives(messages, 1050);
    expect(box().scrollTop).toBe(1050);

    // A few pixels short of the end, within the tolerance, is still at it.
    scrolledTo(1050 - VIEW - CHAT_PIN_TOLERANCE_PX);
    await arrives(messages, 1100);
    expect(box().scrollTop).toBe(1100);

    // One pixel further up is not.
    const above = 1100 - VIEW - CHAT_PIN_TOLERANCE_PX - 1;
    scrolledTo(above);
    await arrives(messages, 1150);
    expect(box().scrollTop).toBe(above);
  });

  it("#8887 a reader back at the end follows new messages again", async () => {
    const messages = conversation();
    serve(messages);
    await openedAtEnd(messages);
    scrolledTo(100);
    await arrives(messages, 1050);
    scrolledTo(1050 - VIEW);
    await arrives(messages, 1100);
    expect(box().scrollTop).toBe(1100);
  });

  it("#8887 sending while scrolled up scrolls to the end, and its answer does not pull back a reader who scrolled up since", async () => {
    const messages = conversation();
    serve(messages);
    const release = holdSends();
    await openedAtEnd(messages);
    scrolledTo(100);

    type("well played");
    send();
    expect(pending()).toHaveLength(1);
    expect(box().scrollTop).toBe(1000);

    await settle({ advance: 0 });
    scrolledTo(200);
    sized(1050);
    release();
    await settle({ advance: 0 });
    expect(pending()).toHaveLength(0);
    expect(shown()).toHaveLength(3);
    expect(box().scrollTop).toBe(200);
  });

  it("#8887 opening the chat starts at its newest message", async () => {
    serve(conversation());
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    sized(1000);
    expect(shown()).toHaveLength(0);
    await opened();
    expect(shown()).toHaveLength(2);
    expect(box().scrollTop).toBe(1000);
  });

  it("#8887 a friend's message during an earlier page's load moves nothing, and the page then keeps the reader's place", async () => {
    const messages = conversation();
    let releasePage = (): void => undefined;
    serve(messages, (call) => {
      if (call.method !== "GET" || call.path !== CHAT) return undefined;
      if (call.query.get("before") === null) return { status: 200, body: { messages, nextCursor: CURSOR } };
      return new Promise<Reply>((resolve) => {
        releasePage = () =>
          resolve({ status: 200, body: { messages: [message("msg-0", ANN.profileId, "are you there", 0)], nextCursor: null } });
      });
    });
    await openedAtEnd(messages);
    // Near the top, so the earlier page is asked for.
    scrolledTo(100);
    await settle({ advance: 0 });
    await arrives(messages, 1050);
    expect(box().scrollTop).toBe(100);

    // The page adds 500 above the oldest message; the height grows as its row is drawn.
    Object.defineProperty(box(), "scrollHeight", { get: () => (shown().length === 4 ? 1550 : 1050), configurable: true });
    releasePage();
    await settle({ advance: 0 });
    expect(shown()).toHaveLength(4);
    expect(box().scrollTop).toBe(600);
  });

  it("#8887 a newest page that replaces the held messages shows its end", async () => {
    let newestReads = 0;
    serve(conversation(), (call) => {
      if (call.method !== "GET" || call.path !== CHAT) return undefined;
      newestReads += 1;
      if (newestReads === 1) return { status: 200, body: { messages: conversation(), nextCursor: null } };
      return { status: 200, body: { messages: sequence(60, 109), nextCursor: CURSOR } };
    });
    await openedAtEnd(conversation());
    scrolledTo(100);
    sized(3000);
    await settle({ advance: CHAT_POLL_MS });
    expect(shown()).toHaveLength(50);
    expect(box().scrollTop).toBe(3000);
  });
});

describe("B58 chat from the Friends panel", () => {
  const ONLINE: Friend = { ...ANN, status: "online", matchId: null, watchable: false, since: SINCE };
  const OFFLINE: Friend = { profileId: "f-cy", username: "Cy#4", status: "offline", matchId: null, watchable: false, since: SINCE };

  function serveFriends(): StubServer {
    return serve(conversation(), (call) =>
      call.method === "GET" && call.path === "/api/friends"
        ? { status: 200, body: { friends: [OFFLINE, ONLINE], incoming: [], outgoing: [], blocked: [] } }
        : undefined,
    );
  }

  /** The shell's toast (the one poll) and a board's Friends button, with the panel open. */
  async function openPanel(): Promise<HTMLElement> {
    render(
      <>
        <ChallengeToast />
        <FriendsButton placement="game" />
      </>,
    );
    const button = await screen.findByTestId(friendsTestid.button, undefined, SLOW);
    fireEvent.click(button);
    await screen.findByTestId(friendsTestid.panel, undefined, SLOW);
    return button;
  }

  function annsRow(): HTMLElement {
    const row = screen.getAllByTestId(togetherTestid.friendRow).find((element) => element.getAttribute("data-profile-id") === ANN.profileId);
    return must(row, "Ann's row");
  }

  it("B58 the panel's Chat opens the chat panel with the friend picked, on the screen the player is on", async () => {
    const server = serveFriends();
    await openPanel();
    expect(screen.queryByTestId("chat-input")).toBeNull();
    await screen.findByText(wholeText("Ann#2"), undefined, SLOW);
    pressFriendMenuItem(annsRow(), togetherTestid.chatOpen);
    expect(await screen.findByTestId("chat-input", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
    await waitFor(() => {
      expect(server.to("GET", `/api/chat/${ANN.profileId}`).length).toBeGreaterThan(0);
    }, SLOW);
  });

  it("B58 closing the conversation, by its close control or by Escape, gives the focus back to the Friends button, which names its panel while open", async () => {
    serveFriends();
    const button = await openPanel();
    const panel = screen.getByTestId(friendsTestid.panel);
    expect(button).toHaveAttribute("aria-controls", panel.id);
    await screen.findByText(wholeText("Ann#2"), undefined, SLOW);
    pressFriendMenuItem(annsRow(), togetherTestid.chatOpen);
    expect(await screen.findByTestId("chat-input", undefined, SLOW)).toHaveFocus();
    expect(button).not.toHaveAttribute("aria-controls");

    fireEvent.click(screen.getByTestId("chat-close"));
    expect(screen.queryByTestId("chat-panel")).toBeNull();
    expect(button).toHaveFocus();

    fireEvent.click(button);
    await screen.findByText(wholeText("Ann#2"), undefined, SLOW);
    pressFriendMenuItem(annsRow(), togetherTestid.chatOpen);
    fireEvent.keyDown(await screen.findByTestId("chat-input", undefined, SLOW), { key: "Escape" });
    expect(screen.queryByTestId("chat-panel")).toBeNull();
    expect(button).toHaveFocus();
  });

  it("R2127000 Back closes the conversation and gives the focus back to the Friends button", async () => {
    at("/decks");
    window.history.pushState(null, "", "/play");
    serveFriends();
    const button = await openPanel();
    await screen.findByText(wholeText("Ann#2"), undefined, SLOW);
    pressFriendMenuItem(annsRow(), togetherTestid.chatOpen);
    expect(await screen.findByTestId("chat-input", undefined, SLOW)).toHaveFocus();

    await pressBack();
    expect(screen.queryByTestId("chat-panel")).toBeNull();
    expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
    expect(button).toHaveFocus();
    expect(window.location.pathname).toBe("/play");
  });

  it("B58 R3732002 the panel lists the friends who are on first, the offline ones last and behind Offline's toggle", async () => {
    serveFriends();
    await openPanel();
    await screen.findByText(wholeText("Ann#2"), undefined, SLOW);
    expect(screen.getAllByTestId(togetherTestid.friendRow).map((row) => row.getAttribute("data-profile-id"))).toEqual(["f-ann"]);
    fireEvent.click(screen.getByTestId(togetherTestid.offlineToggle));
    const order = screen.getAllByTestId(togetherTestid.friendRow).map((row) => row.getAttribute("data-profile-id"));
    expect(order).toEqual(["f-ann", "f-cy"]);
  });

  it("B58 closed, the Friends button shows no conversation and reads neither a conversation nor the friends", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = serveFriends();
    render(
      <>
        <ChallengeToast />
        <FriendsButton placement="game" />
      </>,
    );
    await settle({ advance: SOCIAL_POLL_MS + 1 });
    expect(server.to("GET", "/api/social")).toHaveLength(2);
    expect(screen.getByTestId(friendsTestid.button)).toBeInTheDocument();
    expect(screen.queryByTestId("chat-input")).toBeNull();
    expect(server.calls.some((call) => call.method === "GET" && call.path === `/api/chat/${ANN.profileId}`)).toBe(false);
    expect(server.to("GET", "/api/friends")).toHaveLength(0);
  });
});

describe("R8893000 the time under a message", () => {
  const TIME_ONLY: Intl.DateTimeFormatOptions = { timeStyle: "short" };
  const DATE_AND_TIME: Intl.DateTimeFormatOptions = { dateStyle: "medium", timeStyle: "short" };

  afterEach(() => {
    resetLocaleForTests();
  });

  /** The one message's `<time>`, read at `now`. Both moments are the test's local time, so any time zone agrees. */
  async function timeShown(now: Date, createdAt: string): Promise<string | null> {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(now);
    serve([{ ...message("msg-1", ANN.profileId, "want to play in ten minutes?", 1), createdAt }]);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(1);
    }, SLOW);
    return must(document.querySelector(".chat-message time"), "the message's time").textContent;
  }

  it("R8893000 a message sent earlier today shows its time only", async () => {
    const sent = new Date(2026, 9, 14, 0, 5);
    expect(await timeShown(new Date(2026, 9, 14, 23, 50), sent.toISOString())).toBe(formatDateTime(sent, TIME_ONLY));
  });

  it("R8893000 a message sent yesterday, under 24 hours ago, shows its date and time", async () => {
    const sent = new Date(2026, 9, 13, 23, 50);
    expect(await timeShown(new Date(2026, 9, 14, 0, 30), sent.toISOString())).toBe(formatDateTime(sent, DATE_AND_TIME));
  });

  it("R8893000 a message from the same day and month of another year shows its date", async () => {
    const sent = new Date(2025, 9, 14, 15, 0);
    expect(await timeShown(new Date(2026, 9, 14, 15, 0), sent.toISOString())).toBe(formatDateTime(sent, DATE_AND_TIME));
  });

  it("R8893000 a message dated after today, by a slow device clock, shows its date and time", async () => {
    const sent = new Date(2026, 9, 15, 0, 1);
    expect(await timeShown(new Date(2026, 9, 14, 23, 59), sent.toISOString())).toBe(formatDateTime(sent, DATE_AND_TIME));
  });

  it("R8893000 an older message's date is written in Chinese for a Chinese reader", async () => {
    await setLocale("zh-CN");
    const sent = new Date(2026, 9, 13, 15, 42);
    expect(await timeShown(new Date(2026, 9, 14, 9, 0), sent.toISOString())).toContain("2026年10月13日");
  });

  it("R8893000 a message whose time cannot be read shows no time", async () => {
    expect(await timeShown(new Date(2026, 9, 14, 9, 0), "not a time")).toBe("");
    expect(bodies()).toEqual(["want to play in ten minutes?"]);
  });
});

describe("R2094000 a room link in chat draws Join", () => {
  const origin = window.location.origin;

  async function openWith(body: string): Promise<void> {
    serve([message("msg-1", ANN.profileId, body, 1)]);
    render(<ChatPanel friend={ANN} onClose={vi.fn()} />);
    await waitFor(() => {
      expect(shown()).toHaveLength(1);
    }, SLOW);
  }

  it("R2094000 R3730006 a message with this origin's co-op link shows Join, and Join navigates in-app to its lobby", async () => {
    window.history.replaceState(null, "", "/together");
    await openWith(`Join my co-op game against the AI here: ${origin}/together?coop=ABC234 (room code ABC234).`);
    const join = await screen.findByTestId("chat-join", undefined, SLOW);
    expect(join).toHaveTextContent("Join");
    fireEvent.click(join);
    expect(window.location.pathname).toBe("/lobby/ABC234");
    expect(window.location.search).toBe("");
  });

  it("R2094000 R3730006 a message with this origin's /play?room= or /lobby/ link shows Join and navigates to its lobby", async () => {
    window.history.replaceState(null, "", "/together");
    await openWith(`A room for you: ${origin}/play?room=ABC234&mode=bo1`);
    const join = await screen.findByTestId("chat-join", undefined, SLOW);
    fireEvent.click(join);
    expect(window.location.pathname).toBe("/lobby/ABC234");
    expect(window.location.search).toBe("");
  });

  it("R2094000 a message with another origin's link, a malformed link, or no link shows no Join", async () => {
    for (const body of [
      "join here: https://evil.test/together?coop=ABC234",
      `join here: ${origin}/together?coop=abc123`,
      `join here: ${origin}/play?room=abc123&mode=bo1`,
      "good luck, have fun",
    ]) {
      cleanup();
      window.history.replaceState(null, "", "/together");
      await openWith(body);
      expect(screen.queryByTestId("chat-join")).toBeNull();
    }
  });

  it("R2094000 the message text renders unchanged, with no anchor or other markup made from it", async () => {
    const body = `Join my co-op game against the AI here: ${origin}/together?coop=ABC234 (room code ABC234).`;
    await openWith(body);
    const row = screen.getByTestId("chat-message");
    const text = row.querySelector(".chat-message__body");
    expect(text?.textContent).toBe(body);
    expect(row.querySelector("a")).toBeNull();
    expect(row.innerHTML).not.toContain("<a");
    expect(screen.getByTestId("chat-join")).toBeInTheDocument();
  });
});
