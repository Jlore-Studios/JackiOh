// Trailing-slash trimming the site, the dev dashboard and the edge Worker's alerts use: import-free (no
// imports here), so the dashboard can take it through `apps/admin/src/wire.ts` (its README's one rule).
// `net/navigate.ts` re-exports it, so the site's client keeps its import path.

/** Not `/\/+$/`, which scans super-linearly on a long slash run (#4009). */
export function stripTrailingSlashes(path: string): string {
  let end = path.length;
  while (end > 0 && path.charCodeAt(end - 1) === 0x2f) end--;
  return path.slice(0, end);
}
