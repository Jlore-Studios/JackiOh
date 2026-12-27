// A face's name in its plate. R9534000: a past version's ends with its version ("Grog [v0.6.7b]"), which stands on
// a line of its own on a small face (a board Unit, a hand card, a backrow card) and is never the part that is cut:
// a name too long for its plate shortens before its version does (cards.css, `.card-name-stack`).

import type { ReactElement } from "react";

import type { FaceModel } from "./model.ts";

import { WoozyName } from "../game/woozy.tsx";
import { versionedName } from "./fused.ts";

export function CardName({ face }: { face: FaceModel }): ReactElement {
  const past = face.past ?? null;
  const suffix = past === null ? "" : versionedName("", past);
  if (suffix === "" || !face.name.endsWith(suffix)) return <WoozyName name={face.name} />;
  return (
    <span className="card-name-stack">
      <span className="card-name-own">
        <WoozyName name={face.name.slice(0, -suffix.length)} />
      </span>{" "}
      <span className="card-name-version">{suffix.trim()}</span>
    </span>
  );
}
