// `/tower` (#8350, R8350000): The Tower's versions, as a list so a later version is one more row of `TOWER_VERSIONS`.
// With one version it still shows, so the player sees that Infinite Assault is a version of The Tower.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { BackLink } from "../routes/nav.tsx";
import { Wordmark } from "../routes/Wordmark.tsx";
import { assaultTestid } from "./testids.ts";
import { TOWER_VERSIONS } from "./tower.ts";

export function TowerPicker(): ReactElement {
  useLocale();
  return (
    <div className="app-shell tavern assault-screen one-screen" data-testid={assaultTestid.picker}>
      <BackLink to={paths.play} title={t("The Tower")} />
      <section className="panel panel--auth assault-panel one-screen__frame">
        <Wordmark />
        <div className="one-screen__body one-screen__stack">
          <h2>{t("Choose a version")}</h2>
          <ul className="tower-versions">
            {TOWER_VERSIONS.map((version) => (
              <li key={version.id}>
                <button
                  type="button"
                  className="tower-version"
                  data-testid={version.testid}
                  data-route={version.href}
                  onClick={() => { navigate(version.href); }}
                >
                  <span className="tower-version__name">{version.name()}</span>
                  <span className="tower-version__line">{version.line()}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      </section>
    </div>
  );
}
