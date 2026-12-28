// What stands for an augment or a hero power until each has a picture of its own (#9963).

const MARK_LETTERS = 2;

/** The first letters of a name's words, for a hero power as for an augment. */
export function markOf(name: string): string {
  const words = name.split(/[\s:'\u2019-]+/u).filter((word) => word !== "");
  const letters = words.length === 1 ? [...(words[0] ?? "")] : words.map((word) => [...word][0] ?? "");
  return letters.slice(0, MARK_LETTERS).join("");
}
