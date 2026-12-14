// What the menus' shell (#3728) hands the screens inside it (R3728002); null outside the shell.

import { createContext, useContext, type ReactNode } from "react";

export type MenuShellValue = {
  /** R3728002: the live game, else this tab's queue search, else nothing. */
  status: ReactNode;
  /** R7327000: a dev account's Dev button, made once here and placed by the screen's top bar; none outside a shell that makes one. */
  dev?: ReactNode;
  /**
   * R7326000: the screen is one of the navigation's destinations (Home, Play, Collection, Shop, Friends' page),
   * drawn with the navigation beside it, so its page header has nowhere to go back to and draws no Back.
   */
  destination?: boolean;
};

export const MenuShellContext = createContext<MenuShellValue | null>(null);

/** The shell around this screen, or null outside one. */
export function useMenuShell(): MenuShellValue | null {
  return useContext(MenuShellContext);
}
