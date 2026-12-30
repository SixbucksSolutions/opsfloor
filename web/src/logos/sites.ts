// What the page calls a kind of machine.
import type { Site, SiteKind } from "../api/types.ts";

/** What there is a drawing for. */
export interface SiteMark {
  readonly kind: SiteKind | "unknown";
  /** What a person calls it. */
  readonly name: string;
}

const kinds: ReadonlyMap<string, SiteMark> = new Map(
  (
    [
      { kind: "laptop", name: "Laptop" },
      { kind: "aws", name: "AWS" },
      { kind: "other", name: "Another machine" },
    ] as const
  ).map((mark) => [mark.kind, mark]),
);

/**
 * The mark for a machine that the API has, with the machine's own name behind its kind. The page may not have the machine that an agent names,
 * and a newer OpsFloor could have another kind.
 */
export function siteMark(
  site: Pick<Site, "kind" | "name"> | null | undefined,
): SiteMark {
  const { kind, name } = kinds.get(site?.kind ?? "") ?? {
    kind: "unknown",
    name: "Machine not known",
  };
  const own = site?.name ?? "";
  return { kind, name: own === "" || own === name ? name : `${name}: ${own}` };
}
