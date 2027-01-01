// The way in for a visitor with no account (§9.4, R10420000), where the gate would send them to sign in: this device's
// own account when it has one, else the one screen that makes it (`GuestScreen.tsx`). Rule 7: the server decides who
// may play as a guest. While `GUEST_PLAY` is off it knows no such address, and the visitor signs in as before.

import { useEffect, useEffectEvent, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { ApiRequestError, getDeviceAccounts, getMe, type MeResponse } from "../net/api.ts";
import { isUnauthorized, onAccountChange, readFailureOf, type ReadFailure } from "../net/gate.ts";
import { agreedToCurrentTerms, forgetGuest, readGuest } from "../net/guest.ts";
import { forgetBattlegroundsLink, forgetRoomLink } from "../net/roomLink.ts";
import { Loading, ShellPanel } from "../shell/Loading.tsx";
import GuestScreen, { GuestWaysOut } from "./GuestScreen.tsx";
import { guestTestid } from "./testids.ts";

type Step =
  | { kind: "reading" }
  | { kind: "ready"; token: string; me: MeResponse }
  | { kind: "asking"; siteKey: string }
  /** Guest play is on, and no account can be made right now (R10417002). */
  | { kind: "unavailable" }
  | { kind: "failed"; failure: ReadFailure }
  | { kind: "signIn" };

/** What this device may do: play as the guest it is, become one, or neither. */
async function resolveGuest(ask: boolean): Promise<Step> {
  const guest = readGuest();
  let refused = false;
  // A game under way is played out under the terms its player agreed to; the next lobby asks again.
  if (guest !== null && (!ask || agreedToCurrentTerms(guest))) {
    try {
      return { kind: "ready", token: guest.key, me: await getMe(guest.key) };
    } catch (cause) {
      if (!isUnauthorized(cause)) throw cause;
      refused = true;
    }
  }
  if (!ask) return { kind: "signIn" };
  try {
    const { siteKey } = await getDeviceAccounts();
    const kept = readGuest();
    // Another tab made the account meanwhile: every tab plays as the same guest.
    if (kept !== null && kept.key !== guest?.key) return await resolveGuest(ask);
    // With guest play on, a refused key is an account that is gone. Off, every key is refused, and this one may return.
    // A key whose terms are old stays until its player agrees to the new ones: a game under way still resumes on it.
    if (refused) forgetGuest();
    return siteKey === null ? { kind: "unavailable" } : { kind: "asking", siteKey };
  } catch (cause) {
    if (cause instanceof ApiRequestError && cause.status === 404) return { kind: "signIn" };
    throw cause;
  }
}

export type GuestGateProps = {
  /** Whether a device with no account is asked for one, as a lobby's link does; a game under way asks nobody. */
  ask: boolean;
  /** What did not load, when the server does not answer. */
  what: string;
  /** Neither a guest nor able to become one: the gate sends them to sign in. */
  onSignIn: () => void;
  children: (account: { token: string; me: MeResponse }) => ReactElement;
};

export default function GuestGate({ ask, what, onSignIn, children }: GuestGateProps): ReactElement {
  const [step, setStep] = useState<Step>({ kind: "reading" });
  const [round, setRound] = useState(0);
  const signIn = useEffectEvent(onSignIn);

  useEffect(() => {
    let canceled = false;
    resolveGuest(ask).then(
      (next) => {
        if (canceled) return;
        if (next.kind === "signIn") signIn();
        // The link is spent: a sign-in later on goes to the menus, not back to this lobby (R3730006).
        if (next.kind === "ready") {
          forgetRoomLink();
          forgetBattlegroundsLink();
        }
        setStep(next);
      },
      (cause: unknown) => {
        // A re-read that fails leaves a guest who is in where they are.
        if (!canceled) setStep((now) => (now.kind === "ready" ? now : { kind: "failed", failure: readFailureOf(cause) }));
      },
    );
    return () => {
      canceled = true;
    };
  }, [ask, round]);

  // A request the server refused as nobody's (`playerRequest`): the account is gone, so the device is asked again.
  useEffect(
    () =>
      onAccountChange(() => {
        setRound((before) => before + 1);
      }),
    [],
  );

  const again = (): void => {
    setStep({ kind: "reading" });
    setRound((before) => before + 1);
  };

  if (step.kind === "ready") return children({ token: step.token, me: step.me });
  if (step.kind === "asking") return <GuestScreen siteKey={step.siteKey} onMade={again} />;
  if (step.kind === "unavailable") {
    return (
      <ShellPanel testId={guestTestid.unavailable}>
        <p className="notice" role="alert">
          {t("Playing as a guest isn't available right now. Try again later.")}
        </p>
        <div className="row">
          <button type="button" className="button-primary" data-testid={guestTestid.retry} onClick={again}>
            {t("Try again")}
          </button>
        </div>
        <GuestWaysOut />
      </ShellPanel>
    );
  }
  if (step.kind === "failed") {
    return (
      <ShellPanel>
        <LoadFailed
          what={what}
          failure={step.failure}
          testId={guestTestid.error}
          retryTestId={guestTestid.retry}
          onRetry={again}
        >
          <GuestWaysOut />
        </LoadFailed>
      </ShellPanel>
    );
  }
  return <Loading what="Loading…" slow skeleton="panel" />;
}
