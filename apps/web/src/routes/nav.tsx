// Inner screens need a visible exit when direct links have no useful browser Back history.

import type { MouseEvent, ReactElement, ReactNode } from "react";

import JlorePill from "../economy/JlorePill.tsx";
import LanguageButton from "../i18n/LanguageButton.tsx";
import { InboxBell } from "../inbox/InboxBell.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { SettingsButton } from "../settings/index.ts";
import { useMenuShell } from "../shell/context.ts";
import { FriendsButton } from "../together/FriendsButton.tsx";
import { ArrowIcon } from "./ArrowIcon.tsx";
import { PageTitle } from "./PageTitle.tsx";
import "./top-bar.css";

export const navTestid = {
  back: "nav-back",
  account: "nav-account",
  header: "page-header",
} as const;

export type BackLinkProps = {
  to?: string;
  label?: string;
  /** Releases screen-owned state before navigation. */
  onLeave?: () => void;
  /** Replaces release-and-navigate on a guarded exit; drops the Jlore pill, a way past the guard (R1651000). */
  onPress?: () => void;
  /** The screen's name, drawn after Back as its one `h1` (PageTitle, #3223); the bar adds none. */
  title?: string;
  /** The screen's own extras, drawn before the Jlore pill; settings remains the top-right control. */
  children?: ReactNode;
  /** Back's test id; the replay player has its own. */
  testId?: string;
  /** The board supplies settings separately. */
  showSettings?: boolean;
  /** The Jlore pill; off on signed-out screens, where a session only lands as the screen leaves. */
  showWallet?: boolean;
  /** R7326000: the page-level tools, at the head of the end group, as Home's corner holds them. */
  tools?: ReactNode;
};

/**
 * The page header (R7326000), every menu screen's one top bar, in R3218000's layout (routes/top-bar.css): Back,
 * the title and actions, a spacer, then the end group, the gear always last. Inside the menus' shell (R3728000,
 * R3728002) a destination draws no Back and the inbox's bell (R3729002) stands after the pill. Uses `navigate`,
 * not history, so direct links stay in the app.
 */
export function BackLink({
  to = paths.landing,
  label,
  onLeave,
  onPress,
  title,
  children,
  testId = navTestid.back,
  showSettings = true,
  showWallet = true,
  tools,
}: BackLinkProps): ReactElement {
  useLocale();
  const shell = useMenuShell();
  // R7326000: the shell's navigation already holds this screen.
  const back = shell?.destination !== true;
  return (
    <nav className="row screen-nav" data-testid={navTestid.header}>
      {back ? (
        <button
          type="button"
          className="link-button top-bar-button top-bar-button--compact top-bar-button--text"
          data-testid={testId}
          data-route={to}
          onClick={() => {
            if (onPress !== undefined) {
              onPress();
              return;
            }
            onLeave?.();
            navigate(to);
          }}
        >
          <ArrowIcon direction="back" />
          {/* R7362000: under 360 px the arrow stands alone and the word is the button's hidden name. */}
          <span className="top-bar-button__word">{label === undefined ? t("Back") : t(label)}</span>
        </button>
      ) : null}
      {title === undefined && children === undefined ? null : (
        <div className="screen-nav__line">
          {title === undefined ? null : <PageTitle>{title}</PageTitle>}
          {title === undefined || shell?.tag == null ? null : <p className="mode-tag">{shell.tag}</p>}
          {children === undefined ? null : <div className="screen-nav__extra">{children}</div>}
        </div>
      )}
      {showSettings ? (
        <div className="screen-nav__end">
          {/* R7327000 */}
          {showWallet ? shell?.dev : null}
          {tools}
          {showWallet && onPress === undefined ? <JlorePill /> : null}
          {/* R3729002: the inbox's bell, after the pill, inside the shell, where Friends is the rail's; off the
              shell the Friends button below carries the requests and challenges as it did. */}
          {showWallet && shell !== null ? <InboxBell /> : null}
          {/* #1831: friends are one press away on every signed-in screen, as the pill and settings are;
              inside the shell, in its navigation (R3728000). */}
          {showWallet && shell === null ? <FriendsButton placement="nav" /> : null}
          <LanguageButton placement="nav" />
          <SettingsButton placement="nav" />
        </div>
      ) : null}
      {/* R3728002: the live game, or the queue search, on a row of its own under the bar. */}
      {shell === null ? null : <div className="screen-nav__status">{shell.status}</div>}
    </nav>
  );
}

/**
 * Preserves modified and non-left-click anchor behavior. R9097000: `onLeave` closes what holds the link, on a
 * plain click alone, before the move, so a held move's question has nothing over it. R9231000: `replace` moves in
 * place, for a link that changes what an open overlay shows.
 */
export function followInApp(
  to: string,
  onLeave?: () => void,
  options?: { replace?: boolean },
): (event: MouseEvent<HTMLAnchorElement>) => void {
  return (event) => {
    if (event.defaultPrevented) return;
    if (event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    onLeave?.();
    if (options === undefined) navigate(to);
    else navigate(to, options);
  };
}
