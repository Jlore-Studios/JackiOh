// News tab (order 70): the News posts section as it is.

import type { ReactElement } from "react";

import { News as NewsSection } from "../News.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function NewsTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/news" data-testid={testids.overviewTile("news")}>
        News
      </a>
      <p className="note">Post and take down news.</p>
    </div>
  );
}

function NewsPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <NewsSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = { id: "news", title: "News", order: 70, Tile: NewsTile, Panel: NewsPanel };
