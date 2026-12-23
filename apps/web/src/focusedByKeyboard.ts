/** Whether the keyboard brought the focus (a click's or a tap's is not), read in a try/catch for an engine without `:focus-visible`. */
export function focusedByKeyboard(element: Element): boolean {
  try {
    return element.matches(":focus-visible");
  } catch {
    return false;
  }
}
