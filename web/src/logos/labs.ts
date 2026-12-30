// The labs that have a mark of their own. The letters are drawn by us and are nobody's logo: NOTICE.md says why, and what each owner allows.

/** How the page shows a lab. */
export interface LabMark {
  /** What a person calls it. */
  readonly name: string;
  /** Its letter as a path, which is cut out of the plate. Without one, the plate is an outline with `letters` in it. */
  readonly cut?: string;
  /** For a lab without a path of its own. */
  readonly letters: string;
}

/**
 * Another lab needs no line here: it gets the start of its own name. A line only gives it a full plate and a name as its owner writes it. The A
 * MUST NOT get Anthropic's slash, nor the O a full circle, since those are parts of their owners' marks.
 */
const known: ReadonlyMap<string, LabMark> = new Map([
  [
    "anthropic",
    {
      name: "Anthropic",
      letters: "A",
      cut: "M8.5 4.5h3L15.5 15.5h-2.75l-.8-2.5h-3.9l-.8 2.5H4.5ZM10 7 8.75 10.9h2.5Z",
    },
  ],
  [
    "openai",
    {
      name: "OpenAI",
      letters: "O",
      cut: "M8.5 4.5h3a3 3 0 0 1 3 3v5a3 3 0 0 1-3 3h-3a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3ZM9 6.9a1 1 0 0 0-1 1v4.2a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1V7.9a1 1 0 0 0-1-1Z",
    },
  ],
]);

/** The mark for what the API has as `lab`. That is open text, and a newer OpsFloor could leave it out, so any value gets one. */
export function labMark(lab: string | null | undefined): LabMark {
  const name = typeof lab === "string" ? lab.trim() : "";
  if (name === "") {
    return { name: "Lab not known", letters: "?" };
  }
  // Two letters, since many labs begin with the same one. A letter of another script is as wide as two of these.
  const [start = "?"] = /[a-z\d]{1,2}|\p{L}/iu.exec(name) ?? [];
  return (
    known.get(name) ?? {
      name,
      letters: start.charAt(0).toUpperCase() + start.slice(1),
    }
  );
}
