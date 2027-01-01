// Every `data-testid` the auth, landing and shell screens render, shared with the Cypress specs. PLAIN
// DATA ONLY, no import: `e2e/` compiles this file on its own. The literals are fixed by
// https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/5-sign-in.md ("Test ids"); a rename here is a rename in every spec that reads it.

export const landingTestid = {
  root: "landing",
  signIn: "landing-sign-in",
  account: "landing-account",
  accountLoading: "landing-account-loading",
  /** #1577: the Play door. */
  play: "landing-play",
  /** #1307: the collection screen. */
  collection: "landing-collection",
  shop: "landing-shop",
  /** R2035000: the quests bookmark. */
  questsBookmark: "landing-quests-bookmark",
  questsCount: "landing-quests-count",
  questsPanel: "landing-quests-panel",
  /** R2875002: the news bookmark. */
  newsBookmark: "landing-news-bookmark",
  newsCount: "landing-news-count",
  newsPanel: "landing-news-panel",
  /** R10420005: a visitor's line and its way to sign up. */
  visitor: "landing-visitor",
  makeAccount: "landing-make-account",
  fan: "landing-card-fan",
  fanLeaving: "landing-fan-leaving",
  hotseat: "landing-hotseat",
  inviteOnly: "landing-invite-only",
  stats: "landing-stats",
  /** R1584000: the floor's stat showcase. */
  showcase: "landing-showcase",
  showcaseTitle: "landing-showcase-title",
  showcaseLine: "landing-showcase-line",
  showcaseStage: "landing-showcase-stage",
  showcaseFx: "landing-showcase-fx",
} as const;

export function landingFanCardTestid(index: number): string {
  return `landing-fan-card-${String(index)}`;
}

export const loginTestid = {
  form: "login-form",
  email: "login-email",
  password: "login-password",
  submit: "login-submit",
  togglePassword: "login-toggle-password",
  error: "login-error",
  mode: "login-mode",
  notice: "login-notice",
  emailError: "login-email-error",
  passwordError: "login-password-error",
  forgot: "login-forgot",
  backToSignIn: "login-back-to-sign-in",
  resend: "login-resend",
  resendCooldown: "login-resend-cooldown",
  linkError: "login-link-error",
  linkErrorSignIn: "login-link-error-sign-in",
  confirmed: "login-confirmed",
  /** R3024000 */
  pressLink: "login-press-link",
  /** R663: an email change's link came back. */
  emailChanged: "login-email-changed",
  sessionExpired: "login-session-expired",
  passwordSaved: "login-password-saved",
  recoveryRefused: "login-recovery-refused",
  recoveryClaim: "login-recovery-claim",
  confirmFirst: "login-confirm-first",
  checkingLink: "login-checking-link",
  linkUnchecked: "login-link-unchecked",
  invited: "login-invited",
  inviteOnly: "login-invite-only",
  checkingSlow: "login-checking-slow",
  recoveryUnchecked: "login-recovery-unchecked",
  linkRetry: "login-link-retry",
  signedInAs: "login-signed-in-as",
  signedInAccount: "login-signed-in-account",
  signedInSignOut: "login-signed-in-sign-out",
  resetCooldown: "login-reset-cooldown",
  resendLead: "login-resend-lead",
  // R664: the email sign-in link and code.
  emailCodeStart: "login-email-code-start",
  code: "login-code",
  codeError: "login-code-error",
  codeSend: "login-code-send",
  codeCooldown: "login-code-cooldown",
  // R665: the authenticator app's step.
  mfaCode: "login-mfa-code",
  mfaCancel: "login-mfa-cancel",
  // R666: one button per configured OAuth provider (`data-provider` names it).
  oauth: "login-oauth",
  // R3217000: the one row Google's and Roblox's buttons sit in.
  oauthRow: "login-oauth-row",
  oauthError: "login-oauth-error",
  // R3147000: beside the Roblox button, how a player who has an account already brings Roblox to it.
  robloxHint: "login-roblox-hint",
  // R3147002: the sign-in that follows removing a new account, to link its provider to the old one.
  linkAfter: "login-link-after",
  // R6985000: a sign-in the device could not keep, with Try again and Continue.
  unkept: "login-unkept",
  unkeptRetry: "login-unkept-retry",
  unkeptContinue: "login-unkept-continue",
  // R2983000: the slot Google's own button is drawn in.
  googleButton: "login-google-button",
} as const;

/** R10222005: `/login` on a site that uses the Jlore Studios login. */
export const sharedLoginTestid = {
  screen: "shared-login",
  signIn: "shared-login-sign-in",
  create: "shared-login-create",
  notice: "shared-login-notice",
  error: "shared-login-error",
} as const;

export const resetTestid = {
  screen: "reset-screen",
  form: "reset-form",
  email: "reset-email",
  password: "reset-password",
  confirm: "reset-confirm",
  togglePassword: "reset-toggle-password",
  submit: "reset-submit",
  error: "reset-error",
  passwordError: "reset-password-error",
  confirmError: "reset-confirm-error",
  noLink: "reset-no-link",
  requestNew: "reset-request-new",
  backToSignIn: "reset-back-to-sign-in",
  username: "reset-username",
  replaces: "reset-replaces",
  leaveConfirm: "reset-leave-confirm",
  stay: "reset-stay",
  leave: "reset-leave",
  // R6985000: a sign-in the device could not keep.
  unkept: "reset-unkept",
  unkeptRetry: "reset-unkept-retry",
  unkeptContinue: "reset-unkept-continue",
} as const;

export const inviteTestid = {
  /** R10222003: the Jlore Studios account's page, to add an address on. */
  jlore: "invite-jlore",
  input: "invite-code-input",
  submit: "invite-submit",
  error: "invite-error",
  paused: "invite-paused",
  notNeeded: "invite-not-needed",
  attempts: "invite-attempts",
  rateLimited: "invite-rate-limited",
  accountEmail: "invite-account-email",
  signOut: "invite-sign-out",
  help: "invite-help",
  goToDecks: "invite-go-to-decks",
  redeemed: "invite-redeemed",
  whereFrom: "invite-where-from",
  playAi: "invite-play-ai",
  refused: "invite-refused",
  unverified: "invite-unverified",
  resend: "invite-resend",
  resendNotice: "invite-resend-notice",
  checkAgain: "invite-check-again",
  checkResult: "invite-check-result",
  /** R3147001 */
  addEmail: "invite-add-email",
  /** #1691: the account read behind the screen failed, and Try again reads it again. */
  accountError: "invite-account-error",
  accountRetry: "invite-account-retry",
} as const;

export const codeFieldTestid = {
  root: "code-field",
  progress: "code-field-progress",
  hint: "code-field-hint",
} as const;

export function codeFieldSegmentTestid(index: number): string {
  return `code-field-segment-${String(index)}`;
}

/** R1435 */
export const usernameTestid = {
  input: "username-field-input",
  preview: "username-field-preview",
  save: "username-field-save",
  error: "username-field-error",
  changed: "username-field-changed",
  prompt: "username-prompt",
  promptSkip: "username-prompt-skip",
  promptError: "username-prompt-error",
} as const;

/** R757000, R757001 */
export const consentTestid = {
  birthMonth: "consent-birth-month",
  birthYear: "consent-birth-year",
  birthError: "consent-birth-error",
  agree: "consent-agree",
  agreeLine: "consent-agree-line",
  agreeError: "consent-agree-error",
  refused: "consent-refused",
  prompt: "consent-prompt",
  changed: "consent-changed",
  submit: "consent-submit",
  error: "consent-error",
} as const;

/** Cloudflare's check, wherever it is drawn (`Turnstile.tsx`). */
export const activateTestid = {
  widget: "activate-widget",
} as const;

/** A visitor's one screen before their first game (R10420000). */
export const guestTestid = {
  screen: "guest-screen",
  submit: "guest-submit",
  error: "guest-error",
  retry: "guest-retry",
  unavailable: "guest-unavailable",
  signIn: "guest-sign-in",
  practice: "guest-practice",
} as const;

export const shellTestid = {
  loading: "gate-loading",
  error: "gate-error",
  retry: "gate-retry",
  home: "gate-home",
  signOut: "gate-sign-out",
  notFound: "not-found",
  notFoundHome: "not-found-home",
  /** #3127, R3127000: the script-free fallback's root in the built 404.html; never `notFound`, which only the client draws. */
  notFoundStatic: "not-found-static",
  slow: "gate-slow",
  loadFailed: "load-failed",
  reload: "load-failed-reload",
  loadFailedHome: "load-failed-home",
  engineLoading: "engine-loading",
  /** #778: the engine's module did not load; the panel's retry is `retry`. */
  engineFailed: "engine-failed",
  /** #7429: the same, on an engine-free screen, in a face's place (`EngineFailedNotice`). */
  engineNotice: "engine-notice",
  engineNoticeRetry: "engine-notice-retry",
} as const;
