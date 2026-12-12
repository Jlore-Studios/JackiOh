// What the menus' shell (#3728) hands the screens inside it (R3728002); null outside the shell.

import { createContext, useContext, type ReactNode } from "react";

export type MenuShellValue = {
  /** R3728002: the live game, else this tab's queue search, else nothing. */
  status: ReactNode;
};

export const MenuShellContext = createContext<MenuShellValue | null>(null);

/** The shell around this screen, or null outside one. */
export function useMenuShell(): MenuShellValue | null {
  return useContext(MenuShellContext);
}
