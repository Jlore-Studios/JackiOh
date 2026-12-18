// The shell's holding panels: the brand panel every full-screen wait draws (`ShellPanel`) and the
// shared wait (`Loading`, R2108000) with its slow-server notice and way home.
//
// This lives apart from `main.tsx`, which re-exports it, so a route screen a component spec mounts
// can draw the shared wait: importing `main.tsx` runs its mount side effect (`index.html is missing
// #root` outside the app's page, where the specs mount into `data-cy-root`) and pulls the route map
// (`routes/chunks.tsx`) into the specs' typecheck, whose dev-only `window.__jackioh` globals collide
// with `e2e/support/types.ts` (#7553).

import { useEffect, useState, type ReactElement, type ReactNode } from "react";

import { GATE_SLOW_NOTICE_SECONDS } from "@jackioh/server-config";
import { shellTestid } from "../auth/testids.ts";
// Static, not lazy: the gate's own panels offer "Sign out", which must work synchronously from a screen that failed to load anything else,
// so `auth/signOut.ts` is in the entry chunk on purpose.
import { signOut, signOutLabel, useSigningOut } from "../auth/signOut.ts";
import { t } from "../i18n/i18n.ts";
import { SITE_NAME } from "../net/head.ts";
import { paths } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton, useShownAfterDelay, type SkeletonVariant } from "../skeleton/Skeleton.tsx";

const SHELL_LOGO = { src: "/brand/jackioh-logo-stacked.svg", width: 1536, height: 1306 } as const;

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
        <img
          className="shell-panel__logo"
          src={SHELL_LOGO.src}
          width={SHELL_LOGO.width}
          height={SHELL_LOGO.height}
          alt={SITE_NAME}
          draggable={false}
        />
      </h1>
      <section className="panel panel--auth">{children}</section>
    </div>
  );
}

export function HomeLink({ testId, label }: { testId: string; label?: string }): ReactElement {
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

export function SignOutButton(): ReactElement {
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

export type LoadingProps = {
  what: string;
  slow?: boolean;
  testId?: string;
  children?: ReactNode;
  /** #2115: draw a skeleton of this shape, the sentence its hidden status line. */
  skeleton?: SkeletonVariant;
};

/** A holding panel. With `slow`, a wait past `GATE_SLOW_NOTICE_SECONDS` says why it may be slow (the server's container stops when idle, apps/edge) and offers the way out. */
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
  // #2108, R2108000: a wait drawn as a skeleton shows once it outlasts SKELETON_DELAY_MS; a sentence that waits on nothing shows at once.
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
