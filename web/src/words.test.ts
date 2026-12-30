import { describe, expect, it } from "vitest";
import { agent } from "../tests/made-up.ts";
import {
  cardLink,
  countsOf,
  dayOf,
  needWords,
  safeLink,
  targetOf,
  timeWords,
} from "./words.ts";

describe("What the page says", () => {
  it.for([
    [0, 5, "12:05am"],
    [5, 19, "5:19am"],
    [11, 59, "11:59am"],
    [12, 0, "12:00pm"],
    [15, 4, "3:04pm"],
    [23, 59, "11:59pm"],
  ] as const)(
    "Says %i:%i as a person here does: %s",
    ([hour, minute, said]) => {
      // Without a zone, so the test holds in each one.
      const moment = new Date(2026, 0, 2, hour, minute);
      expect(timeWords(moment, dayOf(moment))).toBe(said);
      expect(timeWords(moment.toISOString(), "2026-01-03")).toBe(
        `2026-01-02 ${said}`,
      );
    },
  );

  it("Counts who waits first", () => {
    const agents = (["idle", "waiting", "ended", "idle"] as const).map(
      (status, place) => agent(String(place), { status }),
    );
    expect(countsOf(agents, new Map())).toStrictEqual([
      { status: "waiting", count: 1 },
      { status: "idle", count: 2 },
      { status: "ended", count: 1 },
    ]);
    // The first one is idle, and its card calls.
    expect(countsOf(agents, new Map([["0", []]]))).toStrictEqual([
      { status: "waiting", count: 2 },
      { status: "idle", count: 1 },
      { status: "ended", count: 1 },
    ]);
  });

  it("Says what an agent at a prompt needs, and what it needed", () => {
    expect(needWords("answer", false)).toBe("Needs an answer");
    expect(needWords("answer", true)).toBe("Needed an answer");
    expect(needWords(null, false)).toBe("Waiting");
  });

  it("Follows only claude://, codex://threads/ and https://", () => {
    const good = [
      "claude://resume?session=made-up",
      "codex://threads/made-up",
      "https://example.com",
    ];
    const bad = [
      // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT follow it.
      "javascript:alert(1)//https://example.com",
      "data:text/html,https://example.com",
      "http://example.com",
      " https://example.com",
      "https:example.com",
      "HTTPS://example.com",
      "\nclaude://resume",
      "codex://settings",
      "codex://threads",
      "codex://threads.example.com/made-up",
      "codex:threads/made-up",
      "CODEX://threads/made-up",
      " codex://threads/made-up",
      "vscode://threads/made-up",
      "",
      null,
    ];
    expect(good.map((url) => safeLink(url))).toStrictEqual(good);
    expect(bad.filter((url) => safeLink(url) !== undefined)).toStrictEqual([]);
  });

  const local = [
    "http://127.0.0.1:8811/board/made-up",
    "http://localhost:8811/",
    "http://[::1]:8811/",
    "http://localswim.localhost:8811/",
  ];

  it("Follows a card's link to a website, an app, and this computer", () => {
    const good = [
      ...local,
      "https://example.com/card",
      "claude://resume?session=made-up",
    ];
    expect(good.map((url) => cardLink(url))).toStrictEqual(good);
    // An agent's own link has no use for that.
    expect(local.filter((url) => safeLink(url) !== undefined)).toStrictEqual(
      [],
    );
  });

  it.for([
    "http://127.0.0.1.example.com/",
    "http://127.0.0.1@example.com/",
    "http://127.0.0.1:8811@example.com/",
    String.raw`http://example.com\@127.0.0.1/`,
    "http://127.0.0.1\n.example.com/",
    "http://localhost.example.com/",
    "http://notlocalhost/",
    "http://example.com/#.localhost",
    "http://example.com/127.0.0.1",
    "http://[::1",
    "http://",
    "HTTP://127.0.0.1/",
    " http://127.0.0.1/",
    "http:127.0.0.1",
    "ftp://127.0.0.1/",
    // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT follow it.
    "javascript:alert(1)//http://127.0.0.1/",
    "data:text/html,http://127.0.0.1/",
    "",
    null,
  ])("Does not follow a card's link that is a trick: %s", (url) => {
    expect(cardLink(url)).toBeUndefined();
  });

  it("Opens a website in a tab of its own, and an app in none", () => {
    expect(targetOf("https://example.com")).toBe("_blank");
    expect(targetOf("http://127.0.0.1:8811/")).toBe("_blank");
    expect(targetOf("claude://resume")).toBeUndefined();
    expect(targetOf("codex://threads/made-up")).toBeUndefined();
  });
});
