// What OpsFloor's own page does: it reads, listens and gives an order. The browser adds the cookie by itself.
const show = (id, text) => {
  document.getElementById(id).textContent = text;
};

fetch("/api/v1/agents")
  .then(async (answer) =>
    show("agents", `${answer.status} ${await answer.text()}`),
  )
  .catch((error) => show("agents", String(error)));

fetch("/api/v1/orders", { method: "POST" })
  .then(async (answer) =>
    show("order", `${answer.status} ${await answer.text()}`),
  )
  .catch((error) => show("order", String(error)));

const events = new EventSource("/api/v1/events");
events.onmessage = (event) => show("events", `Event ${event.data}`);
events.onerror = () => show("events", "Refused, or cut off");
