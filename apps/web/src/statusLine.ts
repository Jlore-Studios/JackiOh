// One deferred sentence for a status or refusal line (R711000): what the line says is worked
// out when it is drawn, never stored, so a stored sentence cannot go stale on a language switch.
// The English stays inline in a `t()` call at the draw site, which `i18n.test.ts` scans for.
/** What a status line says, worded when it is drawn, so a language switch changes it too. */
export type StatusLine = { say: () => string };
