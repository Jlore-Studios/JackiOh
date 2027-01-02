// #8814: the state behind a Copy button: it writes to the clipboard, reads Copied for COPIED_MS and says
// when the browser refused. A caller whose value stays on screen ignores `refused` and stays silent; a
// caller with its own words awaits the write's promise instead (#10973).

import { useCallback, useEffect, useRef, useState } from "react";

import { attempt } from "./errors.ts";

/** How long a Copy button reads Copied. */
export const COPIED_MS = 2_000;

export type Copied = {
  /** The last write succeeded, less than `COPIED_MS` ago. */
  copied: boolean;
  /** The last write was refused, or the browser offers no clipboard. It stays until a write succeeds. */
  refused: boolean;
  /**
   * #10973: writes `text` and settles whether it landed: true on success, false on a refusal or a
   * browser with no clipboard (never throws). The flags above still move only while mounted; a
   * caller with its own words awaits this instead of reading them.
   */
  copy: (text: string) => Promise<boolean>;
};

export function useCopied(): Copied {
  const [copied, setCopied] = useState(false);
  const [refused, setRefused] = useState(false);
  const mounted = useRef(true);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    // Set here too: StrictMode runs the cleanup once, then this again on the same ref.
    mounted.current = true;
    return () => {
      mounted.current = false;
      clearTimeout(timer.current);
    };
  }, []);

  const copy = useCallback((text: string): Promise<boolean> => {
    // The clipboard is read inside `attempt`, so a browser with none is a refusal too.
    return attempt(() => navigator.clipboard.writeText(text)).then(
      () => {
        // A write may land after the screen was left: the flags stay, but the promise still
        // tells whether the write landed.
        if (!mounted.current) return true;
        clearTimeout(timer.current);
        setCopied(true);
        setRefused(false);
        timer.current = setTimeout(() => {
          setCopied(false);
        }, COPIED_MS);
        return true;
      },
      () => {
        if (!mounted.current) return false;
        clearTimeout(timer.current);
        setCopied(false);
        setRefused(true);
        return false;
      },
    );
  }, []);

  return { copied, refused, copy };
}
