import { render } from "svelte/server";
import { expect, test } from "vitest";
import App from "./App.svelte";

test("The placeholder renders", () => {
  const page = render(App);
  expect(page.body).toContain("<h1>OpsFloor</h1>");
});
