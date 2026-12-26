// The client's router (#1756): a link or a redirect to another screen opens it at the top, while the
// browser's Back and Forward, which restore the position themselves, are left to the browser.

import { createElement, type ReactElement } from "react";
import { act, render, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useMarkBoardShown } from "../game/boardShown.ts";
import {
  chinesePathOf,
  currentPath,
  dropChinesePrefix,
  guardLeaving,
  holdPrefixTo,
  isChineseAddress,
  loginPath,
  navigate,
  paths,
  playSoloPath,
  replayPath,
  usePathname,
  wantedReplay,
} from "./navigate.ts";
import { BackLayer } from "./backLayers.ts";
import { UPDATE_CHECK_MIN_MS, checkForUpdate, fullLoadPage, resetUpdateForTests } from "./update.ts";
import { traverse } from "../test/flush.ts";

// jsdom's `location.assign` and `location.replace` are non-writable own properties, so the full
// load a move becomes with an update waiting is watched through this seam instead.
vi.mock("./update.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./update.ts")>();
  return { ...actual, fullLoadPage: vi.fn() };
});

const fullLoad = vi.mocked(fullLoadPage);

/** The pathname the page was at when each `window.scrollTo` ran. */
let scrolledAt: string[] = [];

beforeEach(() => {
  window.history.replaceState(null, "", paths.collection);
  scrolledAt = [];
  vi.spyOn(window, "scrollTo").mockImplementation(() => {
    scrolledAt.push(window.location.pathname);
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  resetUpdateForTests();
  document.body.replaceChildren();
  document.head.querySelectorAll('script[type="module"]').forEach((el) => el.remove());
});

describe("#1756 navigate opens a new screen at the top", () => {
  it("a link to another screen scrolls the window to the top once, after the push", () => {
    navigate(paths.replays);
    expect(window.location.pathname).toBe(paths.replays);
    expect(window.scrollTo).toHaveBeenCalledWith(0, 0);
    // After the push, so the entry left behind keeps its own position for Back.
    expect(scrolledAt).toEqual([paths.replays]);
  });

  it("a redirect to another screen scrolls to the top too", () => {
    navigate(loginPath({ reason: "expired" }), { replace: true });
    expect(window.location.pathname).toBe(paths.login);
    expect(scrolledAt).toEqual([paths.login]);
  });

  it("a change of the query alone keeps the scroll, as the Collection's sections do", () => {
    navigate(paths.collectionSection("cards"));
    expect(window.location.search).toBe("?section=cards");
    window.history.replaceState(null, "", paths.almanac);
    navigate(`${paths.almanac}?card=core-t-rush`, { replace: true });
    expect(window.location.search).toBe("?card=core-t-rush");
    navigate(paths.almanac, { replace: true });
    expect(scrolledAt).toEqual([]);
  });

  it("R9231000 opening and closing a card's address keeps the scroll", () => {
    window.history.replaceState(null, "", paths.almanac);
    navigate(paths.almanacCard("core-001"), { replace: true });
    navigate(paths.almanacCard("core-002"));
    expect(window.location.pathname).toBe("/almanac/core-002");
    navigate(paths.almanac, { replace: true });
    expect(scrolledAt).toEqual([]);
    // Another screen still opens at the top, from a card's address too.
    navigate(paths.almanacCard("core-001"));
    navigate(paths.stats);
    expect(scrolledAt).toEqual([paths.stats]);
  });

  it("a navigation to where the page already is scrolls nothing", () => {
    navigate(paths.collection);
    expect(scrolledAt).toEqual([]);
  });

  it("leaves an element's own scroll alone, as the log's, the chat's and a panel's", () => {
    const list = document.createElement("div");
    document.body.append(list);
    list.scrollTop = 40;
    navigate(paths.replays);
    expect(list.scrollTop).toBe(40);
  });

  it("Back and Forward re-render the route and never scroll: the browser restores the position", async () => {
    const { result } = renderHook(() => usePathname());
    act(() => {
      navigate(paths.replays);
    });
    expect(result.current).toBe(paths.replays);

    await traverse(() => window.history.back());
    expect(result.current).toBe(paths.collection);
    await traverse(() => window.history.forward());
    expect(result.current).toBe(paths.replays);
    expect(scrolledAt).toEqual([paths.replays]);
  });
});

describe("R4742000 a target with a fragment", () => {
  it("R4742000 playSoloPath is the Play hub's Solo anchor, and a move to it lands on /play with the fragment, scrolled to the top once", () => {
    expect(playSoloPath()).toBe("/play#solo");
    navigate(playSoloPath());
    expect(window.location.pathname).toBe(paths.play);
    expect(window.location.hash).toBe("#solo");
    expect(window.location.search).toBe("");
    expect(scrolledAt).toEqual([paths.play]);
  });

  it("R4742000 a move to the fragment the page already has stacks no entry, while a plain target at the same screen is the same address as before", () => {
    navigate(playSoloPath());
    const entries = window.history.length;
    expect(navigate(playSoloPath())).toBe(true);
    expect(navigate(paths.play)).toBe(true);
    expect(window.history.length).toBe(entries);
    expect(window.location.hash).toBe("#solo");
    // The same screen with the fragment added is a move: one more entry, no scroll to the top.
    window.history.replaceState(null, "", paths.play);
    scrolledAt = [];
    navigate(playSoloPath());
    expect(window.location.hash).toBe("#solo");
    expect(window.history.length).toBe(entries + 1);
    expect(scrolledAt).toEqual([]);
  });
});

function BoardProbe(): ReactElement | null {
  useMarkBoardShown();
  return null;
}

describe("R4605000 an update waiting", () => {
  const RUNNING = "/assets/index-old.js";
  const NEWER = "/assets/index-new.js";

  /** A stale tab, through the tested path: the deployed entry is newer than the running one. */
  async function waitForUpdate(): Promise<void> {
    const script = document.createElement("script");
    script.type = "module";
    script.src = RUNNING;
    document.head.append(script);
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        ok: true,
        json: async () => ({ entry: NEWER }),
      })),
    );
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(true);
  }

  it("R4605000 a menu move with an update waiting loads the target page", async () => {
    await waitForUpdate();
    navigate(paths.shop);
    expect(fullLoad).toHaveBeenCalledWith(paths.shop, false);
    expect(fullLoad).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe(paths.collection);
  });

  it("R4605000 a replace move with an update waiting replaces the page", async () => {
    await waitForUpdate();
    navigate(paths.shop, { replace: true });
    expect(fullLoad).toHaveBeenCalledWith(paths.shop, true);
    expect(fullLoad).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe(paths.collection);
  });

  it("R4605000 with no update waiting a move stays in place", async () => {
    navigate(paths.shop);
    expect(fullLoad).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe(paths.shop);
  });

  it("R4605000 with an update waiting but a board up the move stays in place", async () => {
    await waitForUpdate();
    let unmount = (): void => undefined;
    await act(async () => {
      ({ unmount } = render(createElement(BoardProbe)));
    });
    try {
      navigate(paths.shop);
      expect(fullLoad).not.toHaveBeenCalled();
      expect(window.location.pathname).toBe(paths.shop);
    } finally {
      act(() => {
        unmount();
      });
    }
  });

  it("R4605000 the leave guard holds the move before any full load", async () => {
    await waitForUpdate();
    const held: (() => void)[] = [];
    const release = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      expect(navigate(paths.shop)).toBe(false);
      expect(fullLoad).not.toHaveBeenCalled();
      expect(window.location.pathname).toBe(paths.collection);
      held[0]?.();
      expect(fullLoad).toHaveBeenCalledWith(paths.shop, false);
    } finally {
      release();
    }
  });
});

describe("R9056000 the link to one replay", () => {
  it("R9056000 replayPath names one match on /replays, encoded, and wantedReplay reads it back; none or empty is null", () => {
    expect(replayPath("m-1")).toBe("/replays?match=m-1");
    const odd = "a b&c=d#e";
    const path = replayPath(odd);
    expect(path).toBe(`${paths.replays}?match=${encodeURIComponent(odd)}`);
    expect(wantedReplay(path.slice(path.indexOf("?")))).toBe(odd);
    expect(wantedReplay("")).toBeNull();
    expect(wantedReplay("?match=")).toBeNull();
    expect(wantedReplay("?other=m-1")).toBeNull();
  });
});

describe("R9232000 the Chinese prefix", () => {
  it("R9232000 reads a prefixed address as its plain path only where a twin exists", () => {
    for (const [address, path, chinese] of [
      ["/zh-cn", "/", true],
      ["/zh-cn/", "/", true],
      ["/zh-cn/practice", "/practice", true],
      ["/zh-cn/almanac/core-001", "/almanac/core-001", true],
      ["/zh-cn/decks", "/zh-cn/decks", false],
      ["/zh-cn/privacy", "/zh-cn/privacy", false],
      ["/zh-CN/practice", "/zh-CN/practice", false],
      ["/fr/practice", "/fr/practice", false],
      ["/zh-cnx/practice", "/zh-cnx/practice", false],
      ["/practice", "/practice", false],
    ] as const) {
      window.history.replaceState(null, "", address);
      expect(currentPath(), address).toBe(path);
      expect(isChineseAddress(), address).toBe(chinese);
    }
    expect(chinesePathOf("/")).toBe("/zh-cn");
    expect(chinesePathOf("/practice")).toBe("/zh-cn/practice");
  });

  it("R9232000 dropping the prefix keeps the query and fragment, and tells no screen of a move", () => {
    window.history.replaceState(null, "", "/zh-cn/practice?deck=saved:1#solo");
    const { result, unmount } = renderHook(() => usePathname());
    const length = window.history.length;
    act(() => {
      dropChinesePrefix();
    });
    expect(`${window.location.pathname}${window.location.search}${window.location.hash}`).toBe("/practice?deck=saved:1#solo");
    expect(window.history.length).toBe(length);
    expect(result.current).toBe(paths.practice);
    unmount();
  });

  it("R9232000 dropping the prefix moves a held leave guard's address, so a held Back keeps the plain one", async () => {
    window.history.replaceState(null, "", "/zh-cn/practice");
    window.history.pushState(null, "", "/zh-cn/tutorial");
    const release = holdPrefixTo(() => false);
    const { unmount } = renderHook(() => usePathname());
    const held: (() => void)[] = [];
    const stop = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      dropChinesePrefix();
      expect(window.location.pathname).toBe(paths.tutorial);
      await traverse(() => {
        window.history.back();
      });
      expect(held).toHaveLength(1);
      expect(window.location.pathname).toBe(paths.tutorial);
      const length = window.history.length;
      await traverse(() => {
        held[0]?.();
      });
      // The held move goes through, onto the earlier entry, which loses its prefix too, and is not pushed again.
      expect(window.location.pathname).toBe(paths.practice);
      expect(window.history.length).toBe(length);
    } finally {
      stop();
      release();
      unmount();
    }
  });

  it("R9232000 dropping the prefix leaves an open overlay's Back closing it", async () => {
    window.history.replaceState(null, "", "/zh-cn/practice");
    const close = vi.fn();
    const { unmount } = render(createElement(BackLayer, { onClose: close }));
    dropChinesePrefix();
    expect(window.location.pathname).toBe(paths.practice);
    await traverse(() => {
      window.history.back();
    });
    expect(close).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe(paths.practice);
    unmount();
  });
});
