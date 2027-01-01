// `/activate`, the step that makes a pending account active (SPEC §9.4, R10423000). The gate has already asked for the
// age check and the terms, so what is left is a confirmed address and Cloudflare's check, whose token goes up with no
// press. The server decides (rule 7): a refusal is shown as received, and only a press tries again (R10423001).

import { useEffect, useEffectEvent, useState, type ReactElement } from "react";

import { AUTH_EMAIL_RESEND_COOLDOWN_SECONDS } from "@jackioh/server-config";
import Address from "../auth/Address.tsx";
import MoveToExisting from "../auth/MoveToExisting.tsx";
import Turnstile from "../auth/Turnstile.tsx";
import { waitInWords } from "../auth/codeInput.ts";
import { deadlineAfter, useAddressCooldown, useMsUntil } from "../auth/cooldown.ts";
import { signOut, signOutLabel, useSigningOut } from "../auth/signOut.ts";
import { activateTestid } from "../auth/testids.ts";
import { formatNumber, t, together } from "../i18n/i18n.ts";
import {
  ApiRequestError,
  activateAccount,
  checkJloreAddress,
  getActivation,
  getMe,
  retryAfterMsOf,
  type ActivationResponse,
  type MeResponse,
} from "../net/api.ts";
import { AUTH_NOTICES, authMessageOf, resendConfirmation } from "../net/auth.ts";
import { messageOf } from "../net/errors.ts";
import { announceAccountChange, callWithRenewal, type RenewedCall } from "../net/gate.ts";
import { jlorePage } from "../net/jlore.ts";
import { loginPath, navigate, paths } from "../net/navigate.ts";
import { pendingEmailEntry } from "../net/session.ts";
import ChangeEmail from "../settings/ChangeEmail.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/tavern.css";
import "../auth/activate.css";

export type ActivateRouteProps = { account: { token: string; me: MeResponse } };

export default function ActivateRoute({ account }: ActivateRouteProps): ReactElement {
  // A changed account gets a fresh screen.
  return <ActivateScreen key={account.me.profile.id} token={account.token} me={account.me} />;
}

type Step =
  | { kind: "reading" }
  | { kind: "checking"; siteKey: string; sending: boolean }
  | { kind: "paused" }
  /** `until`: a rate limit's stated wait (R192), which holds Try again. */
  | { kind: "failed"; message: string; until: number | null }
  | { kind: "done" };

// The server's own words for the same two refusals (`api/activation.rs`), so each reads one way.
const NO_CHECK = "We couldn't run the check right now. Your account is saved; try again in a moment.";
const PAUSED = "New sign-ups are paused right now. Your account is saved; try again later.";
const CHECK_UNFINISHED = "The check didn't finish. Try again.";

function failed(message: string, until: number | null = null): Step {
  return { kind: "failed", message, until };
}

type EmailCheck = "idle" | "checking" | "unchanged" | "failed";

function runningResend(): { address: string; deadline: number } | null {
  const entry = pendingEmailEntry();
  if (entry === null) return null;
  const deadline = deadlineAfter(AUTH_EMAIL_RESEND_COOLDOWN_SECONDS, entry.at);
  return deadline > Date.now() ? { address: entry.address, deadline } : null;
}

/** A call's value, or null once it has sent the browser where the session's end or change leads (R194). */
function valueOf<T>(outcome: RenewedCall<T>): T | null {
  if (outcome.kind === "ok") return outcome.value;
  if (outcome.kind === "signedOut") {
    navigate(outcome.expired ? loginPath({ reason: "expired" }) : loginPath(), { replace: true });
  }
  return null;
}

function ActivateScreen({ token, me }: { token: string; me: MeResponse }): ReactElement {
  const [step, setStep] = useState<Step>({ kind: "reading" });
  /** One per try: a token works once, so each try is a new widget. */
  const [attempt, setAttempt] = useState(0);
  const [unverifiedRefusal, setUnverifiedRefusal] = useState(false);
  const [confirmedHere, setConfirmedHere] = useState(false);
  const active = me.profile.status === "active";
  const done = active || step.kind === "done";
  const unverified = !done && ((!me.emailVerified && !confirmedHere) || unverifiedRefusal);
  const waitMs = useMsUntil(step.kind === "failed" ? step.until : null) ?? 0;
  const leaving = useSigningOut();
  const [jloreAccount] = useState(() => jlorePage("account"));

  // Active already, or now: the hub, whose own gate asks for the username first (R1435).
  useEffect(() => {
    if (active) navigate(paths.play, { replace: true });
  }, [active]);

  const readActivation = useEffectEvent((): Promise<RenewedCall<ActivationResponse>> => callWithRenewal(token, getActivation));

  useEffect(() => {
    if (active || unverified) return;
    let canceled = false;
    readActivation()
      .then((outcome) => {
        if (canceled) return;
        const activation = valueOf(outcome);
        if (activation === null) return;
        if (activation.paused) setStep({ kind: "paused" });
        else if (activation.siteKey === null) setStep(failed(NO_CHECK));
        else setStep({ kind: "checking", siteKey: activation.siteKey, sending: false });
      })
      .catch((cause: unknown) => {
        if (!canceled) setStep(refusedStep(cause));
      });
    return () => {
      canceled = true;
    };
  }, [active, unverified, attempt]);

  function refusedStep(cause: unknown): Step {
    if (cause instanceof ApiRequestError && cause.code === "sign_ups_paused") return { kind: "paused" };
    const wait = retryAfterMsOf(cause);
    return failed(messageOf(cause), wait === null ? null : Date.now() + wait);
  }

  function send(siteKey: string, turnstileToken: string): void {
    setStep({ kind: "checking", siteKey, sending: true });
    callWithRenewal(token, (bearer) => activateAccount(bearer, turnstileToken))
      .then((outcome) => {
        if (valueOf(outcome) === null) return;
        setStep({ kind: "done" });
        announceAccountChange();
      })
      .catch((cause: unknown) => {
        setStep(refusedStep(cause));
        if (!(cause instanceof ApiRequestError)) return;
        if (cause.code === "email_unverified") setUnverifiedRefusal(true);
        // The account is not as this page read it (the terms moved, or a ban): the gate reads it again.
        if (cause.code === "consent_owed" || cause.code === "account_banned") announceAccountChange();
      });
  }

  function tryAgain(): void {
    setStep({ kind: "reading" });
    setAttempt((count) => count + 1);
  }

  const [waitBefore = "", playAi = ""] = together(
    "You can {play} in the meantime: it needs no account.",
    "play against the AI",
  );
  const [practiceBefore = "", practiceAfter = ""] = waitBefore.split("{play}");
  const [signedInAs = "", noAddress = ""] = together("Signed in as", "an account with no email address");
  const title = done ? t("You're in") : unverified ? t("Confirm your email") : t("One last check");

  return (
    <div className="app-shell activate-screen tavern">
      <div className="activate-screen__top">
        <BackLink title={title}>
          <div className="activate-screen__account">
            <span className="activate-screen__who">
              {me.email === null && jloreAccount === null ? signedInAs : t("Signed in as")}{" "}
              <span className="activate-screen__email" data-testid={activateTestid.accountEmail}>
                {me.email ?? (jloreAccount === null ? noAddress : (me.username?.name ?? t("your Jlore Studios account")))}
              </span>
            </span>
            <button
              type="button"
              className="link-button top-bar-button top-bar-button--text"
              data-testid={activateTestid.signOut}
              disabled={leaving}
              aria-busy={leaving}
              onClick={() => {
                signOut();
              }}
            >
              {signOutLabel(leaving)}
            </button>
          </div>
        </BackLink>
      </div>

      <section className="panel panel--auth">
        <Wordmark />

        {done ? (
          <div className="notice" data-testid={activateTestid.done} role="status">
            <p>{t("Your account is active, and online play is open.")}</p>
            <a
              className="button-primary"
              href={paths.play}
              data-testid={activateTestid.goToPlay}
              onClick={followInApp(paths.play)}
            >
              {t("Play")}
            </a>
          </div>
        ) : null}

        {unverified ? (
          <Unverified
            token={token}
            email={me.email}
            jloreAccount={jloreAccount}
            onConfirmed={() => {
              setConfirmedHere(true);
              setUnverifiedRefusal(false);
              setStep({ kind: "reading" });
              announceAccountChange();
            }}
          />
        ) : null}

        {done || unverified ? null : (
          <>
            {step.kind === "reading" || (step.kind === "checking" && step.sending) ? (
              <p className="activate-screen__progress" data-testid={activateTestid.progress} role="status">
                {t("Checking…")}
              </p>
            ) : null}
            {step.kind === "checking" ? (
              <>
                {step.sending ? null : (
                  <p className="activate-screen__progress">
                    {t("Cloudflare is checking that you're not a program. Online play opens by itself once it passes.")}
                  </p>
                )}
                <Turnstile
                  key={attempt}
                  siteKey={step.siteKey}
                  onToken={(turnstileToken) => {
                    send(step.siteKey, turnstileToken);
                  }}
                  onFailed={() => {
                    setStep(failed(CHECK_UNFINISHED));
                  }}
                />
              </>
            ) : null}
            {step.kind === "paused" ? (
              <p className="notice" data-testid={activateTestid.paused} role="status">
                {t(PAUSED)}
              </p>
            ) : null}
            {step.kind === "failed" ? (
              <div className="notice notice--error">
                <p data-testid={activateTestid.error} role="alert">
                  {t(step.message)}
                </p>
                {waitMs > 0 ? (
                  <p data-testid={activateTestid.rateLimited}>
                    {t("This account or network can try again in {wait}.", { wait: waitInWords(waitMs) })}
                  </p>
                ) : null}
              </div>
            ) : null}
            {step.kind === "paused" || step.kind === "failed" ? (
              <button
                type="button"
                className="button-primary"
                data-testid={activateTestid.retry}
                disabled={waitMs > 0}
                onClick={tryAgain}
              >
                {t("Try again")}
              </button>
            ) : null}
          </>
        )}

        {done ? null : (
          <>
            {/* R3147002: a new account a provider made, for a player who meant the account they had. */}
            <MoveToExisting token={token} />
            <p className="activate-screen__practice" data-testid={activateTestid.practice}>
              {practiceBefore}
              <a href={paths.practice} data-testid={activateTestid.playAi} onClick={followInApp(paths.practice)}>
                {playAi}
              </a>
              {practiceAfter}
            </p>
          </>
        )}
      </section>
    </div>
  );
}

type UnverifiedProps = {
  token: string;
  email: string | null;
  /** R10222003: where a Jlore Studios account's address is added; null on a site with its own sign-in. */
  jloreAccount: string | null;
  onConfirmed: () => void;
};

/** §9.4: the address is missing or not confirmed yet, with the ways on: add it, resend the email, check again. */
function Unverified({ token, email, jloreAccount, onConfirmed }: UnverifiedProps): ReactElement {
  const [emailCheck, setEmailCheck] = useState<EmailCheck>("idle");
  const [resendBusy, setResendBusy] = useState(false);
  const [resendNotice, setResendNotice] = useState<string | null>(null);
  const [initialResend] = useState(runningResend);
  const resendCooldown = useAddressCooldown(initialResend);
  const resendWait = email === null ? 0 : resendCooldown.secondsFor(email);

  function checkAgain(): void {
    setEmailCheck("checking");
    // R10222003: the login is asked again first, since it alone knows whether an address was added there.
    const read = jloreAccount === null ? getMe : checkJloreAddress;
    callWithRenewal<{ emailVerified: boolean }>(token, read)
      .then((outcome) => {
        const account = valueOf(outcome);
        if (account?.emailVerified === true) {
          onConfirmed();
          return;
        }
        setEmailCheck(account === null ? "idle" : "unchanged");
      })
      .catch(() => {
        setEmailCheck("failed");
      });
  }

  function resend(address: string): void {
    setResendBusy(true);
    setResendNotice(null);
    resendConfirmation(address)
      .then(() => {
        setResendNotice(AUTH_NOTICES.resendSent);
        resendCooldown.startUntil(address, deadlineAfter(AUTH_EMAIL_RESEND_COOLDOWN_SECONDS, Date.now()));
      })
      .catch((cause: unknown) => {
        setResendNotice(authMessageOf(cause));
      })
      .finally(() => {
        setResendBusy(false);
      });
  }

  // A sentence with an address inside is one entry, split around what is inserted.
  const [confirmBefore = "", confirmAfter = ""] = t(
    "Confirm your email address first: open the link we emailed to {address}, then check again here. If you already have, check again in a moment.",
  ).split("{address}");

  return (
    <div
      className="notice activate-screen__unverified"
      data-testid={activateTestid.unverified}
      role={email === null ? undefined : "status"}
    >
      {jloreAccount !== null ? (
        <div data-testid={activateTestid.addEmail}>
          <p>
            {t("Your Jlore Studios account has no email address yet, and online play needs one. Add it there, then check again here.")}
          </p>
          <p>
            <a href={jloreAccount} target="_blank" rel="noreferrer" data-testid={activateTestid.jlore}>
              {t("Open your Jlore Studios account")}
            </a>
          </p>
        </div>
      ) : email === null ? (
        // R3147001: a sign-up whose provider named no address (Roblox, R3147000) adds one here.
        <div data-testid={activateTestid.addEmail}>
          <p>
            {t(
              "This account has no email address yet. Online play needs a confirmed one: add it here, open the link we email you, then check again.",
            )}
          </p>
          <ChangeEmail adding />
        </div>
      ) : (
        <p>
          {confirmBefore}
          <strong>
            <Address value={email} />
          </strong>
          {confirmAfter}
        </p>
      )}
      <div className="activate-screen__actions">
        <button
          type="button"
          data-testid={activateTestid.checkAgain}
          disabled={emailCheck === "checking"}
          aria-busy={emailCheck === "checking"}
          onClick={checkAgain}
        >
          {emailCheck === "checking" ? t("Checking…") : t("Check again")}
        </button>
        {email === null ? null : (
          <button
            type="button"
            className="link-button"
            data-testid={activateTestid.resend}
            disabled={resendBusy || resendWait > 0}
            onClick={() => {
              resend(email);
            }}
          >
            {resendBusy
              ? t("Sending…")
              : resendWait > 0
                ? t("Send again in {seconds} s", { seconds: formatNumber(resendWait) })
                : t("Resend the confirmation email")}
          </button>
        )}
      </div>
      {emailCheck === "unchanged" || emailCheck === "failed" ? (
        <p data-testid={activateTestid.checkResult} data-result={emailCheck} role="status">
          {emailCheck === "unchanged"
            ? jloreAccount !== null
              ? t("Still no email address there.")
              : t("Still not confirmed. Open the link we emailed, then check again.")
            : t("Couldn't check just now. Try again in a moment.")}
        </p>
      ) : null}
      {resendNotice === null ? null : <p data-testid={activateTestid.resendNotice}>{t(resendNotice)}</p>}
    </div>
  );
}
