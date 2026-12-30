// Reads what Cargo says about a build.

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
