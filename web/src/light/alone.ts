// When nobody is about to click, so that the list may close up.

/** After this long without a sign of a person, nobody is on the way to an entry. */
export const patience = 30_000;

const signs = [
  "pointermove",
  "pointerdown",
  "wheel",
  "scroll",
  "keydown",
] as const;

/** Calls `then` once nobody has touched the page for a while, and the pointer does not rest on this element. Gives what ends the wait. */
export function onceAlone(element: Element, then: () => void): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const wait = (): void => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (element.matches(":hover")) {
        wait();
      } else {
        then();
      }
    }, patience);
  };
  // Before anything else on the page takes it, and without holding up a scroll.
  const how = { capture: true, passive: true };
  for (const sign of signs) {
    globalThis.addEventListener(sign, wait, how);
  }
  wait();
  return () => {
    clearTimeout(timer);
    for (const sign of signs) {
      globalThis.removeEventListener(sign, wait, how);
    }
  };
}
