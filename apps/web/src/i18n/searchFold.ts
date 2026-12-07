// Issue #5769: the one fold every card search reads a query and a card's words through.
// Presentation only (CLAUDE.md rule 7): the engine never sees it.

/** U+2018, U+2019 (a phone's smart punctuation), U+02BC, U+2032 and the acute accent U+00B4, which NFKD would turn into a space and so split a search term in two. */
const APOSTROPHE_MARKS = /[\u2018\u2019\u02BC\u2032\u00B4]/gu;
/** The curly double quotes. */
const DOUBLE_QUOTE_MARKS = /[\u201C\u201D]/gu;
/** What NFKD leaves of an accent. */
const COMBINING_MARKS = /\p{M}/gu;
const APOSTROPHE = "'";
const DOUBLE_QUOTE = '"';

/**
 * `text` as a search compares it: every apostrophe mark a straight `'`, the curly double quotes a
 * straight `"`, accents gone and the case lower. Run it over the query and over what the query is
 * matched against, never over one side alone.
 *
 * The order matters:
 * - The apostrophe marks are mapped before NFKD, which would turn U+00B4 into a space.
 * - NFKD then makes full-width Latin (a Chinese keyboard's `＇`), U+00A0 and U+3000 plain ASCII, and
 *   splits an accented letter into its letter and its combining mark.
 * - The marks are stripped before lower-casing, so `İ` becomes `i` and not `i` and a dot.
 *
 * Hanzi have no decomposition and pass through unchanged. Idempotent.
 */
export function foldForSearch(text: string): string {
  return text
    .replace(APOSTROPHE_MARKS, APOSTROPHE)
    .replace(DOUBLE_QUOTE_MARKS, DOUBLE_QUOTE)
    .normalize("NFKD")
    .replace(COMBINING_MARKS, "")
    .toLowerCase();
}
