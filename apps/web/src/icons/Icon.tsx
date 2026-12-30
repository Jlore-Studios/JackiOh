// Bespoke inline SVG icons with unified stroke weight and type-scale sizing (#5016).

import type { ReactElement } from "react";
import "./icon.css";

export type IconName =
  | "close"
  | "check"
  | "spark"
  | "star"
  | "crown"
  | "skull"
  | "flag"
  // R8394000: Durability on the board (cards/BoardMarks.tsx).
  | "tools"
  // R7325000: the toasts' kind marks (toast/Toast.tsx).
  | "swords"
  | "door"
  | "bell"
  | "undo"
  | "info"
  | "alert"
  // R7362000: Home's Account under 360 px, its glyph alone (routes/landing.tsx).
  | "account"
  // #8998: the replay toolbar's faces and the cooldown badge's hourglass.
  | "play"
  | "pause"
  | "skipBack"
  | "skipForward"
  | "turnBack"
  | "turnForward"
  | "stepBack"
  | "stepForward"
  | "hourglass"
  // R9689005: a puzzle's goals (puzzles/GoalPlacard.tsx).
  | "blast"
  | "mirror"
  | "heart"
  | "shield"
  // R10039001: a picture or frame not owned yet (collection/FaceTiles.tsx).
  | "lock";

export type IconSize = "xs" | "sm" | "md" | "lg" | "xl" | "2xl" | "3xl" | "4xl";

export interface IconProps {
  name: IconName;
  size?: IconSize;
  className?: string;
}

function IconPath({ name }: { name: IconName }): ReactElement {
  switch (name) {
    case "close":
      return <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />;
    case "lock":
      return <path d="M3.5 7.5h9v6h-9zM5.5 7.5v-2.5a2.5 2.5 0 0 1 5 0v2.5" />;
    case "check":
      return <path d="M3 8.5l3.5 3.5 6.5-8" />;
    case "spark":
      return <path d="M8 1.5C8 5 5 8 1.5 8C5 8 8 11 8 14.5C8 11 11 8 14.5 8C11 8 8 5 8 1.5Z" />;
    case "star":
      return <path d="M8 1.75l1.9 3.85 4.25.62-3.08 3 .73 4.23L8 11.45l-3.8 2 .73-4.23-3.08-3 4.25-.62z" />;
    case "crown":
      return <path d="M2.5 12.5h11l-1-7-3 3.5-1.5-5-1.5 5-3-3.5z" />;
    case "skull":
      return (
        <>
          <path d="M4 7.5a4 4 0 1 1 8 0c0 1.5-.7 2.7-1.5 3.3v2.2H5.5v-2.2C4.7 10.2 4 9 4 7.5z" />
          <path d="M6 7.5v.01M10 7.5v.01M6.5 13v-1.5M9.5 13v-1.5" />
        </>
      );
    case "tools":
      return <path d="M3 13L11 5M3.5 5.5l2-2 3 3M13 13L5 5M10.5 2.5a2.5 2.5 0 0 1 3 3" />;
    case "flag":
      return <path d="M3.5 2v12M3.5 3h8.5l-2 3.5 2 3.5h-8.5" />;
    case "swords":
      return <path d="M2.5 2.5l8 8M9 12l3-3M11 11l2.5 2.5M13.5 2.5l-8 8M4 9l3 3M5 11l-2.5 2.5" />;
    case "door":
      return <path d="M9 2.5h3.5v11H9M2.5 8h7M6.5 5l3 3-3 3" />;
    case "bell":
      return <path d="M3.5 11.5h9M4.5 11.5V7a3.5 3.5 0 0 1 7 0v4.5M6.75 13.75h2.5" />;
    case "undo":
      return <path d="M5.5 3.5l-3 3 3 3M2.5 6.5h7a3.5 3.5 0 0 1 0 7H7" />;
    case "info":
      return <path d="M8 1.75a6.25 6.25 0 1 1 0 12.5a6.25 6.25 0 1 1 0-12.5zM8 7.25v4M8 4.75v.01" />;
    case "alert":
      return <path d="M8 2l6.25 11.25H1.75zM8 6.5v3M8 11.25v.01" />;
    case "account":
      return <path d="M8 2.25a2.75 2.75 0 1 1 0 5.5a2.75 2.75 0 1 1 0-5.5zM2.75 13.75c.6-2.6 2.75-4 5.25-4s4.65 1.4 5.25 4" />;
    case "play":
      return <path d="M5 3l8 5-8 5z" />;
    case "pause":
      return <path d="M5.5 3v10M10.5 3v10" />;
    case "skipBack":
      return <path d="M3.5 3v10M12.5 3.5L6 8l6.5 4.5z" />;
    case "skipForward":
      return <path d="M12.5 3v10M3.5 3.5L10 8l-6.5 4.5z" />;
    case "turnBack":
      return <path d="M7.5 3.5L2 8l5.5 4.5zM14 3.5L8.5 8l5.5 4.5z" />;
    case "turnForward":
      return <path d="M2 3.5L7.5 8 2 12.5zM8.5 3.5L14 8l-5.5 4.5z" />;
    case "stepBack":
      return <path d="M10 3.5L5.5 8l4.5 4.5" />;
    case "stepForward":
      return <path d="M6 3.5L10.5 8 6 12.5" />;
    case "hourglass":
      return <path d="M4 2h8M4 14h8M5 2v2c0 1.75 3 2.5 3 4s-3 2.25-3 4v2M11 2v2c0 1.75-3 2.5-3 4s3 2.25 3 4v2" />;
    case "blast":
      return <path d="M8 1.5l1.4 3.4 3.3-1.6-1.6 3.3 3.4 1.4-3.4 1.4 1.6 3.3-3.3-1.6L8 14.5l-1.4-3.4-3.3 1.6 1.6-3.3L1.5 8l3.4-1.4-1.6-3.3 3.3 1.6z" />;
    case "mirror":
      return <path d="M8 1.75v12.5M5.75 4.5v7L1.75 8zM10.25 4.5v7l4-3.5z" />;
    case "heart":
      return <path d="M8 13.5C4.5 11 2 8.75 2 6a3 3 0 0 1 6-1a3 3 0 0 1 6 1c0 2.75-2.5 5-6 7.5z" />;
    case "shield":
      return <path d="M8 1.75l5.25 2v4c0 3.25-2.25 5.5-5.25 6.5c-3-1-5.25-3.25-5.25-6.5v-4z" />;
  }
}

export function Icon({ name, size, className }: IconProps): ReactElement {
  const classes = [
    "icon",
    `icon--${name}`,
    size !== undefined ? `icon--size-${size}` : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <svg
      className={classes}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <IconPath name={name} />
    </svg>
  );
}

export default Icon;
