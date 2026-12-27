// #9582: the Friends drawer is a lazy chunk, whose import fails on a weak connection and after a deploy for a tab
// left open. The panel alone fails: it says so and offers Try again, or on an outdated build Reload (R9582000),
// and the menus or the live match under it stay.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { shellTestid } from "../auth/testids.ts";
import { useMarkBoardShown } from "../game/boardShown.ts";
import ConfirmLeaveMatch, { leaveMatchTestid } from "../game/ConfirmLeaveMatch.tsx";
import { useLeaveGuard } from "../net/navigate.ts";
import { UPDATE_RELOAD_KEY, reloadPage } from "../net/update.ts";
import { routeChunks } from "../routes/chunks.tsx";
import MatchRoute from "../routes/match.tsx";
import { routeChunk, type RouteChunk } from "../routes/routeChunk.tsx";
import { menuShellTestid } from "../shell/testids.ts";
import { fakeSockets } from "../test/fakeSocket.ts";
import { baseView } from "../test/fixtures.ts";
import { stubPhoneBar } from "../test/phoneBar.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { ChallengeToast } from "./ChallengeToast.tsx";
import { FriendsButton } from "./FriendsButton.tsx";
import type { FriendsDrawerProps } from "./FriendsDrawer.tsx";
import { friendsTestid } from "./testids.ts";

/** Each test's own chunk: the real `routeChunk` over an importer the test controls. */
const drawer = vi.hoisted(() => ({ chunk: null as unknown }));

vi.mock("./friendsDrawerChunk.ts", () => ({
  get friendsDrawerChunk() {
    return drawer.chunk;
  },
  prefetchFriendsDrawer: () => undefined,
}));

// jsdom's `location.reload` is a non-writable own property, so the reload is watched through this seam.
vi.mock("../net/update.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/update.ts")>();
  return { ...actual, reloadPage: vi.fn() };
});

const { App, RouteErrorBoundary } = await import("../main.tsx");

await routeChunks.privacy.load();

const SLOW = { timeout: 8_000 } as const;
const TEST_MS = 15_000;
const RUNNING = "/assets/index-old.js";
const NEWER = "/assets/index-new.js";

type DrawerModule = Awaited<ReturnType<RouteChunk<FriendsDrawerProps>["load"]>>;

/** What a browser rejects a chunk's `import()` with. */
const rejected = (): Promise<DrawerModule> =>
  Promise.reject(new TypeError("Failed to fetch dynamically imported module: /assets/FriendsDrawer-3f9a.js"));
const arrives = (): Promise<DrawerModule> => import("./FriendsDrawer.tsx");

let importer = vi.fn(rejected);

/** The deployed build names `entry`, when one is given. */
function serve(entry?: string): void {
  stubServer((call) => {
    const { method, path } = call;
    if (path === "/version.json") return entry === undefined ? undefined : { status: 200, body: { entry } };
    if (path === "/api/auth/me") return { status: 200, body: meBody() };
    if (method === "GET" && path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
    if (method === "GET" && path === "/api/friends") return { status: 200, body: { friends: [], incoming: [], outgoing: [], blocked: [] } };
    if (method === "GET" && path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
    if (method === "POST" && path === "/api/presence") return { status: 204 };
    return undefined;
  });
}

async function openFriends(): Promise<HTMLElement> {
  const button = await screen.findByTestId(friendsTestid.button, undefined, SLOW);
  button.focus();
  fireEvent.click(button);
  return button;
}

async function failedWords(): Promise<HTMLElement> {
  return screen.findByTestId(friendsTestid.loadFailed, undefined, SLOW);
}

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  signIn("tok-friends");
  importer = vi.fn(rejected);
  drawer.chunk = routeChunk<FriendsDrawerProps>(importer);
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const script = document.createElement("script");
  script.type = "module";
  script.src = RUNNING;
  document.head.append(script);
});

afterEach(() => {
  cleanup();
  document.head.querySelectorAll('script[type="module"]').forEach((script) => script.remove());
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.mocked(reloadPage).mockClear();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("#9582 a Friends panel that fails to load", () => {
  it(
    "#9582 a Friends panel that fails to load leaves the menu up and says so",
    async () => {
      serve();
      at("/privacy");
      render(<App />);
      const button = await openFriends();

      expect((await failedWords()).textContent).toContain("Your friends didn't load.");
      expect(screen.getByTestId(friendsTestid.panel)).toBeInTheDocument();
      expect(screen.getByTestId(friendsTestid.loadRetry)).toBeEnabled();
      expect(screen.getByTestId(menuShellTestid.nav)).toContainElement(button);
      expect(screen.getByRole("heading", { level: 1, name: /privacy/iu })).toBeInTheDocument();
      // The screen boundary's panel; `shellTestid.loadFailed` is also the panel's own `LoadFailed`.
      expect(screen.queryByTestId(shellTestid.loadFailedHome)).toBeNull();

      fireEvent.click(screen.getByTestId(friendsTestid.close));
      expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
      expect(button).toHaveFocus();
    },
    TEST_MS,
  );

  it(
    "#9582 on a phone's board the match and its socket stay",
    async () => {
      serve();
      const restore = stubPhoneBar(true);
      const { factory, sockets } = fakeSockets();
      try {
        render(
          <RouteErrorBoundary>
            <ChallengeToast />
            <MatchRoute matchId="m-1" token="tok" socketFactory={factory} />
          </RouteErrorBoundary>,
        );
        act(() => {
          sockets[0]?.open();
          sockets[0]?.deliver({ type: "view", view: baseView({ viewer: "p1", active: "p1" }), legal: [] });
        });
        const button = await openFriends();
        expect(button).toHaveClass("friends-button--menu");

        await failedWords();
        expect(screen.getByTestId("hero-you")).toBeInTheDocument();
        expect(screen.queryByTestId(shellTestid.loadFailedHome)).toBeNull();
        expect(sockets).toHaveLength(1);
        expect(sockets[0]?.closedWith).toBeNull();
      } finally {
        restore();
      }
    },
    TEST_MS,
  );

  it(
    "#9582 Try again loads the panel once the import works",
    async () => {
      serve();
      render(
        <>
          <ChallengeToast />
          <FriendsButton placement="rail" />
        </>,
      );
      await openFriends();
      await failedWords();

      fireEvent.click(screen.getByTestId(friendsTestid.loadRetry));
      await waitFor(() => expect(screen.getByTestId(friendsTestid.loadRetry)).toBeEnabled(), SLOW);
      expect(importer).toHaveBeenCalledTimes(2);
      expect(screen.getByTestId(friendsTestid.loadFailed)).toBeInTheDocument();

      importer.mockImplementation(arrives);
      fireEvent.click(screen.getByTestId(friendsTestid.loadRetry));
      expect(await screen.findByTestId(friendsTestid.all, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(friendsTestid.loadFailed)).toBeNull();
      expect(screen.getAllByTestId(friendsTestid.panel)).toHaveLength(1);
      expect(importer).toHaveBeenCalledTimes(3);
    },
    TEST_MS,
  );

  it(
    "#9582 a Try again answered after Close draws nothing",
    async () => {
      serve();
      render(
        <>
          <ChallengeToast />
          <FriendsButton placement="rail" />
        </>,
      );
      await openFriends();
      await failedWords();

      let answer: (module: DrawerModule) => void = () => undefined;
      importer.mockImplementation(
        () =>
          new Promise<DrawerModule>((resolve) => {
            answer = resolve;
          }),
      );
      fireEvent.click(screen.getByTestId(friendsTestid.loadRetry));
      expect(screen.getByTestId(friendsTestid.loadRetry)).toBeDisabled();
      fireEvent.click(screen.getByTestId(friendsTestid.close));

      const module = await arrives();
      await act(async () => {
        answer(module);
        await Promise.resolve();
      });
      expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
    },
    TEST_MS,
  );
});

/** A screen with unsaved work, and its question. */
function Guarded(): ReactElement | null {
  const [leaving, setLeaving] = useLeaveGuard(true);
  return leaving === null ? null : (
    <ConfirmLeaveMatch
      onStay={() => {
        setLeaving(null);
      }}
      onLeave={leaving.leave}
    />
  );
}

/** What `Game.tsx` marks itself with. */
function Board(): null {
  useMarkBoardShown();
  return null;
}

describe("R9582000 a Friends panel that fails on an outdated build", () => {
  it(
    "R9582000 an outdated build offers Reload in the menus and never over a board",
    async () => {
      serve(NEWER);
      const { rerender } = render(
        <>
          <ChallengeToast />
          <FriendsButton placement="rail" />
          <Guarded />
        </>,
      );
      await openFriends();
      const reload = await screen.findByTestId(friendsTestid.reload, undefined, SLOW);
      expect(screen.getByTestId(friendsTestid.loadFailed).textContent).toContain("just updated");
      expect(screen.queryByTestId(friendsTestid.loadRetry)).toBeNull();
      expect(reloadPage).not.toHaveBeenCalled();
      expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();

      // R1754000: the screen's unsaved work is asked about first, with the panel out of the question's way.
      fireEvent.click(reload);
      expect(await screen.findByTestId(leaveMatchTestid.dialog, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
      expect(reloadPage).not.toHaveBeenCalled();
      fireEvent.click(screen.getByTestId(leaveMatchTestid.leave));
      expect(reloadPage).toHaveBeenCalledTimes(1);

      // A board comes up: the same failure offers Try again alone.
      rerender(
        <>
          <ChallengeToast />
          <FriendsButton placement="rail" />
          <Board />
        </>,
      );
      await openFriends();
      await failedWords();
      // The build is read again for each failure; wait for that read to answer before looking.
      await act(async () => {
        await new Promise((done) => setTimeout(done, 0));
      });
      expect(screen.getByTestId(friendsTestid.loadRetry)).toBeInTheDocument();
      expect(screen.queryByTestId(friendsTestid.reload)).toBeNull();
      expect(reloadPage).toHaveBeenCalledTimes(1);
    },
    TEST_MS,
  );
});
