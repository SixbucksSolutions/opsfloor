// Plays the made-up story of the fake source over and over, for whoever works on the page: `npm run story`, and `npm run dev` beside it.
// OPSFLOOR_API_PORT names another port for both, and `npm run story -- --drill` plays it as a drill.
import process from "node:process";
import { setTimeout as sleep } from "node:timers/promises";
import { parseArgs } from "node:util";
import { fakeEvents } from "../src/api/fake-events.ts";
import { startStandIn } from "./stand-in.ts";

const { values } = parseArgs({
  options: { drill: { type: "boolean", default: false } },
});
const { port, send } = await startStandIn({
  port: Number(process.env["OPSFLOOR_API_PORT"] ?? "8822"),
  drill: values.drill,
});
process.stdout.write(`The story plays at http://127.0.0.1:${port}\n`);

for (;;) {
  let now = 0;
  for (const { after_ms: moment, event } of fakeEvents) {
    await sleep(moment - now);
    now = moment;
    send(event);
  }
  await sleep(5000);
}
