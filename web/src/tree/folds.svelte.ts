// Remembers which branches a person has folded, in this browser.
import type { AgentId } from "../api/types.ts";
import { dayOf } from "../words.ts";

/** Each folded agent, with the day when this page last had it in its list. */
type Memory = ReadonlyMap<AgentId, string>;

const key = "opsfloor.folded";
/** An agent that nobody has seen for longer is forgotten. It is long, since a session can run on while nobody opens the page. */
const daysKept = 90;
/** If there are more, those that nobody has seen for the longest time go first. */
const mostKept = 1000;

/** What the browser has kept, or nothing when it kept nothing, refuses to say, or has something else there. */
function read(): Memory | undefined {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(key) ?? "null");
    if (typeof kept !== "object" || kept === null || Array.isArray(kept)) {
      return undefined;
    }
    return new Map(
      Object.entries(kept).filter(
        (entry): entry is [string, string] =>
          typeof entry[1] === "string" && /^\d{4}-\d\d-\d\d$/u.test(entry[1]),
      ),
    );
  } catch {
    return undefined;
  }
}

/** Whether the browser took it. Its storage can be full or blocked. */
function write(memory: Memory): boolean {
  try {
    localStorage.setItem(key, JSON.stringify(Object.fromEntries(memory)));
    return true;
  } catch {
    return false;
  }
}

/** Without those that are long gone. */
function tidied(memory: Memory): Memory {
  const oldest = new Date();
  oldest.setDate(oldest.getDate() - daysKept);
  const limit = dayOf(oldest);
  return new Map(
    [...memory]
      .filter(([, day]) => day >= limit)
      .toSorted(([, one], [, other]) => other.localeCompare(one))
      .slice(0, mostKept),
  );
}

export class Folds {
  #memory: Memory = $state.raw(read() ?? new Map());
  /** Whether the browser has all of it. If not, this page alone knows, for as long as it is open. */
  #isKept = true;

  has(id: AgentId): boolean {
    return this.#memory.has(id);
  }

  /** Folds a branch, or opens it. */
  set(id: AgentId, isFolded: boolean): void {
    // Another tab can have folded something else meanwhile.
    const memory = new Map(this.#latest());
    if (isFolded) {
      memory.set(id, dayOf(new Date()));
    } else {
      memory.delete(id);
    }
    this.#keep(memory);
  }

  /** These are in the list today, so the page goes on remembering them. */
  saw(ids: Iterable<AgentId>): void {
    const today = dayOf(new Date());
    const old = [...ids].filter(
      (id) => (this.#memory.get(id) ?? today) !== today,
    );
    if (old.length > 0) {
      const memory = new Map(this.#latest());
      for (const id of old) {
        memory.set(id, today);
      }
      this.#keep(memory);
    }
  }

  /** Does what a person does in another tab, until it is ended. */
  follow(): () => void {
    const look = (event: StorageEvent): void => {
      if (event.key === key) {
        this.#memory = read() ?? this.#memory;
      }
    };
    globalThis.addEventListener("storage", look);
    return () => {
      globalThis.removeEventListener("storage", look);
    };
  }

  #latest(): Memory {
    return (this.#isKept ? read() : undefined) ?? this.#memory;
  }

  #keep(memory: Memory): void {
    this.#memory = tidied(memory);
    this.#isKept = write(this.#memory);
  }
}
