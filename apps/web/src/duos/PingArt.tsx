// The five pings' drawings (#8998), in the emoji emotes' style (R1345): the wheel and the marker draw these.

import type { ReactElement } from "react";

import { EmojiArt, Fist, Sticker } from "../emotes/EmojiArt.tsx";
import type { PingKind } from "../net/duos.ts";

const INK = "#3a2a12";

export function PingArt({ kind }: { kind: PingKind }): ReactElement {
  switch (kind) {
    case "thumbsUp":
      return <EmojiArt emoji="thumbsUp" />;
    case "thumbsDown":
      return (
        <Sticker>
          <g transform="matrix(1 0 0 -1 0 48)">
            <Fist />
          </g>
        </Sticker>
      );
    case "portal":
      return (
        <Sticker>
          <>
            <ellipse cx="24" cy="24" rx="16" ry="21" fill="#4f7fbf" stroke="#1e3552" strokeWidth="3" />
            <ellipse cx="24" cy="24" rx="8" ry="12" fill="#dff1fc" stroke="#1e3552" strokeWidth="2.5" />
          </>
        </Sticker>
      );
    case "careful":
      return (
        <Sticker>
          <>
            <path d="M24 4 L45 42 H3 Z" fill="#f0c04a" stroke={INK} strokeWidth="3" strokeLinejoin="round" />
            <path d="M24 18 v11" stroke={INK} strokeWidth="5" strokeLinecap="round" />
            <circle cx="24" cy="36" r="2.8" fill={INK} />
          </>
        </Sticker>
      );
    case "killThis":
      return (
        <Sticker>
          <>
            <circle cx="24" cy="24" r="21" fill="#d4574a" stroke={INK} strokeWidth="3" />
            <circle cx="24" cy="24" r="13.5" fill="#f7ead0" />
            <circle cx="24" cy="24" r="6.5" fill="#d4574a" />
          </>
        </Sticker>
      );
  }
}
