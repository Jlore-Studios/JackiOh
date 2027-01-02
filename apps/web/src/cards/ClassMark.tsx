// R10929000: a class's glyph, and its name beside it. The glyph is decoration: the name is always printed with it.

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { classMarkSrc, type CardClass } from "./cardClass.ts";
import "./classMark.css";

export function ClassGlyph({ cardClass }: { cardClass: CardClass }): ReactElement {
  return <img className="class-glyph" src={classMarkSrc(cardClass)} alt="" aria-hidden="true" draggable={false} />;
}

export function ClassMark({ cardClass }: { cardClass: CardClass }): ReactElement {
  return (
    <span className="class-mark" data-class={cardClass}>
      <ClassGlyph cardClass={cardClass} />
      <span>{t(cardClass)}</span>
    </span>
  );
}
