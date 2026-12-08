// Entry point and the route table. The client is a `PlayerView` renderer (CLAUDE.md rule 7, SPEC
// §10.8): this file picks a route, applies §9.4's gate once, and gets out of the way. Routing is a
// pathname switch on `usePathname()` (`net/navigate.ts`) because a redirect has to re-render.
//
// THE GATE IS UX, NOT SECURITY: the server enforces §9.4. `Gated` reads `GET /api/auth/me` and sends
// the browser to the screen that will work, in one place so there is one thing to change when §9.4
// grows a status. The same read says whether an active account owes the username prompt (R1435) or, first,
// the age check or agreement to the terms in force (R757000, R757001).
//
// NO DEAD ENDS (https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/5-sign-in.md, B40): every panel this file draws offers a way out. The
// landing (`routes/landing.tsx`) is imported statically: it is the first screen most visits see.
//
// ONE GATE PER SCREEN: each route's gate is keyed by its path, or React would reuse one instance, and
// the account it read, across in-app moves. It opens at once on the page's last answer only for an
// active account that owes nothing, and reads behind it (R2630000).
// The gate's answer is handed to `/invite`, `/decks` and `/play`, which read the account no second time (R3207003).
//
// ONE SOCKET PER SESSION (R194): the match screen is keyed by the token's provider session, so the
// gate's renewal keeps its socket (the new token waits for the next reconnect).
//
// Before the route switch runs, an emailed link is scrubbed from the address bar, on `/login` too, and
// one that landed anywhere else (Supabase's Site URL fallback) is handed to `/login` (R193); a room link
// on /play is kept for this tab (net/roomLink.ts), so the gate's way to /login cannot lose it (R767).
//
// A CRASH REACHES THE OWNERS (#3619): the boundary below, an uncaught error and an unhandled rejection each send
// one report (`net/clientErrors.ts`).
//
// THE QUEUE FOLLOWS THE PLAYER (R765): `useQueueFollow` (`net/liveGame.ts`) watches the account on
// every screen but `/play`, and takes a paired player to the game (`QueueFound`).
//
// THE ENGINE LOADS ALONGSIDE (#778): the landing, sign-in, reset, code and legal screens never call
// its module, the largest file the site serves (the build prints its `.br`'s size), so EngineGate
// holds only the other screens. The boot starts its download on every route at a low Fetch Priority
// (#4714, `startWasmLoad`), so the route's own chunks come first; `<Gated engine>` asks for it and
// the screen's code as its gate mounts (R2630001), sharing that download; EngineGate asks for the
// screen's code as it mounts too (R6058000), so a screen open to anyone never waits behind the module
// for it; intent toward a control starts them before the click (`routes/chunks.tsx`, #2116, R2116000).
//
// The presence heartbeat and the challenge toast (#936, B47, B57) are this file's, so neither waits
// on a screen's gate nor restarts with it. Ctrl+K opens the command menu (R2118000) on every menu
// screen, never over a board (`game/boardShown.ts`), keyed by the path so a move closes it.
//
// THE MENUS' SHELL (R3728000): every menu screen renders inside `MenuShell` (`shell/MenuShell.tsx`), its
// navigation, its status row and its friends drawer; a board's path, the series screen and the dev screens
// do not (`menuShellOn`). The shell stays mounted from one menu to the next, and the screen's boundary,
// keyed by the path, still remounts inside it.

import {
  Component,
  StrictMode,
  Suspense,
  useEffect,
  useState,
  type ErrorInfo,
  type ReactElement,
  type ReactNode,
} from "react";
import { createRoot } from "react-dom/client";

import { GATE_SLOW_NOTICE_SECONDS } from "@jackioh/server-config";
import { AccountError } from "./auth/AccountError.tsx";
import { adoptAuthRedirect, sessionIdFromToken } from "./auth/redirect.ts";
import { dropStaleSignUpConsent } from "./auth/consent.ts";
import ConsentPrompt from "./auth/ConsentPrompt.tsx";
import { shellTestid } from "./auth/testids.ts";
import UsernamePrompt from "./auth/UsernamePrompt.tsx";
import { useCardPicksAccountSync } from "./cards/cardPicksSync.ts";
import { useProficiencyAccountSync } from "./cards/proficiencySync.ts";
import { ViewerAccountCosmetics, ViewerFullArt } from "./cards/ownedFullArt.ts";
import { FullScreenArtHost } from "./cards/index.ts";
import { pageWake } from "./game/net.ts";
import { countLocaleVisit, initLocale, t, useLocale } from "./i18n/i18n.ts";
import { installClientErrorReports, isChunkLoadFailure, reportClientError } from "./net/clientErrors.ts";
import { useAccount, type Account } from "./net/gate.ts";
import { SITE_NAME, canonicalUrlFor, documentTitleFor } from "./net/head.ts";
import { useQueueFollow } from "./net/liveGame.ts";
import { adoptCoopLink, adoptRoomLink, readRoomLink, useKeptLinkOpensLobby } from "./net/roomLink.ts";
import { useSettingsAccountSync } from "./settings/accountSync.ts";
import {
  currentPath,
  dailyIdOf,
  duosIdOf,
  lobbyCodeOf,
  loginPath,
  matchIdOf,
  navigate,
  paths,
  seriesIdOf,
  usePathname,
  watchIdOf,
} from "./net/navigate.ts";
import { readSession } from "./net/session.ts";
import { checkForUpdate, noteReloadedEntry, readDeployedEntry, reloadPage, runningEntry } from "./net/update.ts";
import type { MeResponse } from "./net/api.ts";
import { ChallengeToast } from "./together/ChallengeToast.tsx";
import { LobbyInviteToast } from "./lobby/LobbyInviteToast.tsx";
import { NotificationToast } from "./inbox/NotificationToast.tsx";
import { usePresenceHeartbeat } from "./together/presence.ts";
import { watchCoopOf, watchFriendOf } from "./together/watchLink.ts";
// Static, not lazy: the gate's own panels offer "Sign out", which must work synchronously from a
// screen that failed to load anything else, so `auth/signOut.ts` is in the entry chunk on purpose
// while the account screen itself rides `routeChunks.account`.
import { signOut, signOutLabel, useSigningOut } from "./auth/signOut.ts";
import CommandMenu from "./routes/CommandMenu.tsx";
import { QueueFound } from "./routes/GameBanner.tsx";
import { routeChunks, startScreen, watchRouteIntent } from "./routes/chunks.tsx";
import { routeChunk } from "./routes/routeChunk.tsx";
import { ASSAULT_OPEN } from "./assault/config.ts";
import LandingRoute from "./routes/landing.tsx";
import { followInApp } from "./routes/nav.tsx";
import { readSettings } from "./settings/store.ts";
import { MenuShell, menuShellOn } from "./shell/MenuShell.tsx";
import { Skeleton, useShownAfterDelay, type SkeletonVariant } from "./skeleton/Skeleton.tsx";
import { loadSceneData, sceneDataReady } from "./cards/art/sceneLoader.ts";
import { loadCardTables } from "./cards/chinese.ts";
import { loadFlavour } from "./cards/flavour.ts";
import { loadWasm, startWasmLoad, wasmLoaded } from "./wasm/index.ts";

import "./index.css";
import "./auth/tavern.css";

const HotseatRoute = routeChunks.hotseat?.Screen ?? null;
const DevDuosRoute = routeChunks.duosDev?.Screen ?? null;
const FxGalleryRoute = routeChunks.fxGallery?.Screen ?? null;
const DuosRoute = routeChunks.duos.Screen;
const LobbyScreen = routeChunks.lobby.Screen;
const ReplaysRoute = routeChunks.replays.Screen;
const LoginRoute = routeChunks.login.Screen;
const ResetPasswordRoute = routeChunks.resetPassword.Screen;
const InviteRoute = routeChunks.invite.Screen;
const DecksRoute = routeChunks.decks.Screen;
const PlayRoute = routeChunks.play.Screen;
const MatchRoute = routeChunks.match.Screen;
const SeriesRoute = routeChunks.series.Screen;
const PracticeRoute = routeChunks.practice.Screen;
const DungeonRoute = routeChunks.dungeon.Screen;
const DungeonStatsRoute = routeChunks.dungeonStats.Screen;
// IA7: a dev or e2e build serves the Infinite Assault whatever ASSAULT_OPEN says; production since the release.
const AssaultRoute = ASSAULT_OPEN || import.meta.env.MODE !== "production" ? routeChunks.assault.Screen : null;
const PrivacyRoute = routeChunks.privacy.Screen;
const TermsRoute = routeChunks.terms.Screen;
const PurchasesRoute = routeChunks.purchases.Screen;
const CopyrightRoute = routeChunks.copyright.Screen;
const PatchNotesRoute = routeChunks.patchNotes.Screen;
const AlmanacRoute = routeChunks.almanac.Screen;
const LeaderboardRoute = routeChunks.leaderboard.Screen;
const CollectionRoute = routeChunks.collection.Screen;
const ShopRoute = routeChunks.shop.Screen;
const AccountRoute = routeChunks.account.Screen;
const StatsRoute = routeChunks.stats.Screen;
const TogetherRoute = routeChunks.together.Screen;
const DailyRoute = routeChunks.daily.Screen;
const DailyBoardRoute = routeChunks.dailyGame.Screen;
const WatchRoute = routeChunks.watch.Screen;

/** This file's chrome testids, kept in `auth/testids.ts` for Cypress and re-exported for existing imports. */
export { shellTestid };

/** The tab title and canonical link live in `net/head.ts`, so the build can name pages as the app does. */
export { SITE_NAME, canonicalUrlFor, documentTitleFor } from "./net/head.ts";

/** The stacked logo (public/brand, drawn by scripts/brand-logo.py) and its size, so its box is held before it loads. */
const SHELL_LOGO = { src: "/brand/jackioh-logo-stacked.svg", width: 1536, height: 1306 } as const;

/**
 * The frame every panel this file draws sits in: the logo over the tavern board, on the tavern's
 * wood (auth/tavern.css). Exported for the screens that wait the same way (the match screen before
 * its first view).
 */
export function ShellPanel({
  testId,
  shown = true,
  children,
}: {
  testId?: string;
  shown?: boolean;
  children: ReactNode;
}): ReactElement {
  return (
    <div className="app-shell tavern shell-panel" data-testid={testId} data-shown={shown ? "true" : "false"}>
      <h1 className="shell-panel__brand">
        <img className="shell-panel__logo" src={SHELL_LOGO.src} width={SHELL_LOGO.width} height={SHELL_LOGO.height} alt={SITE_NAME} />
      </h1>
      <section className="panel panel--auth">{children}</section>
    </div>
  );
}

/** "Home": back to the landing page, in place on a plain click and a real link otherwise. */
function HomeLink({ testId, label }: { testId: string; label?: string }): ReactElement {
  return (
    <a
      className="button-secondary"
      href={paths.landing}
      data-testid={testId}
      onClick={followInApp(paths.landing)}
    >
      {label ?? t("Home")}
    </a>
  );
}

/** "Sign out": `auth/signOut.ts` clears the device, revokes the session and reloads `/`. */
function SignOutButton(): ReactElement {
  const leaving = useSigningOut();
  return (
    <button
      type="button"
      data-testid={shellTestid.signOut}
      disabled={leaving}
      aria-busy={leaving}
      onClick={() => {
        signOut();
      }}
    >
      {signOutLabel(leaving)}
    </button>
  );
}

// #6061: the 404 screen's game rides its own chunk, so a first visit to a real route never fetches it.
// Both share one `import()`; the route's `Suspense` holds the panel while it arrives.
const importNotFound = () => import("./notfound/NotFoundPlay.tsx");
const GlitchPath = routeChunk(() => importNotFound().then((m) => ({ default: m.GlitchPath }))).Screen;
const NotFoundPlay = routeChunk(() => importNotFound().then((m) => ({ default: m.NotFoundPlay }))).Screen;

/**
 * A path the client serves nothing at. Said in a player's words; the path is shown, never followed.
 * #3119, R3119000: the path glitches and settles, a lost card says its line, three cards turn over into ways out.
 */
function NotFound({ path }: { path: string }): ReactElement {
  // Split around the path, so the sentence is one dictionary entry.
  const [nothingBefore = "", nothingAfter = ""] = t("There is nothing at {path}. The link may be wrong or out of date.").split(
    "{path}",
  );
  return (
    <ShellPanel testId={shellTestid.notFound}>
      <p className="notice">{t("That page doesn't exist.")}</p>
      <p className="auth-hint">
        {nothingBefore}
        <GlitchPath key={path} path={path} />
        {nothingAfter}
      </p>
      <NotFoundPlay key={path} path={path} />
      <div className="row">
        <HomeLink testId={shellTestid.notFoundHome} label={t("Back to the start")} />
      </div>
    </ShellPanel>
  );
}

export type LoadingProps = {
  what: string;
  slow?: boolean;
  /** The panel's own testid, for a screen that waits in it (the match screen's `match-connecting`). */
  testId?: string;
  /** More to say under the sentence: the match screen's connection line. */
  children?: ReactNode;
  /** #2115: draw a skeleton of this shape, the sentence its hidden status line. */
  skeleton?: SkeletonVariant;
};

/**
 * A holding panel. With `slow`, a wait past `GATE_SLOW_NOTICE_SECONDS` says why it may be slow (the
 * server's container stops when idle and the next request waits for it to start, apps/edge) and offers
 * the way out, so a server that never answers is not a trap.
 */
export function Loading({ what, slow = false, testId, children, skeleton }: LoadingProps): ReactElement {
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!slow) return;
    const timer = window.setTimeout(() => {
      setLate(true);
    }, GATE_SLOW_NOTICE_SECONDS * 1000);
    return () => {
      window.clearTimeout(timer);
    };
  }, [slow]);
  // #2108, R2108000: a wait drawn as a skeleton shows once it outlasts SKELETON_DELAY_MS, and a
  // sentence that waits on nothing shows at once.
  const waited = useShownAfterDelay();

  return (
    <ShellPanel {...(testId === undefined ? {} : { testId })} shown={skeleton === undefined || waited}>
      {skeleton === undefined ? (
        <p className="notice shell-panel__loading" data-testid={shellTestid.loading} role="status">
          {t(what)}
        </p>
      ) : (
        <Skeleton variant={skeleton} label={t(what)} testId={shellTestid.loading} />
      )}
      {children}
      {late ? (
        <>
          <p className="notice" data-testid={shellTestid.slow}>
            {t("This is taking a while. The server may be waking up, which can take up to a minute.")}
          </p>
          <div className="row">
            <HomeLink testId={shellTestid.home} />
            {readSession() === null ? null : <SignOutButton />}
          </div>
        </>
      ) : null}
    </ShellPanel>
  );
}

/** The gate's error panel: the sentence, and the three ways on. A stated wait holds the retry. */
function GateError({ account }: { account: Extract<Account, { kind: "error" }> }): ReactElement {
  return (
    <ShellPanel>
      <AccountError
        message={account.message}
        retryAfterMs={account.retryAfterMs}
        onRetry={() => {
          account.retry?.();
        }}
        testId={shellTestid.error}
        retryTestId={shellTestid.retry}
      >
        <HomeLink testId={shellTestid.home} />
        <SignOutButton />
      </AccountError>
    </ShellPanel>
  );
}

/**
 * A screen whose code could not be loaded: a lazy chunk fails on a flaky network, and after every deploy
 * for a tab left open (the old hashed file is gone). Without this the root would unmount to a blank page.
 * A reload fetches the current build.
 */
type LoadFailedState = { failed: boolean; updated: boolean };

export class RouteErrorBoundary extends Component<{ children: ReactNode }, LoadFailedState> {
  override state: LoadFailedState = { failed: false, updated: false };

  static getDerivedStateFromError(): LoadFailedState {
    return { failed: true, updated: false };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    // Kept for whoever opens the console; the player gets the panel below.
    console.error("A screen failed to load", error, info.componentStack);
    // #3619: and to the owners, unless it is a lazy chunk that failed (the panel below covers that).
    reportClientError("boundary", error);
    // R4605000: a chunk that failed on a stale build reloads once into the new one instead of
    // blaming the connection. A second failure for the same entry, or the same build, keeps the panel.
    if (isChunkLoadFailure(error)) {
      void (async () => {
        const deployed = await readDeployedEntry();
        const running = runningEntry();
        if (deployed === null || running === null || deployed === running) return;
        if (noteReloadedEntry(deployed)) return;
        this.setState({ failed: true, updated: true });
        reloadPage();
      })();
    }
  }

  override render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    if (this.state.updated) {
      return (
        <ShellPanel testId={shellTestid.loadFailed}>
          <p className="notice" role="alert">
            {t("JackiOh was just updated. Loading the new version…")}
          </p>
        </ShellPanel>
      );
    }
    return (
      <ShellPanel testId={shellTestid.loadFailed}>
        <p className="notice" role="alert">
          {t("This screen didn't load. Check your connection, then reload the page.")}
        </p>
        <div className="row">
          <button
            type="button"
            className="button-primary"
            data-testid={shellTestid.reload}
            onClick={() => {
              window.location.reload();
            }}
          >
            {t("Reload")}
          </button>
          <a className="button-secondary" href={paths.landing} data-testid={shellTestid.loadFailedHome}>
            {t("Home")}
          </a>
        </div>
      </ShellPanel>
    );
  }
}

// The engine's module (#778)

type EngineLoad = "loading" | "ready" | "failed";

/**
 * Holds a screen that calls the engine until its module is in. A module that did not arrive gets a panel
 * whose retry asks `loadWasm()` again in place: a failed download is not cached (`wasm/index.ts`).
 * #4180, R1301: the Chinese card tables load beside the module, best-effort, so a tables-chunk
 * failure never bricks a gated screen: readiness is the module alone, and a flagged view's card
 * falls back to English until the tables arrive. #4222: the scene tables load beside the module too,
 * and the gate waits for both, failing closed to this panel on a scene-chunk failure: a painter
 * fallback would draw the wrong picture and cache it.
 */
function EngineGate({ children }: { children: ReactNode }): ReactElement {
  const [load, setLoad] = useState<EngineLoad>(() => (wasmLoaded() && sceneDataReady() ? "ready" : "loading"));
  useEffect(() => {
    if (load !== "loading") return;
    let live = true;
    // R6058000: the screen's own code is asked for beside the module, not once the module is in. A
    // screen open to anyone (`/practice`, the Almanac) has no account gate to start it (R2630001), and
    // drawn only once this gate is ready, its chunk waited behind the largest file the site serves.
    // The import is the one the screen makes anyway (`routeChunk`), so nothing is fetched twice.
    startScreen(currentPath(), false);
    void Promise.all([loadWasm(), loadSceneData()]).then(
      () => {
        if (live) setLoad("ready");
      },
      (cause: unknown) => {
        if (!live) return;
        console.error("the engine's WebAssembly module or the scene tables did not load", cause);
        setLoad("failed");
      },
    );
    void loadCardTables().then(
      () => undefined,
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [load]);

  if (load === "loading") return <Loading what="Loading…" slow skeleton="panel" testId={shellTestid.engineLoading} />;
  if (load === "failed") {
    return (
      <ShellPanel testId={shellTestid.engineFailed}>
        <p className="notice" role="alert">
          {t("The game didn't load. Check your connection, then try again.")}
        </p>
        <div className="row">
          <button
            type="button"
            className="button-primary"
            data-testid={shellTestid.retry}
            onClick={() => {
              setLoad("loading");
            }}
          >
            {t("Try again")}
          </button>
          <HomeLink testId={shellTestid.home} />
          {readSession() === null ? null : <SignOutButton />}
        </div>
      </ShellPanel>
    );
  }
  return <>{children}</>;
}

// The gate (SPEC §9.4)

export type ReadyAccount = { token: string; me: MeResponse };

export type GatedProps = {
  /** `/invite`, the one screen a pending account may see, opens to both statuses; all else is `active`-only. */
  allowPending?: boolean;
  /**
   * R757001: `/account` opens whether or not the account owes the consent screen, so a player who
   * will not agree can still delete their account or sign out there.
   */
  consentExempt?: boolean;
  /**
   * R2630001: the screen calls the engine (its children open with `EngineGate`), so the gate asks for
   * the engine's module as it mounts, beside `/api/auth/me`, along with the screen's own code.
   */
  engine?: boolean;
  children: (account: ReadyAccount) => ReactElement;
};

export function redirectFor(account: Account, allowPending: boolean): string | null {
  if (account.kind === "anonymous") {
    // A renewal the provider refused (R194) ended the session, and the sign-in screen says so.
    // The reason is the only thing ever put in that query (`loginPath`), never a destination.
    return account.reason === "expired" ? loginPath({ reason: "expired" }) : paths.login;
  }
  if (account.kind === "ready" && account.me.profile.status === "pending" && !allowPending) {
    return paths.invite;
  }
  return null;
}

/**
 * R1435: the profiles this page has let past the username prompt: one a gated screen was shown to while
 * active, and one that answered the prompt here. Page-wide, since each route mounts a gate of its own whose
 * state would forget it. A pending account's `/invite` screen does not count, so the prompt follows it.
 */
const usernamePromptPassed = new Set<string>();

/**
 * R757000, R757001: the profiles that answered the consent screen on this page. The answer counts
 * at once, as the username prompt's does, whatever the re-read after it finds.
 */
const consentAnswered = new Set<string>();

/** Test seam: a new page, which has let no profile past either prompt yet. */
export function resetUsernamePromptForTests(): void {
  usernamePromptPassed.clear();
  consentAnswered.clear();
}

export function Gated({ allowPending = false, consentExempt = false, engine = false, children }: GatedProps): ReactElement {
  const account = useAccount();
  // R2630001: the screen's code, and the engine when it calls it, start beside the account read
  // (whose effect `useAccount` has already queued), not once it answers; with no session the gate
  // sends the player to sign in, so nothing starts. Keyed by path, a gate mounts once per screen.
  useEffect(() => {
    if (readSession() !== null) startScreen(currentPath(), engine);
  }, [engine]);
  // R757001: this gate has shown its screen to an active account that owed nothing. A later read
  // that finds the terms owed (they changed while the player was here) leaves the screen up, and
  // the next screen asks. Per gate, since each screen mounts its own (ONE GATE PER SCREEN).
  const [screenShown] = useState(() => new Set<string>());
  // R634: an active account's game settings are kept level with this device's, on every gated screen.
  useSettingsAccountSync(account);
  // R1834000: and its picks of each card, which live on the account, the device's being their cache.
  useCardPicksAccountSync(account);
  // R3013001: and its card proficiency, which only the account holds, and the stamp each card wears.
  useProficiencyAccountSync(account);
  // R767, R3730006: a link kept through the sign-in opens its lobby once this account is active.
  useKeptLinkOpensLobby(account);
  const target = redirectFor(account, allowPending);
  // R1435: renders the gate again once the prompt is answered here, since the page-wide set above
  // renders nothing by changing.
  const [, setAnswered] = useState(0);

  // In an effect, never during render: `navigate` dispatches an event that re-renders every
  // `usePathname` subscriber, which would be an update during this render.
  useEffect(() => {
    if (target === null) return;
    navigate(target, { replace: true });
  }, [target]);

  if (account.kind === "loading") return <Loading what="Checking your account…" slow skeleton="panel" />;
  if (account.kind === "anonymous") return <Loading what="Sign in to continue." />;
  if (account.kind === "error") return <GateError account={account} />;

  const status = account.me.profile.status;
  if (status === "pending" && !allowPending) return <Loading what="Redeem an invite code first." />;
  if (status === "banned") {
    // Not in SPEC, and no R-row: §9.4 names a screen for two of its three statuses. This is a terminal
    // message, not a decision: the server already refuses a banned account at every door (R145).
    return (
      <ShellPanel>
        <p className="notice" data-testid={shellTestid.error} role="alert">
          {t("This account is banned.")}
        </p>
        <div className="row">
          <HomeLink testId={shellTestid.home} />
          <SignOutButton />
        </div>
      </ShellPanel>
    );
  }
  // R1435: an active account owes the username prompt until it picks or skips, and meets it before
  // any gated screen; a server that sends no `username` owes none. Never while the account is in a
  // match or a Conquest series: a reload mid-game opens the board on a new page, and the prompt waits
  // for the next sign-in.
  const profileId = account.me.profile.id;
  const playing = account.me.currentMatchId !== null || (account.me.currentSeriesId ?? null) !== null;
  // R757000, R757001: an account owing the age check or agreement to the terms in force meets the
  // consent screen first, a pending one before the code screen, whose redemption the server refuses
  // until it is answered.
  const consentOwed = account.me.ageCheckOwed === true || account.me.termsOwed === true;
  if (
    consentOwed &&
    !consentExempt &&
    !playing &&
    !consentAnswered.has(profileId) &&
    !(status === "active" && screenShown.has(profileId))
  ) {
    return (
      <ConsentPrompt
        token={account.token}
        me={account.me}
        onAnswered={() => {
          consentAnswered.add(profileId);
          setAnswered((count) => count + 1);
        }}
      />
    );
  }
  if (
    status === "active" &&
    account.me.username?.promptOwed === true &&
    !playing &&
    !usernamePromptPassed.has(profileId)
  ) {
    return (
      <UsernamePrompt
        token={account.token}
        name={account.me.username.name}
        onAnswered={() => {
          usernamePromptPassed.add(profileId);
          setAnswered((count) => count + 1);
        }}
      />
    );
  }
  // Remembered from the render itself, so the screen's first render already counts. Adding a member
  // the set may hold already is the same however often React renders this.
  if (status === "active") {
    usernamePromptPassed.add(profileId);
    screenShown.add(profileId);
  }

  // R1313000: the screen's own copies print the full arts the account owns, once ownership decides;
  // a pending account owns none and reads nothing. R1833000: and its pickers and the viewer's side
  // offer and wear the account cosmetics it owns.
  const ownershipToken = status === "active" ? account.token : null;
  return (
    <ViewerFullArt token={ownershipToken}>
      <ViewerAccountCosmetics token={ownershipToken}>{children({ token: account.token, me: account.me })}</ViewerAccountCosmetics>
    </ViewerFullArt>
  );
}

// The tab title and the canonical link

/**
 * Every route is served from one index.html, so a static canonical link would point every route at `/`.
 * The one `<link rel="canonical">` is kept here, following the path, and removed on a missing page.
 */
function useDocumentHead(path: string): void {
  // The tab title is in the reader's language and follows a switch (#711).
  const locale = useLocale();
  useEffect(() => {
    document.title = documentTitleFor(path);
    const href = canonicalUrlFor(path);
    let link = document.head.querySelector<HTMLLinkElement>('link[rel="canonical"]');
    if (href === null) {
      link?.remove();
      return;
    }
    if (link === null) {
      link = document.createElement("link");
      link.rel = "canonical";
      document.head.append(link);
    }
    link.href = href;
  }, [path, locale]);
}

// The route table

/**
 * The provider session a token belongs to (its `session_id` claim), else the token itself (the
 * end-to-end fixtures name none, and never renew). See ONE SOCKET PER SESSION above.
 */
function sessionKeyOf(token: string): string {
  return sessionIdFromToken(token) ?? token;
}

export function App(): ReactElement {
  // The whole tree redraws in the new language when the reader switches (#711): the screens' `t()`
  // calls run again, and nothing below remounts, so a match in progress keeps its socket.
  useLocale();
  // Before the first read of the path, on any path (`/login`'s screen is a lazy chunk that may fail to
  // load): an emailed link is scrubbed, and one that landed elsewhere (Supabase's Site URL fallback)
  // moved to `/login` (R193).
  useState(() => adoptAuthRedirect(paths.login));
  // R767: a room link leaves the address bar and waits in this tab before the gate can send a signed-out visitor to sign in.
  useState(adoptRoomLink);
  // R2094000: a co-op link does the same for /together.
  useState(adoptCoopLink);
  const path = usePathname();
  useDocumentHead(path);
  // R765: a pairing finds the player on any screen; see THE QUEUE FOLLOWS THE PLAYER above.
  const found = useQueueFollow(path);
  // #936: see FRIENDS FIND THE PLAYER ANYWHERE above. Read at every render, so a sign-in in this page
  // (which moves to another path) starts both.
  const signedIn = readSession() !== null;
  usePresenceHeartbeat(signedIn);
  // R2116000: see SCREEN CODE ON INTENT above.
  useEffect(() => watchRouteIntent(document), []);

  // #778: every screen but the engine-free ones (the signed-out Play hub among them, R1578000) waits in EngineGate, inside the account gate so its redirects do not wait.
  const route = ((): ReactElement => {
    if (path === paths.landing) return <LandingRoute />;
    if (path === paths.login) return <LoginRoute />;
    if (path === paths.resetPassword) return <ResetPasswordRoute />;
    // `key={path}` on every gate: see ONE GATE PER SCREEN above.
    // The gate's own read of the account is handed down, so the code screen does not read it twice.
    if (path === paths.invite) {
      return <Gated key={path} allowPending>{(account) => <InviteRoute account={account} />}</Gated>;
    }
    if (path === paths.decks) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <DecksRoute account={account} />
            </EngineGate>
          )}
        </Gated>
      );
    }
    if (path === paths.play) {
      // R1578000: the hub is every mode's front door, so a visitor with no account sees it too, its
      // online panel a sign-in. A room link waits through the sign-in (R767), and a stored session,
      // even a stale one, still meets the gate.
      if (!signedIn && readRoomLink() === null) return <PlayRoute token={null} />;
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <PlayRoute token={account.token} me={account.me} />
            </EngineGate>
          )}
        </Gated>
      );
    }
    // `allowPending`: a pending account still has an email, a status and a way to sign out,
    // and being unable to sign out of the screen that tells you to redeem a code is the trap
    // this route exists to remove.
    if (path === paths.account) {
      return (
        <Gated key={path} allowPending consentExempt engine>
          {(account) => (
            <EngineGate>
              <AccountRoute token={account.token} me={account.me} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    if (path === paths.practice) {
      return (
        <EngineGate>
          <PracticeRoute />
        </EngineGate>
      );
    }
    // #2705: the Dungeon run's Sandbox is offline and open to anyone, so, as practice, it has no gate.
    if (path === paths.dungeon) {
      return (
        <EngineGate>
          <DungeonRoute />
        </EngineGate>
      );
    }
    if (path === paths.dungeonStats) {
      return (
        <EngineGate>
          <DungeonStatsRoute />
        </EngineGate>
      );
    }
    // #4581: the Infinite Assault is offline and open to anyone, as practice and the Dungeon run are.
    if (path === paths.assault) {
      if (AssaultRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <AssaultRoute />
        </EngineGate>
      );
    }
    if (path === paths.leaderboard) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <LeaderboardRoute token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }
    if (path === paths.collection) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <CollectionRoute token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }
    // #1577: the shop reads only the server's projections, never the engine, so no EngineGate.
    if (path === paths.shop) {
      return (
        <Gated key={path}>
          {(account) => <ShopRoute token={account.token} />}
        </Gated>
      );
    }
    if (path === paths.privacy) return <PrivacyRoute />;
    if (path === paths.terms) return <TermsRoute />;
    // R1665000: the page is public, its disclaimer anyone's; with a session it reads the odds and the account's counters itself.
    if (path === paths.purchases) return <PurchasesRoute />;
    if (path === paths.copyright) return <CopyrightRoute />;
    // R388: the patch history is public, like the catalog it records.
    if (path === paths.patchNotes) {
      return (
        <EngineGate>
          <PatchNotesRoute />
        </EngineGate>
      );
    }
    // R630: the Card Almanac is public, like the catalog it shows.
    if (path === paths.almanac) {
      return (
        <EngineGate>
          <AlmanacRoute />
        </EngineGate>
      );
    }
    // R768000: the recent games: the device's practice games for anyone, the account's online ones signed in.
    if (path === paths.replays) {
      return <ReplaysRoute />;
    }
    // R654: public statistics page is public, like the almanac.
    if (path === paths.stats) {
      return (
        <EngineGate>
          <StatsRoute />
        </EngineGate>
      );
    }
    // #936 B54: Play together asks for an active account the way `/play` does.
    if (path === paths.together) {
      return (
        <Gated key={path} engine>
          {() => (
            <EngineGate>
              <TogetherRoute />
            </EngineGate>
          )}
        </Gated>
      );
    }

    // #3727: daily games ask for an active account the way Play together does.
    if (path === paths.daily) {
      return (
        <Gated key={path} engine>
          {() => (
            <EngineGate>
              <DailyRoute />
            </EngineGate>
          )}
        </Gated>
      );
    }
    const dailyId = dailyIdOf(path);
    if (dailyId !== null) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <DailyBoardRoute key={sessionKeyOf(account.token)} matchId={dailyId} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    const matchId = matchIdOf(path);
    if (matchId !== null) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <MatchRoute key={sessionKeyOf(account.token)} matchId={matchId} token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    // R338: the Conquest series screen, behind the same gate as the board it leads to.
    const seriesId = seriesIdOf(path);
    if (seriesId !== null) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <SeriesRoute seriesId={seriesId} token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    // #936 B50: a friend's live game, watched from their seat; the friend rides on `?friend=`, and a
    // co-op game on `&coop=1` (R2881000).
    const watchId = watchIdOf(path);
    if (watchId !== null) {
      const friendId = watchFriendOf(window.location.search);
      const coop = watchCoopOf(window.location.search);
      return (
        <Gated key={path} engine>
          {() => (
            <EngineGate>
              <WatchRoute key={coop ? `${friendId}:coop` : friendId} matchId={watchId} friendId={friendId} coop={coop} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    // R3730000: a private lobby, 1v1 or co-op, behind the gate; a signed-out visitor's code waits through the sign-in (R3730006).
    const lobbyCode = lobbyCodeOf(path);
    if (lobbyCode !== null) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <LobbyScreen key={sessionKeyOf(account.token)} token={account.token} code={lobbyCode.toUpperCase()} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    // #936: a Duos co-op match, behind the same gate as a match; its socket carries the gate's token (R1115000).
    const duosId = duosIdOf(path);
    if (duosId !== null) {
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              <DuosRoute key={sessionKeyOf(account.token)} matchId={duosId} token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    if (path === paths.hotseat) {
      if (HotseatRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <HotseatRoute />
        </EngineGate>
      );
    }
    if (path === paths.duosDev) {
      if (DevDuosRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <DevDuosRoute />
        </EngineGate>
      );
    }
    // R2784000: the motif gallery plays fixture events on a fixture board, so it never calls the engine.
    if (path === paths.fxGallery) {
      if (FxGalleryRoute === null) return <NotFound path={path} />;
      return <FxGalleryRoute />;
    }
    return <NotFound path={path} />;
  })();

  // Keyed by the path, so moving to another screen clears a failed load's panel.
  const boundary = (
    <RouteErrorBoundary key={path}>
      <Suspense fallback={<Loading what="Loading…" slow skeleton="panel" />}>{route}</Suspense>
    </RouteErrorBoundary>
  );
  return (
    <>
      {/* R3728000: see THE MENUS' SHELL above. */}
      {menuShellOn(path) ? <MenuShell path={path}>{boundary}</MenuShell> : boundary}
      <QueueFound game={found} />
      {signedIn ? <ChallengeToast /> : null}
      {signedIn ? <LobbyInviteToast /> : null}
      {/* R4039001: the newest row of the notification feed, and its desktop notification. */}
      {signedIn ? <NotificationToast /> : null}
      {/* Keyed by the path, so a move closes it; its own key, as the boundary above holds `path`. */}
      <CommandMenu key={`command-menu:${path}`} path={path} />
      <FullScreenArtHost />
    </>
  );
}

/**
 * `index.html` loads this module as its only script, so the mount is a module side effect. The engine is
 * WebAssembly (docs/v0.3.0/SURFACE.md §10.3). Vitest imports the module to reach `App`, and a second React
 * root would duplicate every `/api/auth/me` round trip; `MODE` is `"test"` only under vitest.
 */
if (import.meta.env.MODE !== "test") {
  const host = document.getElementById("root");
  if (host === null) throw new Error("index.html is missing #root");

  // #3619: an uncaught error or an unhandled rejection reaches the owners, as the boundary's does.
  installClientErrorReports();
  // R4605000: a tab left open across a deploy notices the next build when it wakes: the next
  // menu move then loads it (net/navigate.ts `go`). Wired here, not in `net/update.ts`, which
  // `net/navigate.ts` reads and the build's config chain bundles without the `@jackioh/*` aliases.
  pageWake(() => {
    void checkForUpdate();
  });
  // The settings store's first read puts `data-reduce-motion` on <html> (index.css), so the player's
  // "Reduce motion" holds from the first paint of every screen, not only once a board has read it.
  readSettings();
  // R757000: a sign-up's held birth answer past its time leaves this browser.
  dropStaleSignUpConsent();
  // The language's dictionary is in before the first paint, so a Chinese reader never sees English flash by (#711).
  // R1916000: one more boot on this device's language.
  countLocaleVisit();
  const localeReady = initLocale();
  // #778: see THE ENGINE LOADS ALONGSIDE above. #4222: the scene tables start beside it, so the
  // first cards wait on both in `EngineGate` and `useEngineReady`, never on the entry chunk's bytes.
  // #4435: the flavour sidecar starts beside it too, best-effort, as the Chinese card tables do (#4180):
  // no screen waits on it, and a failed load shows no flavour and breaks nothing. #4714: the module's download asks
  // for a low priority, so it never competes with the route's own chunks, and the cosmetic offers start with
  // the scene tables (`loadSceneData`).
  startWasmLoad();
  void loadSceneData().catch(() => undefined);
  void loadFlavour().catch(() => undefined);
  void localeReady.then(() => {
    createRoot(host).render(
      <StrictMode>
        <App />
      </StrictMode>,
    );
  });
  // Polish 2: UI ticks and the audio unlock on every screen, off the first paint (audio/appAudio.ts).
  void import("./audio/appAudio.ts").then((audio) => audio.retainAppAudio());
  // #4428: the sound-effect recipes start beside the page-wide sound, off the first paint, without
  // waiting on the WebAssembly module; the engine's `unlock()` is the backstop on the first gesture.
  void import("./audio/sfxLoader.ts").then((sfx) => sfx.loadSfx()).catch(() => undefined);
}
