/** R8395000: a catalog text as its face prints it, a Heroic face's option lines dropped (its `Heroic:` line stays). */
export function withoutHeroicOptions(text: string): string {
  const lines = text.split("\n");
  const at = lines.findIndex((line) => line.startsWith("Heroic: "));
  if (at < 0) return text;
  const names = (lines[at] ?? "").slice("Heroic: ".length).replace(/\.$/u, "").split(/, | or /u);
  return lines.filter((line, index) => index <= at || !names.some((name) => line.startsWith(`${name}: `))).join("\n");
}
