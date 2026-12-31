// `/invite` — the pending-account code screen (SPEC §9.4, BUILD M6-T1).
// R145/§9.8: render code and account refusals as received; identical code errors are a security property.
// R192/R109/R194: waits and messages come from the server; renew or retry once.
// R191 reads input without guessing; config is R79/R104 (CLAUDE.md rule 9).

import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { readCodeInput } from "@jackioh/shared";

import {
  AUTH_EMAIL_RESEND_COOLDOWN_SECONDS,
  CODE_ATTEMPT_WINDOW_SECONDS,
  CODE_STATUS_RECHECK_FLOOR_SECONDS,
} from "@jackioh/server-config";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import Address from "../auth/Address.tsx";
import CodeField from "../auth/CodeField.tsx";
import MoveToExisting from "../auth/MoveToExisting.tsx";
import { deadlineAfter, useAddressCooldown, useMsUntil } from "../auth/cooldown.ts";
import { INVITE_CODE_FORMAT, attemptsText, waitInWords } from "../auth/codeInput.ts";
import { inviteTestid } from "../auth/testids.ts";
import { formatNumber, t, together } from "../i18n/i18n.ts";
import {
  ApiRequestError,
  checkJloreAddress,
  getCodeStatus,
  getMe,
  redeemCode,
  retryAfterMsOf,
  type CodeStatusResponse,
  type MeResponse,
} from "../net/api.ts";
import { AUTH_NOTICES, authMessageOf, resendConfirmation } from "../net/auth.ts";
import { announceAccountChange, callWithRenewal, useAccount, type Account } from "../net/gate.ts";
import { jlorePage } from "../net/jlore.ts";
import { loginPath, navigate, paths } from "../net/navigate.ts";
import { pendingEmailEntry } from "../net/session.ts";
import { signOut, signOutLabel, useSigningOut } from "../auth/signOut.ts";
import { BackLink, followInApp } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";
import ChangeEmail from "../settings/ChangeEmail.tsx";
import { messageOf } from "../net/errors.ts";

import "../auth/tavern.css";

export const INVITE_CODE_INPUT = inviteTestid.input;
export const INVITE_SUBMIT = inviteTestid.submit;
export const INVITE_ERROR = inviteTestid.error;
/** The operator paused redemption (R4131000): the screen says so instead of guessing after a 503. */
export const INVITE_PAUSED = inviteTestid.paused;
/** An active account reached the code screen; redemption is not for it. */
export const INVITE_NOT_NEEDED = inviteTestid.notNeeded;

/** `setTimeout`'s own ceiling (a signed 32-bit millisecond count); a longer wait fires at once. */
const LONGEST_TIMER_MS = 2_147_483_647;
/** Unit conversions, not configuration. */
const MS_PER_SECOND = 1000;

/** A rate-limited refusal (R192): its stated wait and the deadline it makes, both null if none. */
type RateLimit = { retryAfterMs: number | null; until: number | null };

function isRateLimited(cause: unknown): cause is ApiRequestError {
  return cause instanceof ApiRequestError && (cause.status === 429 || cause.code === "rate_limited");
}

function isPausedRefusal(cause: unknown): boolean {
  return cause instanceof ApiRequestError && cause.status === 503 && cause.code === "unavailable";
}

/** Never says which limit (account or network) refused; the server's error says what happened. */
function waitText(leftMs: number | null): string {
  if (leftMs === null) return t("This account or network can try again in a few minutes.");
  return t("This account or network can try again in {wait}.", { wait: waitInWords(leftMs) });
}

type StatusRead = { status: CodeStatusResponse; at: number };

function statusDeadlines(read: StatusRead | null): { pausedUntil: number | null; triesBackAt: number | null } {
  if (read === null) return { pausedUntil: null, triesBackAt: null };
  const { status, at } = read;
  const pausedUntil = status.redemptionEnabled ? null : at + Math.max(0, status.retryAfterMs);
  const out = status.attemptsRemaining !== undefined && status.attemptsRemaining <= 0;
  // A server from before R192's wait sends none: the whole window is the upper bound.
  const triesBackAt = out
    ? at + Math.max(0, status.attemptsRetryAfterMs ?? CODE_ATTEMPT_WINDOW_SECONDS * MS_PER_SECOND)
    : null;
  return { pausedUntil, triesBackAt };
}

function recheckAt(read: StatusRead | null): number | null {
  const { pausedUntil, triesBackAt } = statusDeadlines(read);
  const due = [pausedUntil, triesBackAt].filter((deadline): deadline is number => deadline !== null);
  if (read === null || due.length === 0) return null;
  return Math.max(Math.min(...due), read.at + CODE_STATUS_RECHECK_FLOOR_SECONDS * MS_PER_SECOND);
}

/** Runs when a deadline passes or the page wakes; retry is throttled so a failed re-read is not final. */
function useWhenDue(deadline: number | null, onDue: () => void): void {
  const latest = useRef(onDue);
  useLayoutEffect(() => {
    latest.current = onDue;
  }, [onDue]);
  const lastRun = useRef<number | null>(null);

  useEffect(() => {
    if (deadline === null) return;
    let timer: number | undefined;
    const check = (): void => {
      window.clearTimeout(timer);
      const now = Date.now();
      if (now < deadline) {
        timer = window.setTimeout(check, Math.min(deadline - now, LONGEST_TIMER_MS));
        return;
      }
      if (lastRun.current !== null && now - lastRun.current < CODE_STATUS_RECHECK_FLOOR_SECONDS * MS_PER_SECOND) return;
      lastRun.current = now;
      latest.current();
    };
    const onWake = (): void => {
      if (document.visibilityState !== "hidden") check();
    };
    check();
    document.addEventListener("visibilitychange", onWake);
    window.addEventListener("pageshow", onWake);
    window.addEventListener("focus", onWake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onWake);
      window.removeEventListener("pageshow", onWake);
      window.removeEventListener("focus", onWake);
    };
  }, [deadline]);
}

type EmailCheck = "idle" | "checking" | "unchanged" | "failed";

export type InviteRouteProps = {
  account?: { token: string; me: MeResponse };
};

export default function InviteRoute({ account }: InviteRouteProps = {}) {
  // A changed account gets a fresh screen.
  if (account !== undefined) {
    return (
      <InviteScreen
        key={account.me.profile.id}
        account={{ kind: "ready", token: account.token, me: account.me }}
      />
    );
  }
  return <StandaloneInvite />;
}

function StandaloneInvite() {
  const account = useAccount();
  // Do not redraw a screen already in use when its first account read arrives.
  const readyId = account.kind === "ready" ? account.me.profile.id : null;
  const [seen, setSeen] = useState<{ id: string | null; generation: number }>({ id: null, generation: 0 });
  if (readyId !== null && readyId !== seen.id) {
    setSeen({ id: readyId, generation: seen.id === null ? seen.generation : seen.generation + 1 });
  }
  return <InviteScreen key={seen.generation} account={account} />;
}

/** R145's code-dependent refusal: the one sentence for a missing, expired or exhausted code. */
function isCodeRefusal(cause: unknown): boolean {
  return cause instanceof ApiRequestError && cause.code === "invalid_code";
}

/** §9.4 step 1: the account's email is not confirmed (or the server could not tell that it is). */
function isUnverifiedRefusal(cause: unknown): boolean {
  return cause instanceof ApiRequestError && cause.code === "email_unverified";
}

function runningResend(): { address: string; deadline: number } | null {
  const entry = pendingEmailEntry();
  if (entry === null) return null;
  const deadline = deadlineAfter(AUTH_EMAIL_RESEND_COOLDOWN_SECONDS, entry.at);
  return deadline > Date.now() ? { address: entry.address, deadline } : null;
}

function InviteScreen({ account }: { account: Account }) {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [statusRead, setStatusRead] = useState<StatusRead | null>(null);
  const status = statusRead?.status ?? null;
  const [submitting, setSubmitting] = useState(false);
  const [rateLimit, setRateLimit] = useState<RateLimit | null>(null);
  /** Bumped after every refusal, so the attempts count is read again (B21). */
  const [statusReads, setStatusReads] = useState(0);
  /** The code R145's error just refused: Redeem stays off while the field still holds it. */
  const [refusedCode, setRefusedCode] = useState<string | null>(null);
  const [unverifiedRefusal, setUnverifiedRefusal] = useState(false);
  const [resendBusy, setResendBusy] = useState(false);
  const [resendNotice, setResendNotice] = useState<string | null>(null);
  const [initialResend] = useState(runningResend);
  const resendCooldown = useAddressCooldown(initialResend);
  const leaving = useSigningOut();
  const [jloreAccount] = useState(() => jlorePage("account"));
  const [emailCheck, setEmailCheck] = useState<EmailCheck>("idle");
  const [confirmedHere, setConfirmedHere] = useState(false);
  const codeRef = useRef(code);
  useLayoutEffect(() => {
    codeRef.current = code;
  }, [code]);
  /** A refusal puts the caret back in the field once it unlocks. */
  const focusField = useRef(false);
  const [redeemed, setRedeemed] = useState(false);
  const redeemedRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (redeemed) redeemedRef.current?.focus();
  }, [redeemed]);

  // A fresh account read starts the unverified address's checks over.
  const me = account.kind === "ready" ? account.me : null;
  const [meSeen, setMeSeen] = useState(me);
  if (me !== meSeen) {
    setMeSeen(me);
    setUnverifiedRefusal(false);
    setConfirmedHere(false);
    setEmailCheck((check) => (check === "checking" ? check : "idle"));
  }

  useEffect(() => {
    if (submitting || !focusField.current) return;
    focusField.current = false;
    document.getElementById(INVITE_CODE_INPUT)?.focus();
  }, [submitting]);

  useEffect(() => {
    if (account.kind !== "anonymous") return;
    navigate(account.reason === "expired" ? loginPath({ reason: "expired" }) : loginPath(), {
      replace: true,
    });
  }, [account]);

  const token = account.kind === "ready" ? account.token : null;

  useEffect(() => {
    if (token === null) return;
    let canceled = false;
    // Status-read failure retains known status; an unauthorised read renews once (R194).
    callWithRenewal(token, getCodeStatus)
      .then((outcome) => {
        if (canceled) return;
        if (outcome.kind === "ok") setStatusRead({ status: outcome.value, at: Date.now() });
        else if (outcome.kind === "signedOut") {
          navigate(outcome.expired ? loginPath({ reason: "expired" }) : loginPath(), { replace: true });
        }
      })
      .catch(() => undefined);
    return () => {
      canceled = true;
    };
  }, [token, statusReads]);

  useWhenDue(recheckAt(statusRead), () => {
    setStatusReads((count) => count + 1);
  });

  useWhenDue(rateLimit?.until ?? null, () => {
    setRateLimit(null);
    setError(null);
    setStatusReads((count) => count + 1);
  });

  const { pausedUntil, triesBackAt } = statusDeadlines(statusRead);
  const pausedLeftMs = useMsUntil(pausedUntil);
  const triesBackInMs = useMsUntil(triesBackAt);
  const rateLimitLeftMs = useMsUntil(rateLimit?.until ?? null);

  const complete = readCodeInput(code, INVITE_CODE_FORMAT).complete;
  const paused = status !== null && !status.redemptionEnabled;
  const active = account.kind === "ready" && !account.me.needsInviteCode;
  const done = active || redeemed;
  const attemptsRemaining = status?.attemptsRemaining;
  const outOfAttempts = attemptsRemaining !== undefined && attemptsRemaining <= 0;
  const refusedAgain = refusedCode !== null && code === refusedCode;
  const canSubmit =
    token !== null &&
    complete &&
    !paused &&
    !submitting &&
    !outOfAttempts &&
    rateLimit === null &&
    !done &&
    !refusedAgain;
  const email = me?.email ?? null;
  const unverified =
    me !== null && me.needsInviteCode && ((!me.emailVerified && !confirmedHere) || unverifiedRefusal);
  const resendWait = email === null ? 0 : resendCooldown.secondsFor(email);

  /** A confirmed address announces a fresh gate read; a failed check leaves this screen intact. */
  function checkAgain(): void {
    if (token === null || emailCheck === "checking") return;
    setEmailCheck("checking");
    // R10222003: the login is asked again first, since it alone knows whether an address was added there.
    const read = jloreAccount === null ? getMe : checkJloreAddress;
    callWithRenewal<{ emailVerified: boolean }>(token, read)
      .then((outcome) => {
        if (outcome.kind === "signedOut") {
          navigate(outcome.expired ? loginPath({ reason: "expired" }) : loginPath(), { replace: true });
          return;
        }
        if (outcome.kind === "switched") {
          setEmailCheck("idle");
          return;
        }
        if (outcome.value.emailVerified) {
          setConfirmedHere(true);
          setUnverifiedRefusal(false);
          setEmailCheck("idle");
          announceAccountChange();
          return;
        }
        setEmailCheck("unchanged");
      })
      .catch(() => {
        setEmailCheck("failed");
      });
  }

  /** R194 renews an unauthorised token once; never resend after sign-out or account switch. */
  async function redeemWithRenewal(bearer: string, sent: string): Promise<"redeemed" | "stopped"> {
    const outcome = await callWithRenewal(bearer, (token) => redeemCode(token, sent));
    if (outcome.kind === "ok") return "redeemed";
    if (outcome.kind === "signedOut") {
      navigate(outcome.expired ? loginPath({ reason: "expired" }) : loginPath(), { replace: true });
    }
    return "stopped";
  }

  function submit(): void {
    if (token === null || !canSubmit) return;
    const sent = code;
    setSubmitting(true);
    setError(null);
    redeemWithRenewal(token, sent)
      .then((outcome) => {
        if (outcome === "redeemed") setRedeemed(true);
      })
      .catch((cause: unknown) => {
        if (isCodeRefusal(cause)) {
          // Never show a refusal under a different code.
          if (codeRef.current !== sent) {
            setStatusReads((count) => count + 1);
            return;
          }
          setRefusedCode(sent);
          focusField.current = true;
        }
        if (isUnverifiedRefusal(cause)) setUnverifiedRefusal(true);
        // R145/R192 distinctions live in the server's message; only the adjacent wait is ours.
        setError(messageOf(cause));
        if (isRateLimited(cause)) {
          const wait = retryAfterMsOf(cause);
          setRateLimit({ retryAfterMs: wait, until: wait === null ? null : Date.now() + wait });
        }
        if (isPausedRefusal(cause)) {
          setStatusRead((read) => ({
            status: { ...(read?.status ?? { retryAfterMs: 0 }), redemptionEnabled: false, retryAfterMs: 0 },
            at: Date.now(),
          }));
        }
        if (cause instanceof ApiRequestError && cause.status === 409) announceAccountChange();
        // R757000, R757001: consent owed (the terms changed): the gate reads the account again.
        if (cause instanceof ApiRequestError && cause.code === "consent_owed") announceAccountChange();
        setStatusReads((count) => count + 1);
      })
      .finally(() => {
        setSubmitting(false);
      });
  }

  function resend(): void {
    if (email === null || resendBusy || resendWait > 0) return;
    const address = email;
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

  const helpId = `${INVITE_CODE_INPUT}-help`;

  // A sentence with an address or a link inside is one entry, split around what is inserted.
  const [confirmBefore = "", confirmAfter = ""] = t(
    "Confirm your email address first: open the link we emailed to {address}, then check again here. If you already have, check again in a moment.",
  ).split("{address}");
  const [noCode = "", playAi = ""] = together(
    "No code yet? Online play is invite-only for now, and the JackiOh team hands out the codes. In the meantime, {play}, which needs no code.",
    "play against the AI",
  );
  const [noCodeBefore = "", noCodeAfter = ""] = noCode.split("{play}");
  const [signedInAs = "", noAddress = ""] = together("Signed in as", "an account with no email address");

  const title = redeemed ? t("You're in") : active ? t("You're all set") : t("Enter your invite code");

  return (
    <div className="app-shell invite-screen tavern">
      <div className="invite-screen__top">
        <BackLink title={title}>
          <div className="invite-screen__account">
            {account.kind === "ready" ? (
              <span className="invite-screen__who">
                {email === null && jloreAccount === null ? signedInAs : t("Signed in as")}{" "}
                <span className="invite-screen__email" data-testid={inviteTestid.accountEmail}>
                  {email ?? (jloreAccount === null ? noAddress : (me?.username?.name ?? t("your Jlore Studios account")))}
                </span>
              </span>
            ) : null}
            <button
              type="button"
              className="link-button top-bar-button top-bar-button--text"
              data-testid={inviteTestid.signOut}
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

      {/* Two parts, so a phone held sideways can set them side by side (auth/tavern.css): the wordmark
          and what stands in the way beside the code field. Elsewhere they are one column. */}
      <section className="panel panel--auth panel--split">
        <div className="auth-board__head">
          <Wordmark />

          {redeemed ? (
            <div className="notice" data-testid={inviteTestid.redeemed} role="status" tabIndex={-1} ref={redeemedRef}>
              <p>{t("Your invite code worked: online play is open. Build your decks, then find a match.")}</p>
              <a
                className="button-primary"
                href={paths.decks}
                data-testid={inviteTestid.goToDecks}
                onClick={followInApp(paths.decks)}
              >
                {t("Build your decks")}
              </a>
            </div>
          ) : null}

          {account.kind === "error" ? (
            <LoadFailed
              what={t("Your account didn't load.")}
              failure={account}
              onRetry={() => {
                account.retry?.();
              }}
              testId={inviteTestid.accountError}
              retryTestId={inviteTestid.accountRetry}
            />
          ) : null}

          {active && !redeemed ? (
            <div className="notice">
              <p data-testid={INVITE_NOT_NEEDED}>{t("This account is already active and needs no invite code.")}</p>
              <a
                className="button-primary"
                href={paths.decks}
                data-testid={inviteTestid.goToDecks}
                onClick={followInApp(paths.decks)}
              >
                {t("Go to your decks")}
              </a>
            </div>
          ) : null}

          {paused && !done ? (
            <p
              className="notice"
              data-testid={INVITE_PAUSED}
              data-retry-after-ms={String(status?.retryAfterMs ?? 0)}
            >
              {pausedLeftMs !== null && pausedLeftMs > 0
                ? t("Invite code redemption is paused. Try again in {wait}.", { wait: waitInWords(pausedLeftMs) })
                : t("Invite code redemption is paused. Try again later.")}
            </p>
          ) : null}

          {unverified && !done ? (
            <div
              className="notice invite-screen__unverified"
              data-testid={inviteTestid.unverified}
              role={email === null ? undefined : "status"}
            >
              {jloreAccount !== null ? (
                <div data-testid={inviteTestid.addEmail}>
                  <p>
                    {t("Your Jlore Studios account has no email address yet, and an invite code needs one. Add it there, then check again here.")}
                  </p>
                  <p>
                    <a href={jloreAccount} target="_blank" rel="noreferrer" data-testid={inviteTestid.jlore}>
                      {t("Open your Jlore Studios account")}
                    </a>
                  </p>
                </div>
              ) : email === null ? (
                // R3147001: a sign-up whose provider named no address (Roblox, R3147000) adds one here;
                // §9.4 step 1 asks for it confirmed, and Check again reads the account once it is.
                <div data-testid={inviteTestid.addEmail}>
                  <p>
                    {t(
                      "This account has no email address yet. An invite code needs a confirmed one: add it here, open the link we email you, then check again.",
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
              <div className="invite-screen__actions">
                <button
                  type="button"
                  data-testid={inviteTestid.checkAgain}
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
                    data-testid={inviteTestid.resend}
                    disabled={resendBusy || resendWait > 0}
                    onClick={resend}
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
                <p data-testid={inviteTestid.checkResult} data-result={emailCheck} role="status">
                  {emailCheck === "unchanged"
                    ? jloreAccount !== null
                      ? t("Still no email address there.")
                      : t("Still not confirmed. Open the link we emailed, then check again.")
                    : t("Couldn't check just now. Try again in a moment.")}
                </p>
              ) : null}
              {resendNotice === null ? null : <p data-testid={inviteTestid.resendNotice}>{t(resendNotice)}</p>}
            </div>
          ) : null}

          {/* R3147002: a new account a provider made, for a player who meant the account they had. */}
          {token !== null && me !== null && me.needsInviteCode && !done ? <MoveToExisting token={token} /> : null}
        </div>

        <div className="auth-board__body">
          {done ? null : (
            <form
              className="form-card invite-screen__form"
              noValidate
              onSubmit={(event) => {
                event.preventDefault();
                submit();
              }}
            >
              {/* Named for a screen reader; on screen the title right above already says it. */}
              <label className="invite-screen__label" htmlFor={INVITE_CODE_INPUT}>
                {t("Invite code")}
              </label>
              <CodeField
                id={INVITE_CODE_INPUT}
                value={code}
                describedBy={helpId}
                // Locked while a code is being redeemed, so the answer is about the code on screen.
                disabled={submitting}
                onChange={(next) => {
                  setCode(next.formatted);
                  // The refusal was about the code as it was; a rate limit's wait still stands.
                  if (rateLimit === null) setError(null);
                  // A waitless rate limit ends at a code change, so the button never looks dead; the server decides.
                  if (rateLimit !== null && rateLimit.retryAfterMs === null) {
                    setRateLimit(null);
                    setError(null);
                  }
                }}
              />
              {/* One short line between the field and Redeem: the four groups and the count under
                  them already show the shape, so this only says what a paste may carry. */}
              <p className="invite-screen__help" id={helpId} data-testid={inviteTestid.help}>
                {t("Paste it as is: case and dashes don't matter.")}
              </p>

              {attemptsRemaining === undefined || rateLimit !== null ? null : (
                <p
                  className="invite-screen__attempts"
                  data-testid={inviteTestid.attempts}
                  data-remaining={String(attemptsRemaining)}
                >
                  {attemptsText(
                    attemptsRemaining,
                    // A wait only when the server stated one; the window's upper bound is not said.
                    outOfAttempts && status?.attemptsRetryAfterMs !== undefined ? triesBackInMs : null,
                  )}
                </p>
              )}

              <button
                type="submit"
                className="button-primary"
                data-testid={INVITE_SUBMIT}
                disabled={!canSubmit}
                aria-busy={submitting}
              >
                {submitting ? t("Redeeming…") : t("Redeem")}
              </button>
            </form>
          )}

          {error === null && rateLimit === null ? null : (
            <div className="invite-screen__refusal">
              {error === null ? null : (
                <p className="notice" data-testid={INVITE_ERROR} role="alert">
                  {t(error)}
                </p>
              )}
              {rateLimit === null ? null : (
                <div
                  className="notice notice--error invite-screen__wait"
                  data-testid={inviteTestid.rateLimited}
                  {...(rateLimit.retryAfterMs === null
                    ? {}
                    : { "data-retry-after-ms": String(rateLimit.retryAfterMs) })}
                >
                  {waitText(rateLimitLeftMs)}
                </div>
              )}
            </div>
          )}

          {refusedAgain ? (
            // The same for every refused code: it says nothing about which failure this was (R145).
            <p className="invite-screen__help" data-testid={inviteTestid.refused}>
              {t("Change the code to try again.")}
            </p>
          ) : null}

          {done ? null : (
            // Under Redeem, so it never stands between the field and the button.
            <p className="invite-screen__where" data-testid={inviteTestid.whereFrom}>
              {noCodeBefore}
              <a href={paths.practice} data-testid={inviteTestid.playAi} onClick={followInApp(paths.practice)}>
                {playAi}
              </a>
              {noCodeAfter}
            </p>
          )}
        </div>
      </section>
    </div>
  );
}
