// `/developers` (SPEC §9.14, The v1 surface; #7864): the Bot API's guide. Public, and its words are
// `developers.ts`', which the static page a crawler reads quotes too (`static-pages.ts`). While the Bot API is
// off the page still answers its address, saying so first, but nothing links it and it is out of the sitemap
// and asks not to be indexed (R7864002).

import { Fragment, type ReactElement, type ReactNode } from "react";

import { BackLink } from "../routes/nav.tsx";
import { botApiLive } from "./api.ts";
import { developersSections, OPENAPI_PATH, REFERENCE_BOT_URL, type DevelopersBlock } from "./developers.ts";
import { developersTestid } from "./testids.ts";

import "../auth/tavern.css";
import "../routes/privacy.css";

/** A line of the guide, each span in backticks drawn as code. */
export function codeSpans(text: string): ReactNode {
  return text.split("`").map((part, at) => (at % 2 === 1 ? <code key={at}>{part}</code> : <Fragment key={at}>{part}</Fragment>));
}

function Block({ block }: { block: DevelopersBlock }): ReactElement {
  if ("p" in block) return <p>{codeSpans(block.p)}</p>;
  if ("pre" in block) {
    return (
      <pre>
        <code>{block.pre}</code>
      </pre>
    );
  }
  return (
    <ul>
      {block.ul.map((line) => (
        <li key={line}>{codeSpans(line)}</li>
      ))}
    </ul>
  );
}

export type DevelopersPageProps = {
  /** The server's switch; a test passes it. */
  live?: boolean;
};

export default function DevelopersPage({ live = botApiLive }: DevelopersPageProps): ReactElement {
  return (
    <div className="app-shell tavern privacy-screen" data-testid={developersTestid.screen}>
      <BackLink title="The Bot API" />
      <article className="panel panel--auth privacy-policy">
        {live ? null : (
          <p className="notice" data-testid={developersTestid.notLive}>
            The Bot API isn&rsquo;t open yet: this page describes it ahead of time, and no token can be minted.
          </p>
        )}
        {developersSections().map((section) => (
          <section key={section.id} aria-labelledby={`developers-${section.id}`}>
            <h2 className="section-heading" id={`developers-${section.id}`}>
              {section.heading}
            </h2>
            {section.blocks.map((block, at) => (
              <Block key={at} block={block} />
            ))}
          </section>
        ))}
        <p>
          <a href={OPENAPI_PATH} data-testid={developersTestid.openapi}>
            The OpenAPI document (openapi.json)
          </a>
          {" · "}
          <a href={REFERENCE_BOT_URL} data-testid={developersTestid.referenceBot}>
            The reference bot
          </a>
        </p>
      </article>
    </div>
  );
}
