// What each speed is called. The marks are in `SpeedMark.svelte`.
import type { Speed } from "../api/types.ts";

const words: Readonly<Record<Speed, string>> = {
  standard: "Standard speed",
  fast: "Fast",
  ultrafast: "Ultrafast",
};

/** How fast an agent's model answers, in words. One that nobody knows is never told as standard. */
export function speedWords(speed: Speed | null): string {
  return speed === null ? "Speed not known" : words[speed];
}
