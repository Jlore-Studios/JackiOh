// Lazy-glob helpers (R388, #4180), with no `import.meta.glob` of their own, so `cards/chinese.ts` can use
// them without `patches/source.ts`'s patches glob: `scripts/github-releases.ts` runs under `tsx`, where
// `import.meta.glob` does not exist, and reads `ChangeList.tsx`, which reads `cards/chinese.ts`.

export type Loader = () => Promise<unknown>;

export function fileStem(path: string): string {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return name.endsWith(".json") ? name.slice(0, -".json".length) : name;
}

export function loadersByStem(glob: Readonly<Record<string, Loader>>): Record<string, Loader> {
  const out: Record<string, Loader> = {};
  for (const [path, loader] of Object.entries(glob)) out[fileStem(path)] = loader;
  return out;
}
