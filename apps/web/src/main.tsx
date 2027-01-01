// Entry point and the route table. The client is a `PlayerView` renderer (rule 7, §10.8): this file picks a route, applies §9.4's gate once,
// and gets out of the way. Routing is a pathname switch on `usePathname()` (`net/navigate.ts`) because a redirect has to re-render.
//
// THE GATE IS UX, NOT SECURITY: the server enforces §9.4. `Gated` reads `GET /api/auth/me` and sends the browser to the screen that will work,
// in one place so there is one thing to change when §9.4 grows a status. The same read says whether an active account owes the username prompt
// (R1435) or, first, the age check or agreement to the terms in force (R757000, R757001).
//
// NO DEAD ENDS (https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/5-sign-in.md, B40): every panel this file
// draws offers a way out. The landing (`routes/landing.tsx`) is imported statically: it is the first screen most visits see.
//
// ONE GATE PER SCREEN: each route's gate is keyed by its path, or React would reuse one instance, and the account it read, across in-app moves.
// It opens at once on the page's last answer only for an active account that owes nothing, and reads behind it (R2630000).
// Its answer is handed to `/activate`, `/decks` and `/play`, which read the account no second time (R3207003).
//
// ONE SOCKET PER SESSION (R194): the match screen is keyed by the token's provider session, so the gate's renewal keeps its socket
// (the new token waits for the next reconnect; `sessionKeyOf`).
//
// Before the route switch runs, an emailed link is scrubbed from the address bar, on `/login` too, and one that landed
// anywhere else (Supabase's Site URL fallback) is handed to `/login` (R193); a room link on /play is kept for this tab
// (net/roomLink.ts), so the gate's way to /login cannot lose it (R767).
//
// A CRASH REACHES THE OWNERS (#3619): the boundary below, an uncaught error and an unhandled rejection each send one report (`net/clientErrors.ts`).
//
// THE QUEUE FOLLOWS THE PLAYER (R765): `useQueueFollow` (`net/liveGame.ts`) watches the account on every screen but `/play`, and takes a paired player to the game (`QueueFound`).
//
// THE ENGINE LOADS ALONGSIDE (#778): the landing, sign-in, reset, code and legal screens never call its module, the
// largest file the site serves, so EngineGate holds only the other screens. The Puzzles menus do not call it either:
// they draw at once, the module loads beside them, and only a puzzle waits for it (R9337000, `LazyPuzzleBoard`). The boot starts its download on every route
// at a low Fetch Priority (#4714, `startWasmLoad`), so the route's own chunks come first, but on `/` only once the page has painted and gone idle or the
// visitor shows intent (R9647000, `wasm/engineStart.ts`); `<Gated engine>` and
// EngineGate ask for it and the screen's code as they mount (R2630001, R6058000), so a screen open to anyone never
// waits behind the module; intent toward a control starts them before the click (`routes/chunks.tsx`, #2116, R2116000).
//
// The presence heartbeat and the challenge toast (#936, B47, B57) are this file's, so neither waits on a screen's gate nor restarts with it.
// Ctrl+K opens the command menu (R2118000) on every menu screen, never over a board (`game/boardShown.ts`), keyed by the path so a move closes it.
//
// THE MENUS' SHELL (R3728000): every menu screen renders inside `MenuShell` (`shell/MenuShell.tsx`); a board's path
// (but practice's, R7326001), the series screen and the dev screens do not (`menuShellOn`). The shell stays mounted from one menu to the next; the screen's boundary, keyed by the path, still remounts inside it.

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

import { startFirstRead } from "./daily/firstRead.ts";
import { LoadFailed } from "./failed/LoadFailed.tsx";
import { PanelErrorBoundary } from "./failed/PanelErrorBoundary.tsx";
import { adoptAuthRedirect, sessionKeyOf } from "./auth/redirect.ts";
import { dropStaleSignUpConsent } from "./auth/consent.ts";
import { shellTestid } from "./auth/testids.ts";
import { botApiLive } from "./bots/api.ts";
import { useCardPicksAccountSync } from "./cards/cardPicksSync.ts";
import { useProficiencyAccountSync } from "./cards/proficiencySync.ts";
import { ViewerAccountCosmetics, ViewerFullArt } from "./cards/ownedFullArt.ts";
import { FullScreenArtHost } from "./cards/index.ts";
import { pageWake } from "./game/net.ts";
import { useScreenAwake } from "./game/screenAwake.ts";
import { t, useLocale } from "./i18n/i18n.ts";
import { bootLocale } from "./net/addressLanguage.ts";
import { installClientErrorReports, isChunkLoadFailure, reportClientError } from "./net/clientErrors.ts";
import { useAccount, type Account } from "./net/gate.ts";
import { readGuest } from "./net/guest.ts";
import { useBattlegroundsOpen } from "./net/battlegroundsOpen.ts";
import { useJlardsOpen } from "./net/jlardsOpen.ts";
import { startLanguageOffer } from "./net/languageOffer.ts";
import { battlegroundsGameOf, useQueueFollow, useWaiting } from "./net/liveGame.ts";
import { adoptCoopLink, adoptRoomLink, readRoomLink, useKeptLinkOpensLobby } from "./net/roomLink.ts";
import { registerTitleOverride } from "./net/head.ts";
import { dropStaticPage, keepStaticPage, staticPageAt } from "./net/staticPage.ts";
import { writeHead } from "./net/writeHead.ts";
import { recordSettingsChanges, useSettingsAccountSync } from "./settings/accountSync.ts";
import {
  almanacCardIdOf,
  currentPath,
  dailyIdOf,
  duosIdOf,
  lobbyCodeOf,
  loginPath,
  matchIdOf,
  navigate,
  paths,
  seriesIdOf,
  screenOf,
  statsPath,
  usePathname,
  watchIdOf,
  isBattlegroundsPath,
  isJlardsPath,
  isPuzzlesPath,
  isLivePath,
} from "./net/navigate.ts";
import { readSession } from "./net/session.ts";
import { checkForUpdate, claimUpdateReload, reloadPage } from "./net/update.ts";
import type { MeResponse } from "./net/api.ts";
import { ChallengeToast } from "./together/ChallengeToast.tsx";
import { LobbyInviteToast } from "./lobby/LobbyInviteToast.tsx";
import { NotificationToast } from "./inbox/NotificationToast.tsx";
import { usePresenceHeartbeat } from "./together/presence.ts";
import { watchBattlegroundsOf, watchCoopOf, watchFriendOf } from "./together/watchLink.ts";
import CommandMenu from "./routes/CommandMenu.tsx";
import { QueueFound } from "./routes/GameBanner.tsx";
import { battlegroundsWatchChunk, routeChunks, startScreen, watchRouteIntent } from "./routes/chunks.tsx";
import { KeptAddress } from "./routes/KeptAddress.tsx";
import { routeChunk } from "./routes/routeChunk.tsx";
import { ASSAULT_OPEN } from "./assault/config.ts";
import { PUZZLES_OPEN } from "./puzzles/config.ts";
import LandingRoute from "./routes/landing.tsx";
import { readSettings } from "./settings/store.ts";
import { windowToastStack } from "./toast/stack.ts";
import { MenuShell, menuShellOn } from "./shell/MenuShell.tsx";
import { NoTranslate } from "./shell/NoTranslate.tsx";
import { HomeLink, Loading, ShellPanel, SignOutButton } from "./shell/Loading.tsx";
import { StaticPageText } from "./shell/StaticPageText.tsx";
import { loadCardTables } from "./cards/chinese.ts";
import { startEngineAtBoot } from "./wasm/engineStart.ts";
import { engineLoaded, startEngineLoad } from "./wasm/loadGate.ts";

import "./index.css";
import "./auth/tavern.css";
// #3127, R3127000: the static 404.html's hand, in the entry stylesheet that page links: NotFoundPlay.tsx's lazy chunk (#6061) cannot carry it, since that page runs no script when the entry fails to load (#6256).
import "./notfound/hand.css";

const HotseatRoute = routeChunks.hotseat?.Screen ?? null;
const DevDuosRoute = routeChunks.duosDev?.Screen ?? null;
const FxGalleryRoute = routeChunks.fxGallery?.Screen ?? null;
const PuzzleDevRoute = routeChunks.puzzleDev?.Screen ?? null;
const BattlegroundsDevRoute = routeChunks.battlegroundsDev?.Screen ?? null;
const BattlegroundsRoutes = routeChunks.battlegrounds.Screen;
const JlardsDevRoute = routeChunks.jlardsDev?.Screen ?? null;
const JlardsRoutes = routeChunks.jlards.Screen;
const DuosRoute = routeChunks.duos.Screen;
const LobbyScreen = routeChunks.lobby.Screen;
const ReplaysRoute = routeChunks.replays.Screen;
const LoginRoute = routeChunks.login.Screen;
const ResetPasswordRoute = routeChunks.resetPassword.Screen;
const ActivateRoute = routeChunks.activate.Screen;
const DecksRoute = routeChunks.decks.Screen;
const PlayRoute = routeChunks.play.Screen;
const MatchRoute = routeChunks.match.Screen;
const SeriesRoute = routeChunks.series.Screen;
const PracticeRoute = routeChunks.practice.Screen;
const DungeonRoute = routeChunks.dungeon.Screen;
// #8351: as the Infinite Assault, a dev or e2e build serves the Puzzles whatever PUZZLES_OPEN says.
const PuzzlesRoute = PUZZLES_OPEN || import.meta.env.MODE !== "production" ? routeChunks.puzzles.Screen : null;
// IA7: a dev or e2e build serves the Infinite Assault whatever ASSAULT_OPEN says.
const AssaultRoute = ASSAULT_OPEN || import.meta.env.MODE !== "production" ? routeChunks.assault.Screen : null;
const deleteAccountChunk = routeChunk(() => import("./routes/DeleteAccount.tsx"));
const DeleteAccount = deleteAccountChunk.Screen;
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
const AccountBotsRoute = routeChunks.accountBots.Screen;
const ArenaRoute = routeChunks.arena.Screen;
const DevelopersRoute = routeChunks.developers.Screen;
const StatsRoute = routeChunks.stats.Screen;
const TogetherRoute = routeChunks.together.Screen;
const DailyRoute = routeChunks.daily.Screen;
const DailyBoardRoute = routeChunks.dailyGame.Screen;
const WatchRoute = routeChunks.watch.Screen;
const BattlegroundsWatch = battlegroundsWatchChunk.Screen;

export { shellTestid };

export { SITE_NAME, canonicalUrlFor, documentTitleFor } from "./net/head.ts";

export { Loading, ShellPanel } from "./shell/Loading.tsx";
export type { LoadingProps } from "./shell/Loading.tsx";

// #6061: the 404 screen's game rides its own chunk, so a first visit to a real route never fetches it.
const importNotFound = () => import("./notfound/NotFoundPlay.tsx");
const GlitchPath = routeChunk(() => importNotFound().then((m) => ({ default: m.GlitchPath }))).Screen;
const NotFoundPlay = routeChunk(() => importNotFound().then((m) => ({ default: m.NotFoundPlay }))).Screen;
// #9647: few accounts owe the terms (R757000), so the screen that asks rides its own chunk, as the 404's game does.
const ConsentPrompt = routeChunk(() => import("./auth/ConsentPrompt.tsx")).Screen;
// #10222: nor does the one that asks for a name, once an account (R1435).
const UsernamePrompt = routeChunk(() => import("./auth/UsernamePrompt.tsx")).Screen;
// R10420000: nor does a first visit load the way in for a visitor with no account, or the engine wait for it.
const GuestGate = routeChunk(() => import("./auth/GuestGate.tsx")).Screen;

/** A path the client serves nothing at: shown, never followed. #3119, R3119000: the path glitches and settles, a lost card says its line, three cards turn into ways out. */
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

function GateError({ account }: { account: Extract<Account, { kind: "error" }> }): ReactElement {
  return (
    <ShellPanel>
      <LoadFailed
        what={t("Your account didn't load.")}
        failure={account}
        onRetry={() => {
          account.retry?.();
        }}
        testId={shellTestid.error}
        retryTestId={shellTestid.retry}
      >
        <HomeLink testId={shellTestid.home} />
        <SignOutButton />
      </LoadFailed>
    </ShellPanel>
  );
}

/**
 * A screen whose code could not be loaded (a lazy chunk fails on a flaky network, and after a deploy for a tab left
 * open). Without this the root would unmount to a blank page. A reload fetches the current build.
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
      void claimUpdateReload().then((claimed) => {
        if (!claimed) return;
        this.setState({ failed: true, updated: true });
        reloadPage();
      });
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


type EngineLoad = "loading" | "ready" | "failed";

/**
 * Holds a screen that calls the engine until its module is in; a failed download is not cached (`wasm/index.ts`), so the retry asks again in place.
 * #4180, R1301: the Chinese card tables load beside it, best-effort: readiness is the module alone, and a flagged card falls back to English until they arrive.
 * #4222: the scene tables load beside it too and the gate waits for both, failing closed on a scene-chunk failure: a painter fallback would draw the wrong picture and cache it.
 * The module-and-tables download is `startEngineLoad` (`wasm/loadGate.ts`), shared with `useEngineLoad`.
 * R10434000: on a failure, a public page keeps the text its static page was served with, the notice beside it, and a card's page its title throughout.
 */
function EngineGate({ children }: { children: ReactNode }): ReactElement {
  const [load, setLoad] = useState<EngineLoad>(() => (engineLoaded() ? "ready" : "loading"));
  useEffect(() => {
    if (load !== "loading") return;
    // R6058000: the screen's own code is asked for beside the module: a screen open to anyone (`/practice`, the
    // Almanac) has no account gate to start it (R2630001), and its chunk would wait behind the largest file the site
    // serves. It is the import the screen makes anyway (`routeChunk`), so nothing is fetched twice.
    startScreen(currentPath(), false);
    const cancel = startEngineLoad(setLoad);
    void loadCardTables().then(
      () => undefined,
      () => undefined,
    );
    return cancel;
  }, [load]);
  const path = usePathname();
  const page = staticPageAt(path);
  useEffect(() => {
    if (load === "ready") {
      dropStaticPage();
      return;
    }
    // R9231000: only the Almanac, which waits here, knows a card's name; every other title is `documentTitleFor`'s.
    if (page === null || almanacCardIdOf(path) === null) return;
    return registerTitleOverride(() => page.title);
  }, [load, page, path]);

  if (load === "loading") return <Loading what="Loading…" slow skeleton="panel" testId={shellTestid.engineLoading} />;
  if (load === "failed") {
    const notice = (
      <>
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
      </>
    );
    return page === null ? (
      <ShellPanel testId={shellTestid.engineFailed}>{notice}</ShellPanel>
    ) : (
      <StaticPageText page={page} testId={shellTestid.engineFailed}>
        {notice}
      </StaticPageText>
    );
  }
  return <>{children}</>;
}


/** An old address: replaced at once, so Back does not return to it. */
function Moved({ to }: { to: string }): ReactElement {
  useEffect(() => {
    navigate(to, { replace: true });
  }, [to]);
  return <Loading what="Loading…" slow skeleton="panel" />;
}

export type ReadyAccount = { token: string; me: MeResponse };

export type GatedProps = {
  /** `/activate`, the one screen a pending account may see, opens to both statuses; all else is `active`-only. */
  allowPending?: boolean;
  /** R757001: `/account` opens whether or not the account owes the consent screen, so a player who will not agree can still delete their account or sign out. */
  consentExempt?: boolean;
  /** R2630001: the screen calls the engine (its children open with `EngineGate`), so the gate asks for the module as it mounts, beside `/api/auth/me`, with the screen's code. */
  engine?: boolean;
  /**
   * R10420000: a visitor with no session may be here as a guest while the server lets them (`auth/GuestGate.tsx`):
   * `ask` makes the device an account when it has none, `resume` lets in only one that has. Without it, they sign in.
   */
  guests?: "ask" | "resume";
  children: (account: ReadyAccount) => ReactElement;
};

export function redirectFor(account: Account, allowPending: boolean): string | null {
  if (account.kind === "anonymous") {
    // A renewal the provider refused (R194) ended the session, and the sign-in screen says so.
    // The reason is the only thing ever put in that query (`loginPath`), never a destination.
    return account.reason === "expired" ? loginPath({ reason: "expired" }) : paths.login;
  }
  if (account.kind === "ready" && account.me.profile.status === "pending" && !allowPending) {
    return paths.activate;
  }
  return null;
}

/**
 * R1435: the profiles this page has let past the username prompt: one a gated screen was shown to while active, and one that answered it here.
 * Page-wide, since each route mounts a gate whose state would forget it. A pending account's `/activate` screen does not count.
 */
const usernamePromptPassed = new Set<string>();

/**
 * R757000, R757001: the profiles that answered the consent screen on this page. The answer counts at once, as the
 * username prompt's does, whatever the re-read after it finds.
 */
const consentAnswered = new Set<string>();

export function resetUsernamePromptForTests(): void {
  usernamePromptPassed.clear();
  consentAnswered.clear();
}

export function Gated({ allowPending = false, consentExempt = false, engine = false, guests, children }: GatedProps): ReactElement {
  const account = useAccount();
  // R2630001: the screen's code, and the engine when it calls it, start beside the account read (whose effect
  // `useAccount` has already queued), not once it answers; no session, nothing starts. Keyed by path, a gate mounts
  // once per screen.
  useEffect(() => {
    if (readSession() !== null) {
      startScreen(currentPath(), engine);
      startFirstRead(currentPath());
    }
  }, [engine]);
  /** R10420000: the server lets no guest play here, so the visitor signs in. */
  const [noGuests, setNoGuests] = useState(false);
  const asGuest =
    account.kind === "anonymous" &&
    account.reason === undefined &&
    !noGuests &&
    (guests === "ask" || (guests === "resume" && readGuest() !== null));
  // R757001: this gate has shown its screen to an active account that owed nothing: a later read finding the terms owed
  // leaves it up, and the next screen asks. Per gate, since each screen mounts its own (ONE GATE PER SCREEN).
  const [screenShown] = useState(() => new Set<string>());
  // R634: an active account's game settings are kept level with this device's, on every gated screen.
  useSettingsAccountSync(account);
  // R1834000: and its picks of each card, which live on the account, the device's being their cache.
  useCardPicksAccountSync(account);
  // R3013001: and its card proficiency, which only the account holds, and the stamp each card wears.
  useProficiencyAccountSync(account);
  // R767, R3730006: a link kept through the sign-in opens its lobby once this account is active.
  useKeptLinkOpensLobby(account);
  const target = asGuest ? null : redirectFor(account, allowPending);
  // R1435: renders the gate again once the prompt is answered here, since the page-wide set renders nothing by changing.
  const [, setAnswered] = useState(0);

  // In an effect, never during render: `navigate` dispatches an event that re-renders every `usePathname` subscriber,
  // which would be an update during this render.
  useEffect(() => {
    if (target === null) return;
    navigate(target, { replace: true });
  }, [target]);

  if (account.kind === "loading") return <Loading what="Checking your account…" slow skeleton="panel" />;
  if (asGuest) {
    return (
      <GuestGate
        ask={guests === "ask"}
        what={guests === "ask" ? t("The lobby didn't load.") : t("The match didn't load.")}
        onSignIn={() => {
          setNoGuests(true);
        }}
      >
        {children}
      </GuestGate>
    );
  }
  if (account.kind === "anonymous") return <Loading what="Sign in to continue." />;
  if (account.kind === "error") return <GateError account={account} />;

  const status = account.me.profile.status;
  if (status === "pending" && !allowPending) return <Loading what="Finish signing up first." />;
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
        {/* R10222004: everybody may delete their account, and `/account` stays shut to a banned player. */}
        <PanelErrorBoundary
          load={deleteAccountChunk.load}
          fallback={(failure) => (
            <LoadFailed compact what={t("Your account didn't load.")} busy={failure.busy} onRetry={failure.retry} />
          )}
        >
          <Suspense fallback={null}>
            <DeleteAccount token={account.token} />
          </Suspense>
        </PanelErrorBoundary>
      </ShellPanel>
    );
  }
  // R1435: an active account owes the username prompt until it picks or skips, and meets it before any gated screen; a server that sends no
  // `username` owes none. Never while in a match, a Conquest series or a Battlegrounds game: a reload mid-game opens the board on a new page, and the prompt waits.
  const profileId = account.me.profile.id;
  const playing =
    account.me.currentMatchId !== null || (account.me.currentSeriesId ?? null) !== null || battlegroundsGameOf(account.me) !== null;
  // R757000, R757001: an account owing the age check or agreement to the terms meets the consent screen first, a pending one before
  // `/activate`, which the server refuses until it is answered.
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
  // Added during render so the first render counts; adding a member twice is harmless however often React renders.
  if (status === "active") {
    usernamePromptPassed.add(profileId);
    screenShown.add(profileId);
  }

  // R1313000: the screen's own copies print the full arts the account owns, once ownership decides; a pending account owns none.
  // R1833000: and its pickers and the viewer's side offer and wear the account cosmetics it owns.
  const ownershipToken = status === "active" ? account.token : null;
  return (
    <ViewerFullArt token={ownershipToken}>
      <ViewerAccountCosmetics token={ownershipToken}>{children({ token: account.token, me: account.me })}</ViewerAccountCosmetics>
    </ViewerFullArt>
  );
}


type GuestGateAsked = { key: string; ask: boolean; onSignIn: () => void; children: (account: ReadyAccount) => ReactElement };

/** The gate a screen a visitor may open lets them play behind (R10420005, R10421004); `what` did not load, if it does not. */
function guestGate(what: string): (gate: GuestGateAsked) => ReactElement {
  return ({ key, children: play, ...gate }) => (
    <GuestGate key={key} {...gate} what={what}>
      {(account) => <EngineGate>{play(account)}</EngineGate>}
    </GuestGate>
  );
}

/** `writeHead` on every move and language switch, and once the server says whether Battlegrounds (R9262000) and Jlore Jlards are open. */
function useDocumentHead(path: string): void {
  const locale = useLocale();
  const open = useBattlegroundsOpen();
  const jlardsOpen = useJlardsOpen();
  useEffect(() => {
    writeHead(path);
  }, [path, locale, open, jlardsOpen]);
}

export function App(): ReactElement {
  // The tree redraws in the new language on a switch (#711) without remounting, so a match keeps its socket.
  useLocale();
  // Before the first read of the path, on any path (`/login`'s screen is a lazy chunk that may fail to load): an
  // emailed link is scrubbed, and one that landed elsewhere (Supabase's Site URL fallback) moved to `/login` (R193).
  useState(() => adoptAuthRedirect(paths.login));
  // R767: a room link leaves the address bar and waits in this tab before the gate can send a signed-out visitor to sign in.
  useState(adoptRoomLink);
  // R2094000: a co-op link does the same for /together.
  useState(adoptCoopLink);
  const path = usePathname();
  useDocumentHead(path);
  // R765: see THE QUEUE FOLLOWS THE PLAYER above.
  const found = useQueueFollow(path);
  // #936: see FRIENDS FIND THE PLAYER ANYWHERE above. Read at every render, so a sign-in in this page
  // (which moves to another path) starts both.
  const signedIn = readSession() !== null;
  usePresenceHeartbeat(signedIn);
  // R9562000: the phone stays lit while this tab waits in a queue, on whatever screen. Here and not in the
  // shell, which no board path mounts; signed out, a queue still remembered is nobody's.
  const queued = useWaiting();
  useScreenAwake(signedIn && queued !== null);
  // R2116000: see SCREEN CODE ON INTENT above.
  useEffect(() => watchRouteIntent(document), []);
  // R8892000: every settings change is timed, sync or no sync, so a later one sends it.
  useEffect(() => recordSettingsChanges(), []);
  // R9337000: the Puzzles menus draw without EngineGate, so what the gate asked for is asked for here as one mounts:
  // the page's code, the engine's module, the scene and sound tables, and the Chinese card tables, best-effort.
  const puzzlesShown = PuzzlesRoute !== null && isPuzzlesPath(path);
  useEffect(() => {
    if (!puzzlesShown) return;
    startScreen(currentPath(), true);
    void loadCardTables().then(
      () => undefined,
      () => undefined,
    );
  }, [puzzlesShown]);

  // #778: every screen but the engine-free ones (the signed-out Play hub, R1578000; the Puzzles menus, R9337000) waits in EngineGate, inside the account gate so redirects do not wait.
  const route = ((): ReactElement => {
    if (path === paths.landing) return <LandingRoute />;
    if (path === paths.login) return <LoginRoute />;
    if (path === paths.resetPassword) return <ResetPasswordRoute />;
    // `key={path}` on every gate: see ONE GATE PER SCREEN above.
    if (path === paths.activate) {
      return <Gated key={path} allowPending>{(account) => <ActivateRoute account={account} />}</Gated>;
    }
    // R10423004: the code screen's old address.
    if (path === paths.invite) return <Moved key={path} to={paths.activate} />;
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
      // R1578000: the hub is every mode's front door, so a visitor with no account sees it too, its online panel a sign-in. A room link waits through
      // the sign-in (R767), and a stored session, even a stale one, still meets the gate.
      if (!signedIn && readRoomLink() === null) {
        return (
          <PlayRoute
            token={null}
            asGuest={guestGate(t("Online play didn't load."))}
          />
        );
      }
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
    // `allowPending`: a pending account still has an email, a status and a way to sign out; being unable to sign out of the screen that tells you to
    // finish signing up is the trap this route exists to remove.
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

    // #7863: the account's bot tokens, and the Bot Arena's public leaderboard; a 404 while the Bot API is off.
    if (path === paths.accountBots) {
      if (!botApiLive) return <NotFound path={path} />;
      return <Gated key={path}>{(account) => <AccountBotsRoute token={account.token} />}</Gated>;
    }
    if (path === paths.arena) {
      if (!botApiLive) return <NotFound path={path} />;
      return <ArenaRoute />;
    }
    // #7864: the Bot API's documentation is public and static; while the API is off it says so and nothing links it.
    if (path === paths.developers) return <DevelopersRoute />;

    // R8375000: keyed, so a move between the two remounts.
    if (path === paths.practice || path === paths.tutorial) {
      return (
        <EngineGate key={path}>
          <PracticeRoute page={path === paths.tutorial ? "tutorial" : "practice"} />
        </EngineGate>
      );
    }
    // #2705: the Dungeon run's Sandbox is offline and open to anyone, as practice: no gate.
    if (path === paths.dungeon) {
      return (
        <EngineGate>
          <DungeonRoute />
        </EngineGate>
      );
    }
    if (path === paths.dungeonStats) return <KeptAddress to={statsPath("dungeon")} />;
    // #4581: The Tower (#8350) and its Infinite Assault version are offline and open to anyone: no gate. `/assault`
    // is kept and redirects (R8350001); the page does it.
    if (path === paths.assault || path === paths.tower || path === paths.towerInfiniteAssault) {
      if (AssaultRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <AssaultRoute />
        </EngineGate>
      );
    }
    // #8360: open to a guest, who plays unrated (R8356004): no gate. R9337000: no EngineGate either.
    if (isPuzzlesPath(path)) {
      if (PuzzlesRoute === null) return <NotFound path={path} />;
      return <PuzzlesRoute />;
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
    // R630: the Card Almanac is public, like the catalog it shows. R9231000: and each card's own address.
    if (path === paths.almanac || almanacCardIdOf(path) !== null) {
      return (
        <EngineGate>
          <AlmanacRoute notFound={(missing) => <NotFound path={missing} />} />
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
          <StatsRoute signedIn={signedIn} />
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
        <Gated key={path} engine guests="resume">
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
    // co-op game on `&coop=1` (R2881000), a Battlegrounds one on `&battlegrounds=1` (R9939001).
    const watchId = watchIdOf(path);
    if (watchId !== null) {
      const friendId = watchFriendOf(window.location.search);
      const coop = watchCoopOf(window.location.search);
      return (
        <Gated key={path} engine>
          {(account) => (
            <EngineGate>
              {watchBattlegroundsOf(window.location.search) ? (
                <BattlegroundsWatch key={friendId} gameId={watchId} friendId={friendId} token={account.token} />
              ) : (
                <WatchRoute key={coop ? `${friendId}:coop` : friendId} matchId={watchId} friendId={friendId} coop={coop} token={account.token} />
              )}
            </EngineGate>
          )}
        </Gated>
      );
    }

    // R3730000: a private lobby, 1v1 or co-op, behind the gate; a signed-out visitor's code waits through the sign-in (R3730006), or they go in
    // as a guest (R10420000).
    const lobbyCode = lobbyCodeOf(path);
    if (lobbyCode !== null) {
      return (
        <Gated key={path} engine guests="ask">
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
        <Gated key={path} engine guests="resume">
          {(account) => (
            <EngineGate>
              <DuosRoute key={sessionKeyOf(account.token)} matchId={duosId} token={account.token} />
            </EngineGate>
          )}
        </Gated>
      );
    }

    if (isBattlegroundsPath(path)) {
      return (
        <BattlegroundsRoutes
          key={path}
          path={path}
          signedIn={signedIn}
          Gated={Gated}
          EngineGate={EngineGate}
          NotFound={NotFound}
          asGuest={guestGate(t("Online play didn't load."))}
        />
      );
    }

    // #10376: as Battlegrounds', a missing page while the server has the mode closed.
    if (isJlardsPath(path)) {
      return (
        <JlardsRoutes
          key={path}
          path={path}
          signedIn={signedIn}
          Gated={Gated}
          EngineGate={EngineGate}
          NotFound={NotFound}
          asGuest={guestGate(t("Online play didn't load."))}
        />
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
    if (path === paths.puzzleDev) {
      if (PuzzleDevRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <PuzzleDevRoute />
        </EngineGate>
      );
    }
    if (path === paths.battlegroundsDev) {
      if (BattlegroundsDevRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <BattlegroundsDevRoute />
        </EngineGate>
      );
    }
    if (path === paths.jlardsDev) {
      if (JlardsDevRoute === null) return <NotFound path={path} />;
      return (
        <EngineGate>
          <JlardsDevRoute />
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

  // Keyed by the screen, so moving to another one clears a failed load's panel (R9231000: a card's address keeps the Almanac).
  const boundary = (
    <RouteErrorBoundary key={screenOf(path)}>
      <Suspense fallback={<Loading what="Loading…" slow skeleton="panel" />}>{route}</Suspense>
    </RouteErrorBoundary>
  );
  return (
    <>
      {/* R3728000: see THE MENUS' SHELL above. */}
      {/* R7363000: the shell's column is the `main`, else this. R9586000: a live screen's `main` refuses page translation. */}
      {menuShellOn(path) ? (
        <MenuShell path={path}>{boundary}</MenuShell>
      ) : (
        <main className="app-main" translate={isLivePath(path) ? "no" : undefined}>
          {boundary}
        </main>
      )}
      <NoTranslate path={path} />
      <QueueFound game={found} />
      {/* R7325000: toast/stack.ts */}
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
 * `index.html` loads this module as its only module script, so the mount is a module side effect. The engine is WebAssembly (docs/v0.3.0/SURFACE.md §10.3).
 * `MODE` is `"test"` only under vitest, which imports the module to reach `App`: a second React root would duplicate every `/api/auth/me` round trip.
 */
if (import.meta.env.MODE !== "test") {
  const host = document.getElementById("root");
  if (host === null) throw new Error("index.html is missing #root");

  // #3619: an uncaught error or an unhandled rejection reaches the owners, as the boundary's does.
  installClientErrorReports();
  // R4605000: a tab left open across a deploy notices the next build when it wakes: the next menu move then loads it (net/navigate.ts `go`).
  // Wired here, not in `net/update.ts`, which `net/navigate.ts` reads and the build's config chain bundles without the `@jackioh/*` aliases.
  pageWake(() => {
    void checkForUpdate();
  });
  // The settings store's first read puts `data-reduce-motion` on <html> (index.css), so "Reduce motion" holds from the first paint.
  readSettings();
  // R7325000: in the page before its first card, so a screen reader hears each one.
  windowToastStack();
  // R757000: a sign-up's held birth answer past its time leaves this browser.
  dropStaleSignUpConsent();
  // R10434000: before `bootLocale`, which may drop the address's prefix, and the render, which empties `host`.
  keepStaticPage(host);
  // The language's dictionary is in before the first paint, so a Chinese reader never sees English flash by (#711).
  // R1916000: one more boot on this device's language, unless a Chinese twin's address chose it (R9232000).
  const localeReady = bootLocale();
  // #778: see THE ENGINE LOADS ALONGSIDE above. #4222: the scene tables start beside it, so the first cards wait on both in `EngineGate` and
  // `useEngineReady`, never on the entry chunk's bytes. #4435: the flavour sidecar starts once it is in (#6128), best-effort, as the Chinese card
  // tables do (#4180): no screen waits on it, and a failed load shows no flavour. #4714: the module's download asks for a low priority, and the
  // cosmetic offers start with the scene tables (`loadSceneData`). R9647000: on `/` they wait for paint and idle, or intent.
  startEngineAtBoot(localeReady);
  // R9600000: after the first paint, a first-time English reader may be offered their country's language.
  startLanguageOffer(localeReady);
  void localeReady.then(() => {
    createRoot(host).render(
      <StrictMode>
        <App />
      </StrictMode>,
    );
  });
  void import("./audio/appAudio.ts").then((audio) => audio.retainAppAudio());
  // #4428: the sound-effect recipes start beside the page-wide sound, off the first paint, without waiting on the WebAssembly module; the engine's `unlock()` is the backstop on the first gesture.
  void import("./audio/sfxLoader.ts").then((sfx) => sfx.loadSfx()).catch(() => undefined);
}
