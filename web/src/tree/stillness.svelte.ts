// Says when the rows have to stay where they are, because somebody may be about to click one.

/** How long after the last move of the pointer. */
const rest = 4000;
/** How long at the most. A mouse on a shaking desk never stops moving, and the tree MUST NOT stay old because of it. */
const longest = 10_000;

export class Stillness {
  isHeld = $state(false);

  #end = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** The pointer moved over the tree, or touched it. */
  readonly hold = (): void => {
    const now = performance.now();
    if (!this.isHeld) {
      this.isHeld = true;
      this.#end = now + longest;
    }
    clearTimeout(this.#timer);
    this.#timer = setTimeout(this.release, Math.min(rest, this.#end - now));
  };

  /** The pointer has left the tree, or has not moved for long enough. */
  readonly release = (): void => {
    clearTimeout(this.#timer);
    this.isHeld = false;
  };

  /** Listens to the pointer over this element, until it is ended. */
  readonly over = (element: HTMLElement): (() => void) => {
    const { hold, release } = this;
    element.addEventListener("pointermove", hold);
    element.addEventListener("pointerdown", hold);
    element.addEventListener("pointerleave", release);
    return () => {
      release();
      element.removeEventListener("pointermove", hold);
      element.removeEventListener("pointerdown", hold);
      element.removeEventListener("pointerleave", release);
    };
  };
}
