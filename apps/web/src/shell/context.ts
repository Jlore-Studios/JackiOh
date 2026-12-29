// What the menus' shell (#3728) hands the screens inside it (R3728002); null outside the shell.

import { createContext, useContext, type ReactNode } from "react";

export type MenuShellValue = {
  /** R3728002: the live game, else this tab's queue search, else nothing. */
  status: ReactNode;
  /** R7327000: a dev account's Dev button, made once here and placed by the screen's top bar. */
  dev?: ReactNode;
  /** R7326000: the screen is a destination of the navigation, so its page header draws no Back. */
  destination?: boolean;
  /** The mode's own words, beside its screen's title. */
  tag?: string | null;
};

export const MenuShellContext = createContext<MenuShellValue | null>(null);

/** The shell around this screen, or null outside one. */
export function useMenuShell(): MenuShellValue | null {
  return useContext(MenuShellContext);
}
