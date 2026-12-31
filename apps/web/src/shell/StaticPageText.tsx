// R10434000: a public page whose engine did not load: the text its static page was served with (`net/staticPage.ts`), and
// the notice (`children`) after its first words rather than in their place.

import { useLayoutEffect, useRef, type ReactElement, type ReactNode } from "react";

import type { StaticPage } from "../net/staticPage.ts";

import "./static-page-text.css";

/** The build's own nodes, moved into place: they were parsed with the document, so no markup is made here. */
function Nodes({ nodes, lang }: { nodes: readonly Node[]; lang: string }): ReactElement {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    box.current?.replaceChildren(...nodes);
  }, [nodes]);
  return <div className="static-page-text__words" lang={lang} ref={box} />;
}

export function StaticPageText({
  page,
  testId,
  children,
}: {
  page: StaticPage;
  testId: string;
  children: ReactNode;
}): ReactElement {
  return (
    <div className="app-shell tavern static-page-text" data-testid={testId}>
      <Nodes nodes={page.lead} lang={page.lang} />
      <section className="static-page-text__notice">{children}</section>
      {page.rest.length === 0 ? null : <Nodes nodes={page.rest} lang={page.lang} />}
    </div>
  );
}
