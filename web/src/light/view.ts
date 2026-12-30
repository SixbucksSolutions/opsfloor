// Whether a person can see a call that waits, or has to scroll the list for it.

/** Where the calls that wait are, when none of them is in view. */
export type Hidden = "above" | "below" | undefined;

/** So much of an entry has to be in view: what is needed and by whom, or by whom and the link. */
const enough = 0.75;

/** Says at once, and after each change, where the entries are if not one of them is in view. Gives what ends it. */
export function watchView(
  list: Element,
  entries: readonly Element[],
  then: (hidden: Hidden) => void,
): () => void {
  const where = new Map<Element, Hidden>();
  const observer = new IntersectionObserver(
    (changes) => {
      for (const { target, intersectionRatio, boundingClientRect } of changes) {
        const isAbove =
          boundingClientRect.top < list.getBoundingClientRect().top;
        const hidden = isAbove ? "above" : "below";
        where.set(target, intersectionRatio >= enough ? undefined : hidden);
      }
      const all = [...where.values()];
      then(all.includes(undefined) ? undefined : all[0]);
    },
    // 0 is for an entry that jumps from one side to the other.
    { root: list, threshold: [0, enough] },
  );
  for (const entry of entries) {
    observer.observe(entry);
  }
  return () => {
    observer.disconnect();
  };
}
