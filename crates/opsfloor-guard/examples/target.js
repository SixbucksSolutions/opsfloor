// What OpsFloor's own page does: it reads, gives an order and listens. The browser adds the cookie by itself.

/** @type {(id: string, text: string) => void} */
const show = (id, text) => {
  const place = document.querySelector(`#${id}`);
  if (place !== null) {
    place.textContent = text;
  }
};

/** @type {(id: string, answer: Response) => Promise<void>} */
const showAnswer = async (id, answer) => {
  show(id, `${answer.status.toString()} ${await answer.text()}`);
};

const events = new EventSource("/api/v1/events");
events.addEventListener("message", (event) => {
  show("events", `Event ${String(event.data)}`);
});
events.addEventListener("error", () => {
  show("events", "Refused, or cut off");
});

const ask = async () => {
  await showAnswer("agents", await fetch("/api/v1/agents"));
  await showAnswer("order", await fetch("/api/v1/orders", { method: "POST" }));
};
globalThis.addEventListener("load", () => {
  void ask();
});
