// The bartender on the screen: their portrait, which is also the press that quiets them, and what they say beside it.

import { useSyncExternalStore, type ReactElement } from "react";

import { getLocale, t, useLocale } from "../../i18n/i18n.ts";
import { useNote } from "../shop/Note.tsx";
import { bgTestid } from "../testids.ts";
import { BartenderPortrait } from "./BartenderPortrait.tsx";
import { bartenderQuiet } from "./quiet.ts";
import { useBartending, type Bartending } from "./useBartender.ts";
import { BARTENDER_NAMES } from "./who.ts";
import "./bartender.css";

export function Bartender(): ReactElement | null {
  const tonight = useBartending();
  return tonight === null ? null : <Tending {...tonight} />;
}

function Tending({ who, keeper }: Bartending): ReactElement {
  useLocale();
  const { ref, handlers, draw } = useNote<HTMLButtonElement>();
  const quiet = useSyncExternalStore(bartenderQuiet.subscribe, bartenderQuiet.read);
  const words = useSyncExternalStore(keeper.subscribe, keeper.saying);
  const name = t(BARTENDER_NAMES[who]);
  const does = quiet ? t("Let the bartender talk") : t("Quiet the bartender");
  const chinese = getLocale() === "zh-CN";
  return (
    <div className="bg-bartender" data-testid={bgTestid.bartender} data-who={who} data-talking={words === null ? undefined : "true"}>
      <button
        type="button"
        className="bg-bartender__face"
        ref={ref}
        {...handlers}
        data-testid={bgTestid.bartenderQuiet}
        aria-label={`${name}, ${does}`}
        onClick={() => {
          bartenderQuiet.write(!quiet);
        }}
      >
        <BartenderPortrait who={who} />
        {quiet && (
          <svg className="bg-bartender__quiet" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 5h16v11h-8l-5 4v-4H4z" />
            <path d="M3 21L21 3" />
          </svg>
        )}
      </button>
      {words !== null && (
        <p className="bg-bartender__says" data-testid={bgTestid.bartenderSays} lang={chinese ? undefined : "en"}>
          {words[chinese ? 1 : 0]}
        </p>
      )}
      {draw(
        <>
          <strong>{name}</strong>
          <span className="bg-note__line">{does}</span>
        </>,
      )}
    </div>
  );
}
