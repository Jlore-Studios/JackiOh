// The Jlore pill (#1659, part of #1651; §14.1) in a signed-in top bar; no session or a refused read renders
// nothing. The balance is the server's (rule 7). A new balance is counted to in the number only.

import { useEffect, useRef, useState, type ReactElement } from "react";

import { reducedMotionNow } from "../settings/motion.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { followInApp } from "../routes/nav.tsx";
import JloreMark from "./JloreMark.tsx";
import { useWallet } from "./wallet.ts";
import "./jlore-pill.css";

export const jlorePillTestid = "jlore-pill";

export const JLORE_COUNT_MS = 600;

/** `target` at once, or counted to when it changes and motion is allowed. */
function useCountedTo(target: number | null): number | null {
  const [shown, setShown] = useState<number | null>(target);
  const current = useRef<number | null>(target);

  useEffect(() => {
    const from = current.current;
    const show = (value: number | null): void => {
      current.current = value;
      setShown(value);
    };
    if (target === null || from === null || from === target || reducedMotionNow() || typeof window.requestAnimationFrame !== "function") {
      show(target);
      return;
    }
    let start: number | null = null;
    let frame = 0;
    const step = (now: number): void => {
      start ??= now;
      const done = Math.min(1, (now - start) / JLORE_COUNT_MS);
      show(done >= 1 ? target : Math.round(from + (target - from) * (1 - (1 - done) ** 3)));
      if (done < 1) frame = window.requestAnimationFrame(step);
    };
    frame = window.requestAnimationFrame(step);
    return () => {
      window.cancelAnimationFrame(frame);
    };
  }, [target]);

  return shown;
}

export default function JlorePill(): ReactElement | null {
  useLocale();
  const jlore = useWallet(readSession()?.accessToken ?? null);
  const shown = useCountedTo(jlore);
  if (jlore === null || shown === null) return null;
  return (
    <a
      className="jlore-pill"
      href={paths.shop}
      data-testid={jlorePillTestid}
      aria-label={t("{jlore} Jlore", { jlore: formatNumber(jlore) })}
      title={t("Jlore shop")}
      onClick={followInApp(paths.shop)}
    >
      <JloreMark />
      <span className="jlore-pill__count" aria-hidden="true">
        {formatNumber(shown)}
      </span>
    </a>
  );
}
