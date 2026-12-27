// R9586000: what a browser's page translation does to a page React drew, for a test to then update it. Chrome
// takes each text node out and puts `<font><font>text</font></font>` in its place, so React holds nodes that are
// no longer in the page. jsdom runs no translator, so a test imitates the swap.

/** Swaps every text node under `element`, whitespace-only ones too, for a `<font>` pair holding its text. */
export function translatePage(element: Element): void {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  const texts: Node[] = [];
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) texts.push(node);
  for (const text of texts) {
    const outer = document.createElement("font");
    const inner = document.createElement("font");
    inner.textContent = text.textContent;
    outer.append(inner);
    text.parentNode?.replaceChild(outer, text);
  }
}
