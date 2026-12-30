// `/account`'s two-step sign-in (R665). Verifying a code raises the session to `aal2`, which the server
// then requires: it is written over the stored session, never adopted (`adoptSession` revokes the one in use).

import { useEffect, useState, type FormEvent, type ReactElement } from "react";

import {
  AUTH_NOTICES,
  authConfig,
  authMessageOf,
  enrollTotp,
  listTotpFactors,
  removeFactor,
  verifySecondFactor,
  type TotpEnrolment,
} from "../net/auth.ts";
import { announceAccountChange } from "../net/gate.ts";
import { readSession, writeSession, type Session } from "../net/session.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import CodeField from "./CodeField.tsx";
import { TOTP_CODE_FORMAT } from "./codeInput.ts";
import { requiredProblem } from "./validation.ts";

import "./two-step.css";

export const twoStepTestid = {
  section: "account-two-step",
  state: "account-two-step-state",
  start: "account-two-step-start",
  qr: "account-two-step-qr",
  secret: "account-two-step-secret",
  code: "account-two-step-code",
  confirm: "account-two-step-confirm",
  cancel: "account-two-step-cancel",
  remove: "account-two-step-remove",
  removeConfirm: "account-two-step-remove-confirm",
  /** #1568 */
  retry: "account-two-step-retry",
  notice: "account-two-step-notice",
  error: "account-two-step-error",
  /** R6985000: the raised session the device could not keep, with Try again. */
  unkept: "account-two-step-unkept",
  unkeptRetry: "account-two-step-unkept-retry",
} as const;

type Phase =
  | { kind: "loading" }
  | { kind: "off" }
  | { kind: "enrolling"; enrolment: TotpEnrolment }
  | { kind: "on"; factorId: string }
  | { kind: "removing"; factorId: string }
  /** The factors could not be read: nothing is offered rather than the wrong thing. */
  | { kind: "unknown" };

function sessionFor(token: string): Session {
  const stored = readSession();
  return stored !== null && stored.accessToken === token ? stored : { accessToken: token };
}

/** `removeOnly` where the Jlore Studios login has a two-step sign-in of its own (R10222005): an app added here before can only be taken off. */
export default function TwoStepSettings({ token, removeOnly = false }: { token: string; removeOnly?: boolean }): ReactElement | null {
  const [configured] = useState(() => authConfig() !== null);
  return configured ? <TwoStepPanel token={token} removeOnly={removeOnly} /> : null;
}

function TwoStepPanel({ token, removeOnly }: { token: string; removeOnly: boolean }): ReactElement | null {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  /** R6985000: the raised session the device refused; held here for Try again, and set apart from `notice`. */
  const [unkept, setUnkept] = useState<Session | null>(null);

  useEffect(() => {
    let canceled = false;
    listTotpFactors(token)
      .then((factors) => {
        if (canceled) return;
        const verified = factors.find((factor) => factor.verified);
        // Read once per attempt: a later token (a renewal, this screen's own raise) is the same account.
        setPhase((now) => (now.kind !== "loading" ? now : verified === undefined ? { kind: "off" } : { kind: "on", factorId: verified.id }));
      })
      .catch(() => {
        if (!canceled) setPhase((now) => (now.kind === "loading" ? { kind: "unknown" } : now));
      });
    return () => {
      canceled = true;
    };
  }, [token, attempt]);

  const retry = (): void => {
    setPhase({ kind: "loading" });
    setAttempt((before) => before + 1);
  };

  const start = (): void => {
    setBusy(true);
    setError(null);
    setNotice(null);
    enrollTotp(sessionFor(token))
      .then((enrolment) => {
        setCode("");
        setPhase({ kind: "enrolling", enrolment });
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  const confirm = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    if (phase.kind !== "enrolling" || busy) return;
    const problem = requiredProblem(code, "code");
    if (problem !== null) {
      setError(problem);
      return;
    }
    const { factorId } = phase.enrolment;
    setBusy(true);
    setError(null);
    verifySecondFactor(sessionFor(token), factorId, code)
      .then((raised) => {
        if (!writeSession(raised)) setUnkept(raised);
        announceAccountChange();
        setPhase({ kind: "on", factorId });
        setNotice(AUTH_NOTICES.mfaEnrolled);
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  const keepAgain = (): void => {
    if (unkept !== null && writeSession(unkept)) setUnkept(null);
  };

  const cancelEnrolment = (): void => {
    if (phase.kind !== "enrolling") return;
    // Best effort: an unverified factor counts for nothing, and the next enrolment clears it anyway.
    void removeFactor(sessionFor(token), phase.enrolment.factorId).catch(() => undefined);
    setPhase({ kind: "off" });
    setError(null);
  };

  const remove = (): void => {
    if (phase.kind !== "removing" || busy) return;
    setBusy(true);
    setError(null);
    removeFactor(sessionFor(token), phase.factorId)
      .then(() => {
        setPhase({ kind: "off" });
        setNotice(removeOnly ? AUTH_NOTICES.mfaRemovedHere : AUTH_NOTICES.mfaRemoved);
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  if (removeOnly && notice === null && (phase.kind === "loading" || phase.kind === "off")) return null;

  return (
    <div className="account-two-step" data-testid={twoStepTestid.section}>
      <h2 className="account-heading">{t("Two-step sign-in")}</h2>
      {phase.kind === "loading" ? <Skeleton variant="panel" label={t("Checking…")} /> : null}
      {phase.kind === "unknown" ? (
        <>
          <p className="auth-hint" data-testid={twoStepTestid.state} data-state="unknown">
            {t("Two-step sign-in can't be checked just now.")}
          </p>
          <div className="account-actions">
            <button type="button" data-testid={twoStepTestid.retry} onClick={retry}>
              {t("Try again")}
            </button>
          </div>
        </>
      ) : null}
      {phase.kind === "off" && !removeOnly ? (
        <>
          <p data-testid={twoStepTestid.state} data-state="off">
            {t("Off. Turn it on to ask for a code from an authenticator app each time you sign in, so a password alone can't get into this account.")}
          </p>
          <div className="account-actions">
            <button type="button" data-testid={twoStepTestid.start} disabled={busy} onClick={start}>
              {busy ? t("Starting…") : t("Turn on two-step sign-in")}
            </button>
          </div>
        </>
      ) : null}
      {phase.kind === "enrolling" ? (
        <form className="form-card account-two-step__form" onSubmit={confirm} noValidate>
          <p>
            {t("Scan this code with an authenticator app (such as Google Authenticator, 1Password or Authy), or type the key into it by hand. Then type the {count}-digit code it shows.", {
              count: formatNumber(TOTP_CODE_FORMAT.length),
            })}
          </p>
          {phase.enrolment.qrCode !== null ? (
            <img
              className="account-two-step__qr"
              data-testid={twoStepTestid.qr}
              src={phase.enrolment.qrCode}
              alt={t("QR code for your authenticator app")}
              draggable={false}
            />
          ) : null}
          <p>
            {t("Key:")}{" "}
            <span className="account-two-step__secret" data-testid={twoStepTestid.secret}>
              {phase.enrolment.secret}
            </span>
          </p>
          <label htmlFor="account-two-step-code">{t("Code from the app")}</label>
          {/* R4669000: the two-step code is one field drawn as six boxes. */}
          <CodeField
            id="account-two-step-code"
            testId={twoStepTestid.code}
            format={TOTP_CODE_FORMAT}
            inputMode="numeric"
            autoComplete="one-time-code"
            autoFocus
            value={code}
            disabled={busy}
            onChange={(next) => {
              setCode(next.formatted);
              setError(null);
            }}
          />
          <div className="account-actions">
            <button type="submit" className="button-primary" data-testid={twoStepTestid.confirm} disabled={busy} aria-busy={busy}>
              {busy ? t("Checking…") : t("Turn it on")}
            </button>
            <button
              type="button"
              className="link-button"
              data-testid={twoStepTestid.cancel}
              disabled={busy}
              onClick={cancelEnrolment}
            >
              {t("Cancel")}
            </button>
          </div>
        </form>
      ) : null}
      {phase.kind === "on" ? (
        <>
          <p data-testid={twoStepTestid.state} data-state="on">
            {removeOnly
              ? t("On. JackiOh still asks for a code from your authenticator app after you sign in. You can turn this off and use the two-step sign-in of your Jlore Studios account instead.")
              : t("On. Signing in asks for a code from your authenticator app.")}
          </p>
          <div className="account-actions">
            <button
              type="button"
              className="link-button"
              data-testid={twoStepTestid.remove}
              onClick={() => {
                setNotice(null);
                setError(null);
                setPhase({ kind: "removing", factorId: phase.factorId });
              }}
            >
              {t("Turn off two-step sign-in")}
            </button>
          </div>
        </>
      ) : null}
      {phase.kind === "removing" ? (
        <>
          <p data-testid={twoStepTestid.state} data-state="removing">
            {removeOnly
              ? t("Turn it off? JackiOh will stop asking for this code.")
              : t("Turn it off? Signing in will ask only for your email and password again.")}
          </p>
          <div className="account-actions">
            <button
              type="button"
              data-testid={twoStepTestid.removeConfirm}
              disabled={busy}
              aria-busy={busy}
              onClick={remove}
            >
              {busy ? t("Turning off…") : t("Turn it off")}
            </button>
            <button
              type="button"
              className="link-button"
              disabled={busy}
              onClick={() => {
                setPhase({ kind: "on", factorId: phase.factorId });
              }}
            >
              {t("Keep it on")}
            </button>
          </div>
        </>
      ) : null}
      {notice !== null ? (
        <p className="notice" data-testid={twoStepTestid.notice} role="status">
          {t(notice)}
        </p>
      ) : null}
      {unkept !== null ? (
        <div data-testid={twoStepTestid.unkept}>
          <p className="notice" role="alert">
            {t(AUTH_NOTICES.sessionNotKept)}
          </p>
          <div className="account-actions">
            <button type="button" data-testid={twoStepTestid.unkeptRetry} onClick={keepAgain}>
              {t("Try again")}
            </button>
          </div>
        </div>
      ) : null}
      {error !== null ? (
        <p className="notice" data-testid={twoStepTestid.error} role="alert">
          {t(error)}
        </p>
      ) : null}
    </div>
  );
}
