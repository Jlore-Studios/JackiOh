// `/reset-password` keeps its recovery session tab-only until save (B31, R193); adoption revokes
// the replaced session. Leaving unsaved abandons and revokes it so another person cannot reuse its URL.
// Renew near-expiry recovery sessions before saving and retry once on an expired access token (R194).

import { useEffect, useRef, useState, type FormEvent, type ReactElement } from "react";

import Address from "../auth/Address.tsx";
import {
  abandonRecoverySession,
  abandonRecoverySessionSoon,
  emailFromToken,
  holdRecoverySession,
  keepRecoverySession,
  recoverySession,
  releaseRecoverySession,
  type HeldRecovery,
} from "../auth/redirect.ts";
import { resetTestid } from "../auth/testids.ts";
import { confirmProblem, newPasswordProblem } from "../auth/validation.ts";
import { t, together } from "../i18n/i18n.ts";
import {
  AuthError,
  AUTH_NOTICES,
  adoptSession,
  authMessageOf,
  refreshSession,
  sessionNearExpiry,
  updatePassword,
} from "../net/auth.ts";
import { isResetSession } from "../net/amplifyAuth.ts";
import { loginPath, navigate, paths } from "../net/navigate.ts";
import { forgetPendingAddresses, readSession, writeSession, type Session } from "../net/session.ts";
import { BackLink } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/auth.css";
import "../auth/tavern.css";

export { resetTestid };

function requestNewLink(): void {
  abandonRecoverySession();
  navigate(loginPath({ mode: "forgot" }));
}

function backToSignIn(): void {
  abandonRecoverySession();
  navigate(paths.login);
}

/** Whether Back or Forward freshly loaded this document rather than restoring its cache. */
function loadedFromHistory(): boolean {
  try {
    const [entry] = performance.getEntriesByType("navigation");
    return (entry as PerformanceNavigationTiming | undefined)?.type === "back_forward";
  } catch {
    return false;
  }
}

/** A fresh history load can revive tab storage after leave, so treat its recovery session as abandoned. */
function heldForThisScreen(): HeldRecovery | null {
  if (loadedFromHistory()) {
    abandonRecoverySession();
    return null;
  }
  return recoverySession();
}

export default function ResetPasswordRoute(): ReactElement {
  const [held, setHeld] = useState(heldForThisScreen);
  /** The session to send with: the link's, or its renewal once it has been renewed (R194). */
  const sessionRef = useRef<Session | null>(held?.session ?? null);

  useEffect(() => {
    if (held === null) return;
    // Defer abandonment so StrictMode's rehearsal unmount can be canceled by its remount.
    keepRecoverySession();
    holdRecoverySession(sessionRef.current ?? held.session, held.email);
    const onPageHide = (event: PageTransitionEvent): void => {
      // A back/forward-cache entry left the page; a reload is not persisted.
      if (event.persisted) abandonRecoverySession();
    };
    const onPageShow = (event: PageTransitionEvent): void => {
      if (!event.persisted) return;
      const next = recoverySession();
      sessionRef.current = next?.session ?? null;
      setHeld(next);
    };
    window.addEventListener("pagehide", onPageHide);
    window.addEventListener("pageshow", onPageShow);
    return () => {
      window.removeEventListener("pagehide", onPageHide);
      window.removeEventListener("pageshow", onPageShow);
      abandonRecoverySessionSoon();
    };
  }, [held]);
  /** An exit pressed while the link still works: where it goes, once the player confirms. */
  const [leaving, setLeaving] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [linkSpent, setLinkSpent] = useState(false);
  /** R6985000: the new password is saved and the player signed in, but the device refused the session. */
  const [unkept, setUnkept] = useState<Session | null>(null);
  const [passwordError, setPasswordError] = useState<string | null>(null);
  const [confirmError, setConfirmError] = useState<string | null>(null);
  const [replaced] = useState(() => {
    const current = readSession();
    const currentEmail = current === null ? null : emailFromToken(current.accessToken);
    const resetEmail = held?.email ?? null;
    if (currentEmail === null || resetEmail === null) return null;
    return currentEmail.trim().toLowerCase() === resetEmail.trim().toLowerCase() ? null : currentEmail;
  });

  if (held === null) {
    return (
      <div className="app-shell auth-screen tavern" data-testid={resetTestid.screen}>
        <BackLink onLeave={abandonRecoverySession} showWallet={false} title={t("Reset your password")} />
        <section className="panel panel--auth panel--split">
          <div className="auth-board__head">
            <Wordmark />
          </div>
          <div className="auth-board__body">
            <div className="auth-no-link" data-testid={resetTestid.noLink}>
              <p className="notice" role="status">
                {t("This page needs the link from a password reset email. It may have been opened already, in another tab, or left without saving. Ask for a new one, or sign in if you remember your password.")}
              </p>
              <div className="auth-actions">
                <button
                  type="button"
                  className="button-primary"
                  data-testid={resetTestid.requestNew}
                  onClick={requestNewLink}
                >
                  {t("Email me a new link")}
                </button>
                <button
                  type="button"
                  className="link-button"
                  data-testid={resetTestid.backToSignIn}
                  onClick={backToSignIn}
                >
                  {t("Back to sign in")}
                </button>
              </div>
            </div>
          </div>
        </section>
      </div>
    );
  }

  const recovery = held;

  /** R194: rotated refresh tokens cannot be reused; a refused renewal ends the recovery link. */
  async function renewed(session: Session): Promise<Session | null> {
    const refreshToken = typeof session.refreshToken === "string" && session.refreshToken.length > 0 ? session.refreshToken : null;
    if (refreshToken === null) return null;
    let next: Session;
    try {
      next = await refreshSession(refreshToken);
    } catch (cause) {
      if (cause instanceof AuthError && cause.failure === "sessionEnded") throw new AuthError("linkExpired");
      throw cause;
    }
    sessionRef.current = next;
    holdRecoverySession(next, recovery.email);
    return next;
  }

  async function save(newPassword: string): Promise<Session> {
    let session = sessionRef.current ?? recovery.session;
    let renewedOnce = false;
    if (sessionNearExpiry(session, Date.now())) {
      const next = await renewed(session);
      if (next !== null) {
        session = next;
        renewedOnce = true;
      }
    }
    try {
      await updatePassword(session.accessToken, newPassword);
      return session;
    } catch (cause) {
      if (renewedOnce || !(cause instanceof AuthError && cause.failure === "linkExpired")) throw cause;
      const next = await renewed(session);
      if (next === null) throw cause;
      await updatePassword(next.accessToken, newPassword);
      return next;
    }
  }

  function onSubmit(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault();
    if (busy) return;

    const nextPasswordError = newPasswordProblem(password);
    const nextConfirmError = confirmProblem(password, confirm);
    setPasswordError(nextPasswordError);
    setConfirmError(nextConfirmError);
    if (nextPasswordError !== null || nextConfirmError !== null) {
      document.getElementById(nextPasswordError !== null ? "reset-password" : "reset-confirm")?.focus();
      return;
    }

    setBusy(true);
    setError(null);
    setLeaving(null);
    save(password)
      .then((session) => {
        if (isResetSession(session)) {
          // R9324005: the link was a password's, never a session's.
          releaseRecoverySession();
          forgetPendingAddresses();
          navigate(loginPath({ reason: "passwordSaved" }));
          return;
        }
        const kept = adoptSession(session);
        releaseRecoverySession();
        forgetPendingAddresses();
        // R6985000: said here before the player leaves, not after a reload.
        if (!kept) {
          setUnkept(session);
          return;
        }
        navigate(paths.landing);
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
        if (cause instanceof AuthError && cause.failure === "linkExpired") setLinkSpent(true);
      })
      .finally(() => {
        setBusy(false);
      });
  }

  function exitTo(target: string): void {
    // The password is saved and the link used: nothing is left to lose by leaving.
    if (linkSpent || unkept !== null) {
      abandonRecoverySession();
      navigate(target);
      return;
    }
    setLeaving(target);
  }

  /** R6985000: Try again keeps the held session; it leaves once the device keeps it. */
  function retryKeep(): void {
    if (unkept !== null && writeSession(unkept)) navigate(paths.landing);
  }

  function confirmLeave(): void {
    if (leaving === null) return;
    const target = leaving;
    abandonRecoverySession();
    navigate(target);
  }

  // A sentence with an address inside is one entry, split around it.
  const [forWords = "", noEmail = ""] = recovery.email === null ? together("For {account}", "your account") : [t("For {account}")];
  const [forBefore = "", forAfter = ""] = forWords.split("{account}");
  const [replacesBefore = "", replacesAfter = ""] = t("Saving signs this browser out of {address}.").split("{address}");

  return (
    <div className="app-shell auth-screen tavern" data-testid={resetTestid.screen}>
      <BackLink
        onPress={() => {
          exitTo(paths.landing);
        }}
        showWallet={false}
        title={t("Choose a new password")}
      />
      <section className="panel panel--auth panel--split">
        <div className="auth-board__head">
          <Wordmark />

          {leaving === null ? null : (
            <div className="auth-link-error" data-testid={resetTestid.leaveConfirm} role="alert">
              <p className="notice">
                {t("Leave without saving? The link in your email works only once, so you would need to ask for a new one.")}
              </p>
              <div className="auth-actions">
                <button
                  type="button"
                  className="button-primary"
                  data-testid={resetTestid.stay}
                  onClick={() => {
                    setLeaving(null);
                  }}
                >
                  {t("Stay and choose a password")}
                </button>
                <button type="button" className="link-button" data-testid={resetTestid.leave} onClick={confirmLeave}>
                  {t("Leave without saving")}
                </button>
              </div>
            </div>
          )}

          <p className="auth-hint">
            {forBefore}
            <strong data-testid={resetTestid.email}>
              {recovery.email === null ? noEmail : <Address value={recovery.email} />}
            </strong>
            {forAfter}
          </p>
          {replaced === null ? null : (
            // Never silently: saving makes the reset account this browser's session (R193).
            <p className="auth-hint" data-testid={resetTestid.replaces}>
              {replacesBefore}
              <strong>
                <Address value={replaced} />
              </strong>
              {replacesAfter}
            </p>
          )}
        </div>

        <div className="auth-board__body">
          {unkept !== null ? (
            <div className="form-card" data-testid={resetTestid.unkept}>
              <p className="notice" role="alert">
                {t(AUTH_NOTICES.sessionNotKept)}
              </p>
              <div className="auth-actions">
                <button type="button" data-testid={resetTestid.unkeptRetry} onClick={retryKeep}>
                  {t("Try again")}
                </button>
                <button
                  type="button"
                  className="link-button"
                  data-testid={resetTestid.unkeptContinue}
                  onClick={() => {
                    navigate(paths.landing);
                  }}
                >
                  {t("Continue")}
                </button>
              </div>
            </div>
          ) : (
          <form className="form-card" data-testid={resetTestid.form} onSubmit={onSubmit} noValidate>
            {/* The account the new password belongs to, for a password manager to save it against. */}
            <input
              type="email"
              name="username"
              autoComplete="username"
              data-testid={resetTestid.username}
              value={recovery.email ?? ""}
              readOnly
              hidden
            />
            <label htmlFor="reset-password">{t("New password")}</label>
            <div className="input-with-affix">
              <input
                id="reset-password"
                data-testid={resetTestid.password}
                type={showPassword ? "text" : "password"}
                autoComplete="new-password"
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                value={password}
                aria-invalid={passwordError !== null}
                aria-describedby={passwordError !== null ? "reset-password-error" : undefined}
                onChange={(event) => {
                  setPassword(event.target.value);
                  setPasswordError(null);
                }}
              />
              <button
                type="button"
                className="affix-button button-secondary"
                data-testid={resetTestid.togglePassword}
                // One toggle shows or hides both fields, so the two can be compared by eye.
                aria-label={showPassword ? t("Hide passwords") : t("Show passwords")}
                aria-pressed={showPassword}
                onClick={() => {
                  setShowPassword((shown) => !shown);
                }}
              >
                {showPassword ? t("Hide") : t("Show")}
              </button>
            </div>
            {passwordError !== null ? (
              <p id="reset-password-error" className="auth-field-error" data-testid={resetTestid.passwordError}>
                {t(passwordError)}
              </p>
            ) : null}

            <label htmlFor="reset-confirm">{t("Type it again")}</label>
            <input
              id="reset-confirm"
              data-testid={resetTestid.confirm}
              type={showPassword ? "text" : "password"}
              autoComplete="new-password"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              value={confirm}
              aria-invalid={confirmError !== null}
              aria-describedby={confirmError !== null ? "reset-confirm-error" : undefined}
              onChange={(event) => {
                setConfirm(event.target.value);
                setConfirmError(null);
              }}
            />
            {confirmError !== null ? (
              <p id="reset-confirm-error" className="auth-field-error" data-testid={resetTestid.confirmError}>
                {t(confirmError)}
              </p>
            ) : null}

            <button type="submit" className="button-primary" data-testid={resetTestid.submit} disabled={busy}>
              {busy ? t("Saving…") : t("Save new password")}
            </button>
          </form>
          )}

          {error !== null ? (
            <p className="notice" data-testid={resetTestid.error} role="alert">
              {t(error)}
            </p>
          ) : null}

          <div className="auth-links">
            {linkSpent ? (
              <button
                type="button"
                className="link-button"
                data-testid={resetTestid.requestNew}
                onClick={requestNewLink}
              >
                {t("Email me a new link")}
              </button>
            ) : null}
            <button
              type="button"
              className="link-button"
              data-testid={resetTestid.backToSignIn}
              onClick={() => {
                exitTo(paths.login);
              }}
            >
              {t("Back to sign in")}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
