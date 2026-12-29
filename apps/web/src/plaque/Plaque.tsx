// R9987001: a menu's plaque, the button a screen lists its ways in with: a name, with an emblem before it, lines under
// it and a tag at its end where the screen has them. The skin is `button-plaque`'s (buttons.css), the layout plaque.css's.

import type { ComponentPropsWithoutRef, ReactElement, ReactNode } from "react";

import "./plaque.css";

type PlaqueProps = Omit<ComponentPropsWithoutRef<"button">, "name" | "type"> & {
  name: string;
  icon?: ReactNode;
  /** What stands at the plaque's end: a reset, or a count that waits on the player. */
  end?: ReactNode;
  /** The lines under the name, `plaque__line` each. */
  children?: ReactNode;
};

export function Plaque({ name, icon, end, children, className, ...button }: PlaqueProps): ReactElement {
  return (
    <button {...button} type="button" className={className === undefined ? "button-plaque" : `button-plaque ${className}`}>
      {icon}
      <span className="plaque__text">
        <span className="plaque__name">{name}</span>
        {children}
      </span>
      {end}
    </button>
  );
}
