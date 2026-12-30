// The light in the browser's tab: its title and its icon. A person who has another tab open sees nothing else of the page.
import type { LightState } from "../api/types.ts";
import calm from "./calm.svg";
import on from "./on.svg";
import unknown from "./unknown.svg";
import { tabTitle } from "./words.ts";

/** Files of the page, since the content policy refuses an image that is written into it. */
const icons: Readonly<Record<LightState, string>> = { on, calm, unknown };

/** The one icon of the page. `index.html` has none, so the first call makes it. */
function icon(): HTMLLinkElement {
  const known = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (known !== null) {
    return known;
  }
  const made = document.createElement("link");
  made.rel = "icon";
  made.type = "image/svg+xml";
  document.head.append(made);
  return made;
}

/** Shows this in the tab. The title never holds a text of an agent or a card, since others can see a tab too. */
export function showInTab(
  state: LightState,
  calls: number,
  seesAll: boolean,
): void {
  document.title = tabTitle(state, calls, seesAll);
  const link = icon();
  const address = icons[state];
  // The browser may fetch it again each time that it is set.
  if (link.getAttribute("href") !== address) {
    link.setAttribute("href", address);
  }
}

/** Nothing that the light said before holds anymore. */
export function clearTab(): void {
  showInTab("unknown", 0, false);
}
