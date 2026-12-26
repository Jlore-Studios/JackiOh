// The wording of a sentence the build's static pages write in either language (R9232000): `static-pages.ts` passes its
// Chinese lookup, and English reads as written. No React, no DOM: the Vite config loads this.

export type Say = (english: string, params?: Readonly<Record<string, string | number>>) => string;

/** English: the sentence itself, its `{name}`s filled. */
export const fillWords: Say = (english, params) =>
  english.replace(/\{(\w+)\}/gu, (token, name: string) => (params !== undefined && Object.hasOwn(params, name) ? String(params[name]) : token));
