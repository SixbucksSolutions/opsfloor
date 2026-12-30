// ESLint's settings, for Svelte files alone (ADR 0010). Oxlint reads the TypeScript files. Oxlint misses text that is put into the
// page as HTML, and in a Svelte file it misses a promise that nobody waits for.
//
// Every rule of ESLint, of typescript-eslint and of Svelte's plugin is on. One that is off or changed says why, and most
// of those are off in .oxlintrc.jsonc too. `svelte/no-at-html-tags` MUST stay on. An exemption in the code says why, in its
// own line: `<!-- eslint-disable-next-line <rule> -- <reason> -->`.
import path from "node:path";
import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

export default defineConfig({
  files: ["**/*.svelte"],
  extends: [
    js.configs.all,
    tseslint.configs.all,
    svelte.configs.all,
    // It turns off what Prettier decides.
    svelte.configs.prettier,
  ],
  linterOptions: { reportUnusedDisableDirectives: "error" },
  languageOptions: {
    parserOptions: {
      parser: tseslint.parser,
      project: "./tsconfig.json",
      tsconfigRootDir: path.resolve(import.meta.dirname, "../../web"),
      extraFileExtensions: [".svelte"],
    },
  },
  rules: {
    // Changed, so that they ask for what we want.
    "svelte/block-lang": ["error", { script: ["ts", null] }],
    "no-void": ["error", { allowAsStatement: true }], // It says that nobody waits for a promise on purpose.
    // The API's names have underscores.
    camelcase: ["error", { properties: "never", ignoreDestructuring: true }],
    "@typescript-eslint/explicit-function-return-type": [
      "error",
      { allowExpressions: true },
    ],

    // TypeScript finds it, and knows more.
    "no-undef": "off",
    "default-case": "off", // `switch-exhaustiveness-check` knows which cases there are.
    "@typescript-eslint/init-declarations": "off", // It finds a variable that is read before it has a value.
    // The page gets its news from an EventSource, which is no element and has no `on...` attribute.
    "svelte/no-add-event-listener": "off",
    // An event of the browser can be changed, so it would report every function that takes one.
    "@typescript-eslint/prefer-readonly-parameter-types": "off",
    // We wait inside of a loop where one step comes after another.
    "no-await-in-loop": "off",

    // A size has no mistake in it.
    "max-lines": "off",
    "max-lines-per-function": "off",
    "max-statements": "off",
    "@typescript-eslint/max-params": "off",
    "@typescript-eslint/no-magic-numbers": "off",

    // Taste. None of what they find is a mistake.
    "capitalized-comments": "off",
    "func-style": "off",
    "id-length": "off",
    "no-inline-comments": "off",
    "no-plusplus": "off",
    "no-ternary": "off",
    "no-undefined": "off",
    "one-var": "off",
    "sort-imports": "off",
    "sort-keys": "off",
    "svelte/sort-attributes": "off",
  },
});
