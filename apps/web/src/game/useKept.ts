// The React hooks rules' way to keep one identity for a value whose contents did not change: state the
// render adjusts (react.dev, "Storing information from previous renders"), never a ref read while rendering.
import { useState } from "react";

/**
 * `value`, or the one an earlier render kept while `same` says the two hold the same contents. A fresh
 * object per render with unchanged contents keeps one identity, so a memo or an effect can depend on it.
 */
export function useKept<T>(value: T, same: (kept: T, next: T) => boolean): T {
  const [kept, setKept] = useState(value);
  if (kept === value || same(kept, value)) return kept;
  setKept(value);
  return value;
}
