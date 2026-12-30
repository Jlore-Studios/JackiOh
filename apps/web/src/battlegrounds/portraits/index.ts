// Every Battlegrounds hero's own bust, by hero id (#9951), each drawn in a box of `BUST_SIDE` a side.

import type { ReactElement } from "react";

import { BUST_SIDE, type BustProps } from "./ink.ts";
import { Dfender, Felinors, Shredder, Yates, Zephrys } from "./others.tsx";
import { DrakeBreeder, FreshJack, Gary, Jazakus, Jlease, Ky, Silas, Timmy, Vanilla, Yile, Zoomerbin } from "./people.tsx";

export { BUST_SIDE };

export const HERO_ART: Readonly<Record<string, (props: BustProps) => ReactElement>> = {
  "bg-hero-gary": Gary,
  "bg-hero-big-d-fender": Dfender,
  "bg-hero-the-felinors": Felinors,
  "bg-hero-ky": Ky,
  "bg-hero-yile": Yile,
  "bg-hero-jlease": Jlease,
  "bg-hero-zoomerbin": Zoomerbin,
  "bg-hero-zephrys": Zephrys,
  "bg-hero-yates": Yates,
  "bg-hero-mr-vanilla": Vanilla,
  "bg-hero-tempo-timmy": Timmy,
  "bg-hero-jlockeed-shredder-10": Shredder,
  "bg-hero-silly-silas": Silas,
  "bg-hero-jazakus": Jazakus,
  "bg-hero-xxfreshjack": FreshJack,
  "bg-hero-drake-breeder": DrakeBreeder,
};
