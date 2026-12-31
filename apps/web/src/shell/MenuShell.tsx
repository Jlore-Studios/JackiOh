// The menus' shell (#3728, https://github.com/Jlore-Studios/JackiOh/blob/420720e596f81407126e3df47373fcbf6bea4fa1/docs/polish/10-menus.md): one frame around every menu screen.
//
// - R3728000: every path but a board's (practice's setup aside, R7326001), the series screen and the dev screens renders inside it. Its navigation is a
//   rail over `tablet`, icons alone from 601 to 1024 px, and a tab bar on a phone: the width decides, never the
//   device, since an iPad's window can be any width. A board on a menu path takes the navigation away, the screen still mounted with its column first, so
//   Tab reaches the screen's Back before the navigation.
// - R3728001: Friends opens the friends panel as a drawer.
// - R3728002: the status row: the live game, else this tab's queue search (R3729001, on every menu screen), else the
//   offer of the visitor's country's language (R9600000), never on a live screen.
// - R7327000: the Dev button (R3156000), made once here. R7326000: a destination's header draws no Back.
// - R7363000: the screen's column is the page's one `main` landmark, the navigation beside it a `nav`.
// - R8892000: every menu screen holds a place in the settings account sync.
//
// Rule 7: nothing here is a rule; the server still refuses whatever it would.

import type { ReactElement, ReactNode } from "react";

import { sessionKeyOf } from "../auth/redirect.ts";
import { useBoardShown } from "../game/boardShown.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { ModeScene } from "../modes/ModeArt.tsx";
import { sceneOf } from "../modes/scenes.ts";
import { useAccount } from "../net/gate.ts";
import { useLanguageOffer } from "../net/languageOffer.ts";
import { useLiveGame, useWaiting, type BannerGame, type WaitingIn } from "../net/liveGame.ts";
import { isBoardPath, isLivePath, paths, seriesIdOf } from "../net/navigate.ts";
import { readGuest } from "../net/guest.ts";
import { readSession } from "../net/session.ts";
import { modeTag } from "../routes/playModes.ts";
import { DevButton } from "../routes/DevButton.tsx";
import { LiveGameBanner } from "../routes/GameBanner.tsx";
import { followInApp } from "../routes/nav.tsx";
import { useSettingsAccountSync } from "../settings/accountSync.ts";
import { FriendsButton, FriendsIcon } from "../together/FriendsButton.tsx";
import { MenuShellContext } from "./context.ts";
import { QueueBanner } from "./QueueBanner.tsx";
import { menuShellTestid } from "./testids.ts";

import "./menu-shell.css";

export { menuShellTestid };

const DEV_SCREENS: readonly string[] = [paths.hotseat, paths.duosDev, paths.fxGallery, paths.puzzleDev, paths.battlegroundsDev, paths.jlardsDev];

/** R7326001: board paths that are a menu until a game starts (`game/boardShown.ts`). */
const MENU_BOARD_PATHS: readonly string[] = [paths.practice, paths.jlardsPractice, paths.tutorial];

/** R7326000: the screens the navigation holds, whose page header draws no Back. */
export const SHELL_DESTINATIONS: readonly string[] = [paths.landing, paths.play, paths.collection, paths.shop, paths.together];

/** R3728000: whether the screen at `path` is a menu, drawn inside the shell. */
export function menuShellOn(path: string): boolean {
  return (!isBoardPath(path) || MENU_BOARD_PATHS.includes(path)) && seriesIdOf(path) === null && !DEV_SCREENS.includes(path);
}

/** One destination, a real link that moves in place on a plain click. */
function ShellLink({
  to,
  path,
  label,
  testId,
  icon,
}: {
  to: string;
  path: string;
  label: string;
  testId: string;
  icon: ReactElement;
}): ReactElement {
  return (
    <a
      className="menu-shell__item"
      href={to}
      data-testid={testId}
      title={label}
      aria-current={path === to ? "page" : undefined}
      onClick={followInApp(to)}
    >
      <span className="menu-shell__icon" aria-hidden="true">
        {icon}
      </span>
      <span className="menu-shell__label">{label}</span>
    </a>
  );
}

/** The icons, on a 24-unit square in `currentColor`. */
function Icon({ children }: { children: ReactNode }): ReactElement {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" focusable="false">
      {children}
    </svg>
  );
}

const HOME_ICON = (
  <Icon>
    <path d="M12 3 2.5 11.2l1.3 1.5L5 11.7V21h5.5v-6h3v6H19v-9.3l1.2 1 1.3-1.5z" fill="currentColor" />
  </Icon>
);

/** Two swords, crossed. */
const PLAY_ICON = (
  <Icon>
    <g fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
      <path d="m4 4 10 10M11.5 16.5l5-5M15 15l4 4M20 4 10 14M12.5 16.5l-5-5M9 15l-4 4" />
    </g>
    <circle cx="19.8" cy="19.8" r="1.4" fill="currentColor" />
    <circle cx="4.2" cy="19.8" r="1.4" fill="currentColor" />
  </Icon>
);

/** A hand of three cards. */
const COLLECTION_ICON = (
  <Icon>
    <rect x="3.2" y="5.6" width="9" height="13" rx="1.5" transform="rotate(-12 7.7 12.1)" fill="currentColor" opacity="0.55" />
    <rect x="11.8" y="5.6" width="9" height="13" rx="1.5" transform="rotate(12 16.3 12.1)" fill="currentColor" opacity="0.55" />
    <rect x="7.5" y="4" width="9" height="14" rx="1.5" fill="currentColor" />
  </Icon>
);

/** A shopping bag. */
const SHOP_ICON = (
  <Icon>
    <path d="M8 8V7a4 4 0 0 1 8 0v1" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
    <path d="M4.5 8h15l-1.2 12.2a1 1 0 0 1-1 .8H6.7a1 1 0 0 1-1-.8z" fill="currentColor" />
  </Icon>
);

/** R3728000: the rail, or a phone's tab bar. */
function ShellNav({ path }: { path: string }): ReactElement {
  const friends = (
    <ShellLink to={paths.together} path={path} label={t("Friends")} testId={menuShellTestid.friends} icon={<FriendsIcon />} />
  );
  return (
    <nav className="menu-shell__nav" aria-label={t("Main menu")} data-testid={menuShellTestid.nav}>
      <ShellLink to={paths.landing} path={path} label={t("Home")} testId={menuShellTestid.home} icon={HOME_ICON} />
      <ShellLink to={paths.play} path={path} label={t("Play")} testId={menuShellTestid.play} icon={PLAY_ICON} />
      <ShellLink to={paths.collection} path={path} label={t("Collection")} testId={menuShellTestid.collection} icon={COLLECTION_ICON} />
      <ShellLink to={paths.shop} path={path} label={t("Shop")} testId={menuShellTestid.shop} icon={SHOP_ICON} />
      <FriendsButton placement="rail" fallback={friends} />
    </nav>
  );
}

/**
 * R3728002: the live game, unless this is its own screen, or the bot's (R8982000); else the queue search (R3729001);
 * else, with no game at all and off the live screens, the language offer (R9600000).
 */
function ShellStatus({
  game,
  queued,
  token,
  path,
}: {
  game: BannerGame | null;
  queued: WaitingIn | null;
  token: string | null;
  path: string;
}): ReactElement | null {
  const offer = useLanguageOffer();
  if (game !== null && (game.kind === "bot" || game.path !== path)) return <LiveGameBanner game={game} />;
  if (queued !== null && token !== null) return <QueueBanner mode={queued} token={token} />;
  if (offer !== null && game === null && !isLivePath(path)) return <offer.Row tag={offer.tag} />;
  return null;
}

/** R8892000: the shell's place in the settings sync, held from whichever screen is shown. */
function ShellSettingsSync(): null {
  useSettingsAccountSync(useAccount());
  return null;
}

/** Names the stored sign-in: a renewal keeps it, a new sign-in (over another one too) changes it. */
function signInKey(): string {
  const token = readSession()?.accessToken;
  return token === undefined ? "signed-out" : sessionKeyOf(token);
}

export function MenuShell({ path, children }: { path: string; children: ReactNode }): ReactElement {
  useLocale();
  // R3206000: the screen's own gate shares this read while it is out, and opens on its answer after.
  const account = useAccount();
  const game = useLiveGame(account);
  const queued = useWaiting();
  const board = useBoardShown();
  // R10420005: a guest's search follows them from screen to screen too.
  const token = account.kind === "ready" ? account.token : account.kind === "anonymous" ? (readGuest()?.key ?? null) : null;
  // A board on screen owns it: its rail's bar gets no status row.
  const status = board ? null : <ShellStatus game={game} queued={queued} token={token} path={path} />;
  // DevButton decides who sees it.
  const dev = board ? null : <DevButton account={account} />;
  const scene = board ? null : sceneOf(path);
  const destination = !board && SHELL_DESTINATIONS.includes(path);

  return (
    <MenuShellContext.Provider value={{ status, dev, destination, tag: scene === null ? null : modeTag(scene) }}>
      <div className="menu-shell" data-testid={menuShellTestid.root} {...(board ? { "data-board": "" } : {})}>
        {/* R9586000: a lobby or a puzzle refuses the browser's page translation; a menu keeps it. */}
        <main className="menu-shell__main" translate={isLivePath(path) ? "no" : undefined}>
          {scene === null ? null : <ModeScene mode={scene} />}
          {children}
        </main>
        {board ? null : <ShellNav path={path} />}
        {/* Keyed: a sign-in inside this page moves to another path without a reload, and the shell's own `account`
            was read before it, so each sign-in mounts a sync that reads the account afresh. */}
        <ShellSettingsSync key={signInKey()} />
      </div>
    </MenuShellContext.Provider>
  );
}
