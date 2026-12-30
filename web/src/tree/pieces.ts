// Cuts a title into pieces, so that a row that is too narrow for all of it never hides what tells it from the rows beside it.
//
// Fifteen agents can be called "Lighthouse v1.20 T01 dev lead" and a number. Cut at its end, as a browser does it, each one would read the same.

export interface Piece {
  readonly text: string;
  /** Whether it stays when there is no room for all of them. */
  readonly stays: boolean;
}

/** How much of a very long word stays, on each side of the letter that makes the difference. */
const reach = 24;
/** What lies beside a piece that stays, and is no longer than this, stays too. The mark for a cut would need as much room. */
const gap = 3;

/** How many letters two texts have in common at their start. */
function shared(one: readonly string[], other: readonly string[]): number {
  const end = one.findIndex((letter, place) => letter !== other[place]);
  return end === -1 ? one.length : end;
}

/** Each number that is smaller than all before it. */
function smallest(numbers: readonly number[]): number[] {
  const found: number[] = [];
  for (const number of numbers) {
    if (number < (found.at(-1) ?? Number.POSITIVE_INFINITY)) {
      found.push(number);
    }
  }
  return found;
}

/** What stands between two words. So of "T01-S02" only "S02" has to stay, when all of them begin with "T01". A version such as "v1.20" is one word. */
const isBetween = (letter: string | undefined): boolean =>
  letter !== undefined && /[\s\-_:/]/u.test(letter);

const isDigit = (letter: string | undefined): boolean =>
  letter !== undefined && /\d/u.test(letter);

/** Where the number begins that a digit is in. */
function numberAt(letters: readonly string[], place: number): number {
  let start = place;
  while (isDigit(letters[start - 1])) {
    start -= 1;
  }
  return start;
}

/** From where to where the word goes that a letter is in. What stands between two words belongs to both, since a title can end there or go on. */
function wordAt(letters: readonly string[], place: number): [number, number] {
  let start = place;
  while (start > 0 && place - start < reach && !isBetween(letters[start - 1])) {
    start -= 1;
  }
  let end = isBetween(letters[place]) ? place + 1 : place;
  while (
    end < letters.length &&
    end - place < reach &&
    !isBetween(letters[end])
  ) {
    end += 1;
  }
  // Of "Sprint02" the number is enough, when that makes the difference. A short one such as "S02" is easier to read as a whole.
  const number = isDigit(letters[place]) ? numberAt(letters, place) : start;
  return [number - start > gap ? number : start, end];
}

function cut(
  letters: readonly string[],
  differences: readonly number[],
): Piece[] {
  const pieces: Piece[] = [];
  let done = 0;
  const add = (end: number, stays: boolean): void => {
    if (end > done) {
      pieces.push({ text: letters.slice(done, end).join(""), stays });
      done = end;
    }
  };
  for (const place of differences.toSorted((one, other) => one - other)) {
    const [start, end] = wordAt(letters, place);
    add(start, start - done <= gap);
    add(end, true);
  }
  add(letters.length, done > 0 && letters.length - done <= gap);
  return pieces;
}

/** Each of these titles in pieces, which stand beside each other. One that is alone is one piece, and is cut at its end. */
export function piecesOf(titles: readonly string[]): Piece[][] {
  const texts = titles.map((title) => title.replaceAll(/\s+/gu, " ").trim());
  // In the order of their letters, a text has most in common with its two neighbors. So this never compares each one with every other.
  const sorted = [...new Set(texts)]
    .toSorted()
    // oxlint-disable-next-line typescript/no-misused-spread -- A cut is at the end of a word, so it comes inside of an emoji only in a very long one.
    .map((text) => ({ text, letters: [...text] }));
  const common = sorted.map(({ letters }, place) =>
    shared(letters, sorted[place + 1]?.letters ?? []),
  );
  const pieces = new Map(
    sorted.map(({ text, letters }, place) => {
      const after = smallest(common.slice(place, -1));
      const before = smallest(common.slice(0, place).toReversed());
      return [text, cut(letters, [...new Set([...before, ...after])])];
    }),
  );
  return texts.map((text) => pieces.get(text) ?? []);
}
