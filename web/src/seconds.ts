// The clock of the page. A browser slows the timers of a page that nobody sees: Chrome lets them run once a minute, after five minutes. A worker's
// timers go on, so an old "Nobody needs you" does not stay in the tab for a minute longer than it is true.

/** Calls this about once a second, also while nobody sees the page. Gives what ends it. */
export function everySecond(then: () => void): () => void {
  // It goes on when the worker cannot start.
  const timer = setInterval(then, 1000);
  const worker =
    typeof Worker === "undefined"
      ? undefined
      : new Worker(new URL("seconds.worker.ts", import.meta.url), {
          type: "module",
        });
  worker?.addEventListener("message", then);
  return () => {
    clearInterval(timer);
    worker?.terminate();
  };
}
