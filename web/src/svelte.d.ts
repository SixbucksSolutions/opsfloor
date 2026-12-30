// For Oxlint, which does not look into a Svelte file. tsconfig.json leaves this out.
declare module "*.svelte" {
  import type { Component } from "svelte";

  const component: Component<Record<string, unknown>>;
  export default component;
}
