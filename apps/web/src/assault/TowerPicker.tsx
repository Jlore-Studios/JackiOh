// `/tower` (#8350, R8350000): The Tower's versions, as a list so a later version is one more row of `TOWER_VERSIONS`.
// With one version it still shows, so the player sees that Infinite Assault is a version of The Tower.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { useTimeToReset } from "../resetClock.ts";
import { BackLink } from "../routes/nav.tsx";
import { assaultTestid } from "./testids.ts";
import { TOWER_VERSIONS } from "./tower.ts";

export function TowerPicker(): ReactElement {
  useLocale();
  const timeLeft = useTimeToReset("week");
  return (
    <div className="app-shell tavern assault-screen one-screen" data-testid={assaultTestid.picker}>
      <BackLink to={paths.play} title={t("The Tower")} />
      <section className="panel panel--auth assault-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">
          <h2>{t("Choose a version")}</h2>
          <ul className="tower-versions">
            {TOWER_VERSIONS.map((version) => (
              <li key={version.id}>
                <Plaque
                  name={version.name()}
                  data-testid={version.testid}
                  data-route={version.href}
                  onClick={() => { navigate(version.href); }}
                >
                  <span className="plaque__line">{version.line(timeLeft)}</span>
                </Plaque>
              </li>
            ))}
          </ul>
        </div>
      </section>
    </div>
  );
}
