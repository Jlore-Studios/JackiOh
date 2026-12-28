// Issue #5769: the one fold every card search reads a query and a card's words through.
// Presentation only (rule 7): the engine never sees it.

const APOSTROPHE_MARKS = /[\u2018\u2019\u02BC\u2032\u00B4]/gu;
const DOUBLE_QUOTE_MARKS = /[\u201C\u201D]/gu;
const COMBINING_MARKS = /\p{M}/gu;
/** The letters NFKD has no plain letter for: a Turkish reader's `ı`, a Vietnamese one's `đ`. */
const DOTLESS_I = /ı/gu;
const STROKED_D = /[đĐ]/gu;
const APOSTROPHE = "'";
const DOUBLE_QUOTE = '"';

/**
 * `text` as a search compares it: apostrophe marks a straight `'`, curly double quotes a straight `"`, accents gone, case lower. Run it over
 * the query and over what it is matched against, never one side alone. The order matters:
 * - Apostrophe marks are mapped before NFKD, which would turn U+00B4 into a space.
 * - NFKD makes full-width Latin, U+00A0 and U+3000 plain ASCII and splits an accented letter from its mark.
 * - Marks are stripped before lower-casing, so `İ` becomes `i` and not `i` and a dot.
 * Hanzi pass through unchanged. Idempotent.
 */
export function foldForSearch(text: string): string {
  return text
    .replace(APOSTROPHE_MARKS, APOSTROPHE)
    .replace(DOUBLE_QUOTE_MARKS, DOUBLE_QUOTE)
    .normalize("NFKD")
    .replace(COMBINING_MARKS, "")
    .replace(DOTLESS_I, "i")
    .replace(STROKED_D, "d")
    .toLowerCase();
}
