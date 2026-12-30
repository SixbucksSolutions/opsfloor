// Starts OpsFloor: `npm start`. It builds the page and the program first, which takes a moment only after a change.
//
//     npm start                          Opens the page in the browser
//     node tools/start.ts --no-browser   Does not
//     node tools/start.ts --help         All that the program can be told. PowerShell may keep the `--` that npm needs before a flag
import { spawn } from "node:child_process";
import process from "node:process";
import { install } from "./install.ts";
import { buildPage } from "./page.ts";
import { nodeNotice, root } from "./run.ts";

/** Runs a program that the person sees, and gives its status and what it wrote for us. */
async function watched(
  program: string,
  words: readonly string[],
  output: "inherit" | "pipe",
): Promise<{ status: number; text: string }> {
  const { promise, resolve, reject } = Promise.withResolvers<{
    status: number;
    text: string;
  }>();
  const child = spawn(program, words, {
    cwd: root,
    stdio: ["inherit", output, "inherit"],
  });
  const parts: Buffer[] = [];
  child.stdout?.on("data", (part: Buffer) => {
    parts.push(part);
  });
  child.on("error", (error) => {
    reject(new Error(`Could not start ${program}: ${error.message}`));
  });
  child.on("close", (status) => {
    resolve({ status: status ?? 1, text: Buffer.concat(parts).toString() });
  });
  // Ctrl+C reaches the program by itself, and this one waits until it has ended. A signal to this one alone is passed on.
  process.on("SIGTERM", () => {
    child.kill();
  });
  return promise;
}

/** Where Cargo put the program. It says so itself, since settings of a person can name another folder. */
export function builtProgram(messages: string): string | undefined {
  for (const line of messages.split("\n")) {
    const message: unknown = line.startsWith("{")
      ? JSON.parse(line)
      : undefined;
    if (
      typeof message === "object" &&
      message !== null &&
      "executable" in message &&
      typeof message.executable === "string"
    ) {
      return message.executable;
    }
  }
  return undefined;
}

async function build(): Promise<string> {
  await install(["rust", "web"]);
  const page = await buildPage();
  if (page.status !== 0) {
    throw new Error(`The page could not be built.\n${page.output.trim()}`);
  }
  const { status, text } = await watched(
    "cargo",
    [
      "build",
      "--release",
      "--locked",
      "--package",
      "opsfloor",
      "--message-format=json-render-diagnostics",
    ],
    "pipe",
  );
  const program = builtProgram(text);
  if (status !== 0 || program === undefined) {
    throw new Error(
      "The program could not be built, see above. If OpsFloor still runs, stop it with Ctrl+C in its window and try again: Windows does not replace a program that runs.",
    );
  }
  return program;
}

async function main(words: readonly string[]): Promise<number> {
  const notice = nodeNotice();
  if (notice !== undefined) {
    console.log(notice);
  }
  console.log("Building OpsFloor. The first time takes some minutes.");
  const program = await build();
  for (const signal of ["SIGINT", "SIGHUP", "SIGBREAK"] as const) {
    process.on(signal, () => {
      // The program got it too, and ends by itself.
    });
  }
  const { status } = await watched(program, words, "inherit");
  return status;
}

if (import.meta.main) {
  try {
    process.exitCode = await main(process.argv.slice(2));
  } catch (error) {
    console.error(
      `Failed: ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exitCode = 1;
  }
}
