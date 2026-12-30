// What an auth screen says of a refused or failed call, whichever sign-in service answered (R160, R192): our own
// sentences only. `net/auth.ts` hands these on, and `net/amplifyAuth.ts` shares them.

import { AUTH_EMAIL_RESEND_COOLDOWN_SECONDS, TOTP_CODE_FORMAT } from "@jackioh/server-config";
import { formatNumber } from "../i18n/i18n.ts";

/** The provider call a refusal came from: the same answer means different things on each. */
export type AuthEndpoint =
  | "signIn"
  | "signUp"
  | "resend"
  | "recover"
  | "updatePassword"
  | "changeEmail"
  | "refresh"
  /** R664: mail a sign-in link and code. */
  | "otp"
  | "verifyOtp"
  /** R665: an authenticator app's code. */
  | "mfaVerify"
  /** R665: managing a factor. */
  | "mfa"
  | "identities";

export type AuthFailure =
  | "credentials"
  | "usernameCredentials"
  /** R1443, R192: a username sign-in rate-limited. */
  | "usernameRateLimited"
  | "signUpRefused"
  | "rateLimited"
  | "emailRateLimited"
  | "weakPassword"
  | "weakPasswordLength"
  | "weakPasswordCharacters"
  | "weakPasswordPwned"
  | "samePassword"
  | "passwordTooLong"
  | "signUpInvalid"
  | "invalidEmail"
  | "emailChangeRefused"
  | "sameEmail"
  | "signupsClosed"
  | "linkExpired"
  | "sessionEnded"
  | "network"
  | "service"
  | "unconfigured"
  | "codeInvalid"
  | "mfaCodeInvalid"
  | "mfaUnavailable"
  | "oauthUnavailable"
  | "oauthFailed"
  /** R3025000: linking off, or the provider's account is another's. */
  | "linkRefused"
  /** R3025000: the only way in stays. */
  | "lastIdentity";

/** R160: account-dependent sign-in and sign-up outcomes use one refusal per endpoint. */
export const SIGN_IN_FAILED_MESSAGE = "That email and password don't match an account.";
/** R1443: the one refusal of a sign-in by username, as the server words it. */
export const USERNAME_SIGN_IN_FAILED_MESSAGE = "That username and password don't match an account.";
export const SIGN_UP_FAILED_MESSAGE = "We couldn't create that account.";

export const AUTH_UNCONFIGURED_MESSAGE = "Sign-in isn't available on this site right now.";

/** Console only. */
export const AUTH_UNCONFIGURED_DETAIL =
  "No auth provider configured: this build was made without VITE_SUPABASE_URL and " +
  "VITE_SUPABASE_PUBLISHABLE_KEY. Set both in the web app's .env (see its .env.example) and rebuild.";

/** R192: account-dependent failures use neutral sentences. */
export const AUTH_MESSAGES: Readonly<Record<AuthFailure, string>> = {
  credentials: SIGN_IN_FAILED_MESSAGE,
  usernameCredentials: USERNAME_SIGN_IN_FAILED_MESSAGE,
  usernameRateLimited:
    "Too many sign-in attempts with that username or from this network. Wait a few minutes, then try again.",
  signUpRefused: SIGN_UP_FAILED_MESSAGE,
  rateLimited: "Too many attempts from this network. Wait a few minutes, then try again.",
  // The site's hourly limit and the per-address wait answer alike (R192), so "up to" an hour.
  emailRateLimited: "We couldn't send an email just now. It may take up to an hour before we can, so try again later.",
  // Provider policy can change, so this client promises no minimum.
  weakPassword: "That password is too weak. Choose a longer one that is harder to guess.",
  weakPasswordLength: "That password is too short. Choose a longer one.",
  weakPasswordCharacters:
    "That password needs more kinds of characters. Mix upper and lower case letters, digits and symbols.",
  weakPasswordPwned: "That password has appeared in a data breach. Choose one you haven't used anywhere else.",
  samePassword: "Choose a password different from your current one.",
  passwordTooLong: "That password is too long. Choose a shorter one.",
  signUpInvalid:
    "Check the email address and the password: one of them can't be used. A long password may be over the limit, so try a shorter one.",
  invalidEmail: "Enter a valid email address.",
  // R160, R663: address refusals must not reveal another account.
  emailChangeRefused: "That address can't be used for this account. Check it, or choose another.",
  sameEmail: "That is already your account's email address.",
  signupsClosed: "New accounts can't be created right now.",
  linkExpired: "That link has expired or was already used. Request a new one below.",
  sessionEnded: "Your session has ended. Sign in again.",
  network: "Couldn't reach the sign-in service. Check your connection and try again.",
  service: "The sign-in service had a problem. Try again in a minute.",
  unconfigured: AUTH_UNCONFIGURED_MESSAGE,
  codeInvalid: "That code didn't work. Check the newest email we sent, or ask for a new code.",
  // The code's length is the server's `TOTP_CODE_FORMAT.length` (rule 9): the sentence is filled here,
  // and the `{count}` key it matches translates it (R711000).
  mfaCodeInvalid: `That code didn't match. Type the ${formatNumber(TOTP_CODE_FORMAT.length)}-digit code your authenticator app shows now.`,
  mfaUnavailable: "Two-step sign-in isn't available on this site right now.",
  oauthUnavailable: "That sign-in option doesn't work in this browser. Sign in with your email instead.",
  oauthFailed: "Signing in with that account didn't finish. Try again, or sign in with your email.",
  linkRefused: "That account couldn't be linked. It may already be linked to another JackiOh account.",
  lastIdentity: "That is this account's only way to sign in, so it stays linked.",
};

/** Unit conversion, not configuration. */
const SECONDS_PER_MINUTE = 60;

function mailInterval(): { span: string; wait: string } {
  const seconds = AUTH_EMAIL_RESEND_COOLDOWN_SECONDS;
  if (seconds % SECONDS_PER_MINUTE === 0) {
    const minutes = seconds / SECONDS_PER_MINUTE;
    if (minutes === 1) return { span: "minute", wait: "a minute" };
    return { span: `${String(minutes)} minutes`, wait: `${String(minutes)} minutes` };
  }
  return { span: `${String(seconds)} seconds`, wait: `${String(seconds)} seconds` };
}

const MAIL_INTERVAL = mailInterval();

/** R192: give every address the same mail-interval notice. */
const MAIL_INTERVAL_NOTE =
  `If one went out in the last ${MAIL_INTERVAL.span}, from any device, this one can't: ` +
  `wait ${MAIL_INTERVAL.wait}, then ask again.`;

export const AUTH_NOTICES: Readonly<{
  signUpSent: string;
  signUpEmailLimitedGoogle: string;
  resendSent: string;
  resetSent: string;
  emailConfirmed: string;
  emailChangeSent: string;
  emailChanged: string;
  sessionExpired: string;
  passwordSaved: string;
  confirmFirst: string;
  checkingLink: string;
  checkingSlow: string;
  linkUnchecked: string;
  recoveryUnchecked: string;
  recoveryElsewhere: string;
  recoveryClaim: string;
  recoveryClaimMismatch: string;
  inviteNeedsPassword: string;
  inviteOnly: string;
  emailCodeSent: string;
  emailCodeOnlySent: string;
  mfaRequired: string;
  mfaEnrolled: string;
  mfaRemoved: string;
  mfaRemovedHere: string;
  signInNotFinished: string;
  sessionNotKept: string;
}> = {
  signUpSent:
    "Check your email for a confirmation link, then sign in. No email after a few minutes? You may already have an account: sign in, or reset your password.",
  // A sign-up over the email limit where Google, which sends no email, is offered. Never a resend's or a reset's (R192).
  signUpEmailLimitedGoogle:
    "We couldn't send an email just now. Continue with Google to start right away, or try again later: email may take up to an hour.",
  resendSent: `If that address has an account waiting for confirmation, a new link is on its way. ${MAIL_INTERVAL_NOTE}`,
  resetSent: `If that address has an account, a reset link is on its way. ${MAIL_INTERVAL_NOTE}`,
  emailConfirmed: "Your email is confirmed. Sign in to continue.",
  // R663: secure email change may require confirmation from both addresses.
  emailChangeSent:
    "Check the new address for a confirmation link. If your current address gets one too, open both. Your email changes once the change is confirmed; until then, sign in with your current one.",
  emailChanged: "Your new email address is confirmed. Sign in with it to continue.",
  sessionExpired: "Your session ended. Sign in again to continue.",
  // R9324005: on Amplify a reset signs nobody in.
  passwordSaved: "Your new password is saved. Sign in with it to continue.",
  confirmFirst: "If you just created this account, open the confirmation link we emailed first.",
  checkingLink: "Checking your link…",
  checkingSlow:
    "This is taking a while. The server may be waking up, which can take up to a minute. Your link is still being checked, so keep this page open.",
  linkUnchecked:
    "We couldn't check that link just now. If your email is confirmed, sign in below; otherwise ask for a new link.",
  recoveryUnchecked:
    "We couldn't check your password reset link just now. Try again in a moment, or ask for a new reset link.",
  recoveryElsewhere:
    "That password reset link can't be used here. Each link works only once, so ask for a new one below.",
  // R193: claim a reset link from another browser without displaying its address.
  recoveryClaim:
    "This reset link was asked for on another device or browser. To use it here, type your account's email address. If you didn't ask to reset your password, don't use this link.",
  recoveryClaimMismatch: "That isn't the address this reset link was sent to. Type your account's email address.",
  inviteNeedsPassword:
    "You've been invited. Your account needs a password before you can sign in: ask for a link to set one below.",
  inviteOnly: "Online play needs an invite code, which you enter after confirming your email.",
  // R664, R192: the same notice serves every address.
  emailCodeSent:
    `If that address has a confirmed account, an email with a sign-in link and a code is on its way. ` +
    `Open the link in this browser, or type the code below. ${MAIL_INTERVAL_NOTE}`,
  // R9324005: Amplify's email holds a code and no link.
  emailCodeOnlySent: `If that address has a confirmed account, an email with a sign-in code is on its way. Type the code below. ${MAIL_INTERVAL_NOTE}`,
  mfaRequired: `This account uses two-step sign-in. Type the ${formatNumber(TOTP_CODE_FORMAT.length)}-digit code your authenticator app shows.`,
  mfaEnrolled: "Two-step sign-in is on. Signing in from now on asks for a code from your authenticator app.",
  mfaRemoved: "Two-step sign-in is off. Signing in asks only for your email and password again.",
  // R10222005: with the Jlore Studios login, which may ask for a code of its own.
  mfaRemovedHere: "JackiOh doesn't ask for a code anymore.",
  signInNotFinished: "Signing in didn't finish. Try again.",
  // R6985000: the device refused the session, so a reload would sign the player out.
  sessionNotKept:
    "You're signed in for now, but this device couldn't keep your sign-in. Reloading or closing this tab will sign you out.",
};

const WEAK_PASSWORD_ALSO: Readonly<Partial<Record<AuthFailure, string>>> = {
  weakPasswordCharacters: "It also needs more kinds of characters: mix upper and lower case letters, digits and symbols.",
  weakPasswordPwned: "It has also appeared in a data breach, so choose one you haven't used anywhere else.",
};

/** A provider refusal reduced to our own messages. */
export class AuthError extends Error {
  readonly failure: AuthFailure;

  constructor(failure: AuthFailure, alsoFailed: readonly AuthFailure[] = []) {
    const also = alsoFailed.map((reason) => WEAK_PASSWORD_ALSO[reason]).filter((line) => line !== undefined);
    super([AUTH_MESSAGES[failure], ...also].join(" "));
    this.name = "AuthError";
    this.failure = failure;
  }
}

/** What an auth screen shows for a failure: only our own sentences, so anything not an `AuthError` is a fault. */
export function authMessageOf(cause: unknown): string {
  return cause instanceof AuthError ? cause.message : AUTH_MESSAGES.service;
}

/** The one plain refusal of each call (R160). */
export function genericRefusal(endpoint: AuthEndpoint): AuthFailure {
  switch (endpoint) {
    case "signIn":
      return "credentials";
    case "signUp":
      return "signUpRefused";
    case "resend":
    case "recover":
    case "updatePassword":
    case "changeEmail":
      return "service";
    case "refresh":
      return "sessionEnded";
    case "otp":
    case "mfa":
      return "service";
    case "verifyOtp":
      return "codeInvalid";
    case "mfaVerify":
      return "mfaCodeInvalid";
    case "identities":
      return "service";
  }
}
