// `/login` on a site that uses the Jlore Studios login (R10222005): it opens the login by itself, and is where the
// player comes back to. The code of an authenticator app added in JackiOh before is still asked for here (R9324001).

import { useEffect, useEffectEvent, useRef, useState, type FormEvent, type ReactElement } from "react";

import CodeField from "../auth/CodeField.tsx";
import { TOTP_CODE_FORMAT } from "../auth/codeInput.ts";
import { usePageRestored } from "../auth/pageRestored.ts";
import { newestFlow, forgetVerifier } from "../auth/pkce.ts";
import { clearConsumedAuthRedirect, consumeAuthRedirect } from "../auth/redirect.ts";
import { loginTestid, sharedLoginTestid } from "../auth/testids.ts";
import { requiredProblem } from "../auth/validation.ts";
import { t } from "../i18n/i18n.ts";
import {
  AUTH_NOTICES,
  adoptSession,
  authMessageOf,
  exchangeAuthCode,
  revokeSignedOutSession,
  verifySecondFactor,
} from "../net/auth.ts";
import { justOpened, openJloreLogin } from "../net/jlore.ts";
import { loginReasonOf, navigate, paths } from "../net/navigate.ts";
import { readSession, writeSession, type Session } from "../net/session.ts";
import { BackLink } from "./nav.tsx";
import { SiteFooter } from "./SiteFooter.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/auth.css";
import "../auth/tavern.css";

const CODE_ID = "shared-login-code";

type Step =
  /** On the way to the login, or back from it. */
  | { kind: "opening" }
  | { kind: "ask" }
  /** R9324001: signed in, with an authenticator's code still owed. */
  | { kind: "code"; session: Session; factorId: string }
  /** R6985000: signed in, and the device refused to keep it. */
  | { kind: "unkept"; session: Session };

type Entry = { code: string | null; error: string | null; expired: boolean };

function readEntry(): Entry {
  const expired = loginReasonOf(window.location.search) === "expired";
  const back = consumeAuthRedirect();
  if (back.kind === "code") return { code: back.code, error: null, expired: false };
  if (back.kind !== "error") return { code: null, error: null, expired };
  if (newestFlow() === "oauth") forgetVerifier("oauth");
  return { code: null, error: AUTH_NOTICES.signInNotFinished, expired: false };
}

export default function SharedLoginRoute(): ReactElement {
  const [entry] = useState(readEntry);
  const [step, setStep] = useState<Step>({ kind: "opening" });
  const [error, setError] = useState(entry.error);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const started = useRef(false);
  /** A session nobody has kept yet, ended if the player leaves (R194). */
  const loose = useRef<Session | null>(null);
  const mounted = useRef(false);

  // Leaving for the login keeps the button busy; Back can bring the page back still so.
  usePageRestored(() => {
    setStep((now) => (now.kind === "opening" ? { kind: "ask" } : now));
  });

  const ask = (why: string | null): void => {
    setError(why);
    setStep({ kind: "ask" });
  };

  const open = (): void => {
    setError(null);
    setStep({ kind: "opening" });
    openJloreLogin().catch((cause: unknown) => {
      ask(authMessageOf(cause));
    });
  };

  const keep = (session: Session): void => {
    loose.current = null;
    if (adoptSession(session)) navigate(paths.landing, { replace: true });
    else setStep({ kind: "unkept", session });
  };

  const comeBack = async (handle: string): Promise<void> => {
    const exchange = await exchangeAuthCode(handle);
    if (exchange.kind !== "session") {
      ask(AUTH_NOTICES.signInNotFinished);
      return;
    }
    const { session, secondFactor } = exchange;
    if (!mounted.current) {
      void revokeSignedOutSession(session);
      return;
    }
    if (secondFactor === null) {
      keep(session);
      return;
    }
    loose.current = session;
    setStep({ kind: "code", session, factorId: secondFactor });
  };

  const begin = useEffectEvent((): void => {
    if (entry.code !== null) {
      comeBack(entry.code).catch((cause: unknown) => {
        ask(authMessageOf(cause));
      });
    } else if (entry.error !== null || entry.expired || justOpened(Date.now())) setStep({ kind: "ask" });
    else if (readSession() !== null) navigate(paths.landing, { replace: true });
    else open();
  });

  useEffect(() => {
    mounted.current = true;
    // Once, StrictMode's second run included: a returned handle works once.
    if (!started.current) {
      started.current = true;
      begin();
    }
    return () => {
      mounted.current = false;
      clearConsumedAuthRedirect();
      window.setTimeout(() => {
        if (mounted.current || loose.current === null) return;
        void revokeSignedOutSession(loose.current);
        loose.current = null;
      }, 0);
    };
  }, []);

  const submitCode = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    if (step.kind !== "code" || busy) return;
    const problem = requiredProblem(code, "code");
    setError(problem);
    if (problem !== null) return;
    setBusy(true);
    verifySecondFactor(step.session, step.factorId, code)
      .then((raised) => {
        if (mounted.current) keep(raised);
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  const cancelCode = (): void => {
    if (step.kind !== "code") return;
    loose.current = null;
    void revokeSignedOutSession(step.session);
    setCode("");
    ask(null);
  };

  const opening = step.kind === "opening";
  const title = step.kind === "code" ? t("Two-step sign-in") : t("Sign in");
  const notice =
    step.kind === "code" ? AUTH_NOTICES.mfaRequired : step.kind === "unkept" ? AUTH_NOTICES.sessionNotKept : entry.expired ? AUTH_NOTICES.sessionExpired : null;

  return (
    <div className="app-shell auth-screen tavern one-screen" data-testid={sharedLoginTestid.screen} data-step={step.kind}>
      <BackLink showWallet={false} title={title} />
      <div className="auth-scroll one-screen__body one-screen__stack">
        <section className="panel panel--auth panel--split">
          <div className="auth-board__head">
            <Wordmark />
            {notice === null ? null : (
              <p className="notice" data-testid={sharedLoginTestid.notice} role="status">
                {t(notice)}
              </p>
            )}
            {error === null ? null : (
              <p className="notice" id={`${CODE_ID}-error`} data-testid={sharedLoginTestid.error} role="alert">
                {t(error)}
              </p>
            )}
          </div>
          <div className="auth-board__body">
            {step.kind === "unkept" ? (
              <div className="auth-actions">
                <button
                  type="button"
                  data-testid={loginTestid.unkeptRetry}
                  onClick={() => {
                    if (writeSession(step.session)) navigate(paths.landing, { replace: true });
                  }}
                >
                  {t("Try again")}
                </button>
                <button
                  type="button"
                  className="link-button"
                  data-testid={loginTestid.unkeptContinue}
                  onClick={() => {
                    navigate(paths.landing, { replace: true });
                  }}
                >
                  {t("Continue")}
                </button>
              </div>
            ) : step.kind === "code" ? (
              <form className="form-card" data-testid={loginTestid.form} onSubmit={submitCode} noValidate>
                <label htmlFor={CODE_ID}>{t("Code from your authenticator app")}</label>
                <CodeField
                  id={CODE_ID}
                  testId={loginTestid.code}
                  format={TOTP_CODE_FORMAT}
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  autoFocus
                  value={code}
                  describedBy={error === null ? undefined : `${CODE_ID}-error`}
                  onChange={(next) => {
                    setCode(next.formatted);
                    setError(null);
                  }}
                />
                <button type="submit" className="button-primary" data-testid={loginTestid.submit} disabled={busy}>
                  {busy ? t("Checking…") : t("Verify")}
                </button>
                <button type="button" className="link-button" data-testid={loginTestid.mfaCancel} onClick={cancelCode}>
                  {t("Cancel and sign in again")}
                </button>
              </form>
            ) : (
              <div className="form-card">
                <p>{t("You sign in with your Jlore Studios account. That's us, and one account works on all our sites.")}</p>
                <button type="button" className="button-primary" data-testid={sharedLoginTestid.signIn} disabled={opening} onClick={open}>
                  {opening ? t("Opening the sign-in page…") : t("Sign in")}
                </button>
                <button type="button" className="button-secondary" data-testid={sharedLoginTestid.create} disabled={opening} onClick={open}>
                  {t("Create an account")}
                </button>
              </div>
            )}
          </div>
        </section>
        <SiteFooter />
      </div>
    </div>
  );
}
