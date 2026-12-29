// Jlore's mark, a brass disc with a stamped J, drawn so every skin's color applies: the pill's (JlorePill.tsx) and the
// Shop's price plates' (R10187000). Decoration: the words beside it say the amount.

import type { ReactElement } from "react";

import "./jlore-pill.css";

export default function JloreMark(): ReactElement {
  return (
    <svg className="jlore-pill__coin" viewBox="0 0 24 24" width="20" height="20" focusable="false" aria-hidden="true">
      <circle cx="12" cy="12" r="10" fill="currentColor" opacity="0.28" />
      <circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M13.6 6.5 V13 a2.6 2.6 0 0 1 -5.2 0" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
    </svg>
  );
}
