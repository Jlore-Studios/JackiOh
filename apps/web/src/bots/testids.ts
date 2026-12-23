// The Bot API's screens and controls (#7863, #7864), by test id: the vitest tests and the Cypress specs read these.

export const automatedTestid = {
  badge: "automated-badge",
} as const;

export const botsTestid = {
  screen: "bots-screen",
  notLive: "bots-not-live",
  loading: "bots-loading",
  error: "bots-error",
  retry: "bots-retry",
  mintForm: "bots-mint",
  mintName: "bots-mint-name",
  mintScope: "bots-mint-scope",
  mintDays: "bots-mint-days",
  mintSubmit: "bots-mint-submit",
  mintError: "bots-mint-error",
  minted: "bots-minted",
  mintedToken: "bots-minted-token",
  mintedCopy: "bots-minted-copy",
  mintedDone: "bots-minted-done",
  mintedCopyFailed: "bots-minted-copy-failed",
  list: "bots-list",
  empty: "bots-empty",
  row: "bots-row",
  revoke: "bots-revoke",
  revokeConfirm: "bots-revoke-confirm",
  revokeCancel: "bots-revoke-cancel",
  health: "bots-health",
  reasons: "bots-reasons",
  signal: "bots-signal",
  qualifier: "bots-qualifier",
  arena: "bots-arena",
  developers: "bots-developers",
} as const;

export const arenaTestid = {
  screen: "arena-screen",
  loading: "arena-loading",
  error: "arena-error",
  retry: "arena-retry",
  list: "arena-list",
  empty: "arena-empty",
  row: "arena-row",
  developers: "arena-developers",
} as const;

export const reportBotTestid = {
  button: "report-bot",
  done: "report-bot-done",
  error: "report-bot-error",
} as const;

export const developersTestid = {
  screen: "developers-screen",
  notLive: "developers-not-live",
  openapi: "developers-openapi",
  referenceBot: "developers-reference-bot",
} as const;
