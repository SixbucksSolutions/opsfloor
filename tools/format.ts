// The team's format: exactly one formatter for each language, with the same settings for the hook and for the check (ADR 0010).
import path from "node:path";
import type { File, Language } from "./files.ts";
import { pythonTool, type Tools } from "./install.ts";
import { root, run } from "./run.ts";

/** The formatter did not take the text, most often since it does not parse. */
export class NotFormattedError extends Error {
  override readonly name = "NotFormattedError";
}

export interface Formatter {
  /** The name of its check. */
  readonly check: string;
  /** What has to be installed before it can run. */
  readonly tools: Tools;
  readonly languages: readonly Language[];
  readonly format: (name: string, text: Buffer) => Promise<Buffer>;
}

/** A formatter that reads a text from its input and writes the new one to its output. */
function filter(
  program: () => string,
  words: (name: string) => string[],
): Formatter["format"] {
  return async (name, text) => {
    const { output, status, stdout } = await run(program(), words(name), {
      input: text,
    });
    if (status !== 0) {
      throw new NotFormattedError(output.trim());
    }
    return stdout;
  };
}

const prettier: Formatter["format"] = async (name, text) => {
  // Not at the top of this file: the hook also runs where it is not installed yet.
  const { format, resolveConfig } = await import("prettier");
  const filepath = path.join(root, name);
  const settings = await resolveConfig(filepath);
  try {
    return Buffer.from(
      await format(text.toString(), { ...settings, filepath }),
    );
  } catch (error) {
    throw new NotFormattedError(
      error instanceof Error ? error.message : String(error),
    );
  }
};

export const formatters: readonly Formatter[] = [
  {
    check: "rust-format",
    tools: "rust",
    languages: ["rust"],
    // rustfmt.toml names the edition, so this formats as `cargo fmt` does.
    format: filter(
      () => "rustfmt",
      () => [],
    ),
  },
  {
    check: "prettier",
    tools: "node",
    languages: ["typescript", "svelte", "html", "css", "json", "yaml"],
    format: prettier,
  },
  {
    check: "markdown-format",
    tools: "python",
    languages: ["markdown"],
    format: filter(
      () => pythonTool("rumdl"),
      (name) => [
        "fmt",
        "--no-cache",
        "--silent",
        "--stdin-filename",
        name,
        "-",
      ],
    ),
  },
  {
    check: "toml-format",
    tools: "python",
    languages: ["toml"],
    format: filter(
      () => pythonTool("tombi"),
      // Offline, Tombi has the schemas that are built into it, on every machine the same.
      (name) => [
        "format",
        "--offline",
        "--no-cache",
        "--quiet",
        "--stdin-filename",
        name,
        "-",
      ],
    ),
  },
  {
    check: "shell-format",
    tools: "python",
    languages: ["shell"],
    format: filter(
      () => pythonTool("shfmt"),
      (name) => ["--filename", name],
    ),
  },
  {
    check: "python-format",
    tools: "python",
    languages: ["python"],
    format: filter(
      () => pythonTool("ruff"),
      (name) => [
        "format",
        "--no-cache",
        "--quiet",
        "--stdin-filename",
        name,
        "-",
      ],
    ),
  },
  {
    check: "sql-format",
    tools: "python",
    languages: ["sql"],
    format: filter(
      () => pythonTool("sqlfluff"),
      (name) => ["format", "--encoding", "utf8", "--stdin-filename", name, "-"],
    ),
  },
];

export function formatterOf(language: File["language"]): Formatter | undefined {
  return formatters.find(({ languages }) =>
    languages.some((one) => one === language),
  );
}

const byteOrderMark = Buffer.from([0xef, 0xbb, 0xbf]);

/** The text of a file. Another encoding is refused: read as UTF-8, its letters would be lost without a word. */
function decoded(text: Buffer): string {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(
      text,
    );
  } catch {
    throw new NotFormattedError("It is not UTF-8");
  }
}

function withLineFeeds(text: string): string {
  return text.replaceAll("\r\n", "\n");
}

/** Puts a text into the team's format, with a line feed at the end of each line. */
export async function formatText(
  formatter: Formatter,
  name: string,
  text: Buffer,
): Promise<Buffer> {
  // A byte order mark stays, and no formatter has to know of it.
  const mark = text.subarray(0, 3).equals(byteOrderMark)
    ? byteOrderMark
    : Buffer.alloc(0);
  const given = withLineFeeds(decoded(text.subarray(mark.length)));
  // An empty file has nothing to format, and some formatters would put a line into it.
  if (given === "") {
    return text;
  }
  // A program in Python writes the line ends of Windows there, whatever it has read.
  const answer = await formatter.format(name, Buffer.from(given));
  const formatted = withLineFeeds(decoded(answer));
  // A formatter that ends early and still reports success MUST NOT empty a file.
  if (formatted === "" && given.trim() !== "") {
    throw new NotFormattedError(`${formatter.check} gave nothing back`);
  }
  return Buffer.concat([mark, Buffer.from(formatted)]);
}
