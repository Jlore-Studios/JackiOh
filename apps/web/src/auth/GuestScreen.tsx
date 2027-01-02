// The one screen a visitor meets before their first game (R10420001): the month and year of birth, the box for the
// Terms and the Privacy Policy, and Cloudflare's check. The server decides all three (rule 7). An answer under the
// minimum age is sign-up's refusal, kept by the device for both (R757000).

import { useState, type FormEvent, type ReactElement } from "react";

import { TERMS_VERSION } from "@jackioh/server-config";
import { t } from "../i18n/i18n.ts";
import { ApiRequestError, createDeviceAccount, retryAfterMsOf } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { agreedToCurrentTerms, keepGuest, readGuest } from "../net/guest.ts";
import { paths } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { PageTitle } from "../routes/PageTitle.tsx";
import { Wordmark } from "../routes/Wordmark.tsx";
import { waitInWords } from "./codeInput.ts";
import { BirthMonthYear, CONSENT_MESSAGES, NO_BIRTH_ANSWER, SignUpRefused, TermsAgree, birthOf, type BirthAnswer } from "./ConsentFields.tsx";
import { oldEnough, refuseSignUpHere, signUpRefusedHere } from "./consent.ts";
import { useMsUntil } from "./cooldown.ts";
import { guestTestid } from "./testids.ts";
import Turnstile from "./Turnstile.tsx";

import "./tavern.css";
import "./consent.css";
import "./guest.css";

const CHECK_UNFINISHED = "The check didn't finish. Try again.";
const TERMS_CHANGED = "The terms changed. Reload the page to read them.";
const TOO_MANY = "Too many people on this network are starting to play. Try again in {wait}.";

/** Cloudflare's check: a token works once, so every try after one is a new widget. */
type Check = { kind: "running" } | { kind: "passed"; token: string } | { kind: "failed"; message: string; until: number | null };

/** The other two ways on, for a visitor the check does not let by or who has an account. */
export function GuestWaysOut(): ReactElement {
  return (
    <div className="auth-actions guest-ways-out">
      <a className="link-button" href={paths.login} data-testid={guestTestid.signIn} onClick={followInApp(paths.login)}>
        {t("Sign in")}
      </a>
      <a className="link-button" href={paths.practice} data-testid={guestTestid.practice} onClick={followInApp(paths.practice)}>
        {t("Practice against the AI")}
      </a>
    </div>
  );
}

export type GuestScreenProps = {
  siteKey: string;
  /** This device has its account, kept (`net/guest.ts`). */
  onMade: () => void;
};

export default function GuestScreen({ siteKey, onMade }: GuestScreenProps): ReactElement {
  const [refused, setRefused] = useState(signUpRefusedHere);
  const [birth, setBirth] = useState<BirthAnswer>(NO_BIRTH_ANSWER);
  const [birthError, setBirthError] = useState<string | null>(null);
  const [agreed, setAgreed] = useState(false);
  const [agreeError, setAgreeError] = useState<string | null>(null);
  const [check, setCheck] = useState<Check>({ kind: "running" });
  const [tries, setTries] = useState(0);
  /** Play was pressed: the answers go up as soon as the check has passed. */
  const [playing, setPlaying] = useState(false);
  const waitMs = useMsUntil(check.kind === "failed" ? check.until : null) ?? 0;

  const refuse = (): void => {
    refuseSignUpHere();
    setRefused(true);
  };

  const send = (turnstileToken: string): void => {
    const born = birthOf(birth);
    if (born === null) return;
    // Another tab made the account since this screen opened: every tab plays as the same guest (R10420000).
    const kept = readGuest();
    if (kept !== null && agreedToCurrentTerms(kept)) {
      onMade();
      return;
    }
    createDeviceAccount({ termsVersion: TERMS_VERSION, ...born, turnstileToken }).then(
      ({ key }) => {
        keepGuest(key);
        onMade();
      },
      (cause: unknown) => {
        if (cause instanceof ApiRequestError && cause.code === "under_age") {
          refuse();
          return;
        }
        const wait = retryAfterMsOf(cause);
        const message = cause instanceof ApiRequestError && cause.code === "update_required" ? TERMS_CHANGED : messageOf(cause);
        setPlaying(false);
        setCheck({ kind: "failed", message: wait === null ? message : TOO_MANY, until: wait === null ? null : Date.now() + wait });
      },
    );
  };

  const onSubmit = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    if (playing || check.kind === "failed") return;
    const born = birthOf(birth);
    setBirthError(born === null ? CONSENT_MESSAGES.birthMissing : null);
    setAgreeError(agreed ? null : CONSENT_MESSAGES.agreeMissing);
    if (born === null) {
      document.getElementById(birth.month === "" ? "guest-birth-month" : "guest-birth-year")?.focus();
      return;
    }
    if (!agreed) {
      document.getElementById("guest-agree")?.focus();
      return;
    }
    if (!oldEnough(born.birthYear, born.birthMonth)) {
      refuse();
      return;
    }
    setPlaying(true);
    if (check.kind === "passed") send(check.token);
  };

  const tryAgain = (): void => {
    setCheck({ kind: "running" });
    setTries((count) => count + 1);
  };

  return (
    <div className="app-shell tavern shell-panel" data-testid={guestTestid.screen} data-check={check.kind}>
      <section className="panel panel--auth">
        <Wordmark />
        <PageTitle>{t("Before you play")}</PageTitle>
        {refused ? (
          <>
            <SignUpRefused />
            <div className="auth-actions guest-ways-out">
              <a className="link-button" href={paths.login} data-testid={guestTestid.signIn} onClick={followInApp(paths.login)}>
                {t("Sign in")}
              </a>
            </div>
          </>
        ) : (
          <>
            <form className="form-card" onSubmit={onSubmit} noValidate aria-busy={playing}>
              <p className="auth-hint">{t("You don't need an account. This device is asked once.")}</p>
              <BirthMonthYear
                idPrefix="guest"
                value={birth}
                disabled={playing}
                error={birthError}
                onChange={(next) => {
                  setBirth(next);
                  setBirthError(null);
                }}
              />
              <TermsAgree
                idPrefix="guest"
                checked={agreed}
                disabled={playing}
                error={agreeError}
                onChange={(next) => {
                  setAgreed(next);
                  setAgreeError(null);
                }}
              />
              {check.kind === "failed" ? (
                <>
                  <p className="notice" data-testid={guestTestid.error} role="alert">
                    {waitMs > 0 ? t(check.message, { wait: waitInWords(waitMs) }) : check.until === null ? t(check.message) : t(CHECK_UNFINISHED)}
                  </p>
                  <button type="button" className="button-primary" data-testid={guestTestid.retry} disabled={waitMs > 0} onClick={tryAgain}>
                    {t("Try again")}
                  </button>
                </>
              ) : (
                <>
                  <p className="auth-hint">{t("Cloudflare checks that you're not a program.")}</p>
                  <Turnstile
                    key={tries}
                    siteKey={siteKey}
                    onToken={(token) => {
                      setCheck({ kind: "passed", token });
                      if (playing) send(token);
                    }}
                    onFailed={() => {
                      setPlaying(false);
                      setCheck({ kind: "failed", message: CHECK_UNFINISHED, until: null });
                    }}
                  />
                  <button type="submit" className="button-primary" data-testid={guestTestid.submit} disabled={playing}>
                    {playing ? t("Checking…") : t("Play")}
                  </button>
                </>
              )}
            </form>
            <GuestWaysOut />
          </>
        )}
      </section>
    </div>
  );
}
