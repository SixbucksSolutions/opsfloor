/**
 * The latest model of each family, for each lab, as that lab writes it. The page leaves out the version of these alone.
 *
 * **When a new version ships, put its name in the place of the old one.** That is all there is to correct. Until then nothing false is said of the new
 * one, since the page shows its version, nor of the old one once the page has seen the new one (`models.ts`). A family or a lab without a line here
 * always shows its version.
 *
 * - Anthropic's are from its [models overview](https://platform.claude.com/docs/en/models/overview), read on 2026-12-30.
 * - OpenAI's are from the list of models that Codex 0.180.0 fetched on 2026-12-30.
 */
export const latestModels: ReadonlyMap<string, readonly string[]> = new Map([
  [
    "anthropic",
    [
      "claude-fable-5-2",
      "claude-haiku-5-5",
      "claude-mythos-5-2",
      "claude-opus-5-6",
      "claude-sonnet-5-6",
    ],
  ],
  ["openai", ["gpt-6.3-astra", "gpt-6-luna", "gpt-6.2-sol", "gpt-6.1-terra"]],
]);
