"""The language servers behind router.py, one entry for each language.

RFC 2119 keywords; the capitals are load-bearing.

For tests alone, OPSFLOOR_LSP_TABLE names a JSON file that takes the place of this table: {"languages": [the fields of
Language], "limits": {some of LIMITS}}. It MUST NOT be set for a session.
"""

import dataclasses
import fnmatch
import json
import os
import pathlib
import shutil
import subprocess
import sys
from typing import Any, TypedDict, cast

import install

INSTALL = "uv run .claude/skills/language-servers/install.py"

LIMITS: dict[str, float] = {
    # Seconds for an answer, the wait for a server that still loads included. requestTimeout in .lsp.json MUST be more.
    "answer": 120,
    "idle": 10 * 60,  # Seconds without use, after which a server is ended to give its memory back
    "most": 2,  # Checkouts that have a server of one language at once. A third ends the one longest unused.
    "failures": 3,  # Times that a server may end by itself before it stays off
}
ERROR, WARNING = 1, 2
# What npm and pnpm write into node_modules at the end of each install. A server that watches one of these is started anew
# when it changes, since it would go on without the new packages.
INSTALLED = ("node_modules/.package-lock.json", "node_modules/.modules.yaml")


class Installed(TypedDict):
    """Where a server is: its argv, and a file that is there when it is installed."""

    argv: tuple[str, ...]
    needs: str


@dataclasses.dataclass(frozen=True, eq=False)
class Language:
    name: str
    id: str  # As LSP names it
    extensions: tuple[str, ...]
    argv: tuple[str, ...]
    options: dict[str, Any] = dataclasses.field(default_factory=dict[str, Any])  # Its initializationOptions
    settings: dict[str, Any] = dataclasses.field(
        default_factory=dict[str, Any]
    )  # What it is told when it asks for its settings
    environment: dict[str, str] = dataclasses.field(default_factory=dict[str, str])
    other_ids: dict[str, str] = dataclasses.field(default_factory=dict[str, str])  # By file name, where it is not `id`
    needs: str = ""  # A file that is there when it is installed
    probe: tuple[str, ...] = ()  # A command that succeeds in the checkout when it is installed
    # What it says once it has loaded, in a log message or its progress. rust-analyzer has a message for it. The others
    # have loaded once they answer `initialize`.
    loaded_when: str = ""
    settles: bool = False  # Whether it can answer on a file only once it has reported on it
    checks: bool = False  # Whether its mistakes come from a check of what is saved, which what is committed passes
    pulls: bool = False  # Whether it reports on a file only when it is asked to
    own_alone: bool = False  # Whether what it says of files of other languages is passed over
    loose: bool = True  # Whether it can serve a file that is in no checkout
    watched: tuple[str, ...] = ()  # Endings of the files of which it uses more than the open one

    def id_of(self, path: str) -> str:
        name = os.path.basename(path)
        return next((other for pattern, other in self.other_ids.items() if fnmatch.fnmatch(name, pattern)), self.id)

    def command(self) -> list[str]:
        return [shutil.which(self.argv[0]) or self.argv[0], *self.argv[1:]]

    def missing(self, root: str | pathlib.Path | None) -> bool:
        if not shutil.which(self.argv[0]) or (self.needs and not os.path.exists(self.needs)):
            return True
        return bool(self.probe) and bool(
            subprocess.run(
                self.probe,
                cwd=root,
                env=os.environ | self.environment,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                check=False,
            ).returncode
        )

    def setting(self, section: str | None) -> Any:
        found: Any = self.settings
        for part in section.split(".") if section else ():
            found = cast("dict[str, Any]", found).get(part) if isinstance(found, dict) else None
        return found


def program(tool: str, path: str, *arguments: str) -> Installed:
    """The argv and needs of a server that is a program of its own."""
    path = str(install.place(tool) / path)
    return {"argv": (path, *arguments), "needs": path}


def script(tool: str, path: str, *arguments: str) -> Installed:
    """The argv and needs of a server that is a script of an npm package."""
    path = str(install.place(tool) / "node_modules" / path)
    return {"argv": ("node", path, *arguments), "needs": path}


# rust-analyzer finds about half of the mistakes by itself. The rest comes from `cargo check` of the whole workspace at each
# edit, in target/rust-analyzer of the checkout, so that it and a session's own cargo do not wait for each other.
# "check.workspace" MUST stay on, as it is by default. With a check of the edited crate alone, an edit in one crate ends the
# check of another, and what that one had found is gone while it still stands.
RUST = {
    "cargo": {"targetDir": True},
    "cachePriming": {"enable": False},
    "files": {"watcher": "server"},
    "workspace": {"symbol": {"search": {"kind": "all_symbols"}}},
}

# TypeScript 7 sees what a Svelte file uses only through the content mapper that the project's tsconfig.json names. That is
# a program of the project, so it has to be allowed. The checks run the same one, by `--runExternalCode`.
TYPESCRIPT = {"runExternalCode": True}
SCRIPTS = (".ts", ".mts", ".cts", ".js", ".mjs", ".cjs")
WEB = (*SCRIPTS, ".svelte", ".json", *INSTALLED)

LANGUAGES = [
    Language(
        "Rust",
        "rust",
        (".rs",),
        ("rust-analyzer",),
        options=RUST,
        settings={"rust-analyzer": RUST},
        # rustup would get a missing toolchain by itself, at the first edit.
        environment={"CARGO_BUILD_JOBS": "4", "RUSTUP_AUTO_INSTALL": "0"},
        probe=("rust-analyzer", "--version"),
        loaded_when="serverStatus",
        checks=True,
        loose=False,
        watched=(".rs",),
    ),
    Language(
        "TypeScript",
        "typescript",
        SCRIPTS,
        **script("node-servers", "typescript/bin/tsc", "--lsp", "--stdio"),
        other_ids={"*.js": "javascript", "*.mjs": "javascript", "*.cjs": "javascript"},
        options=TYPESCRIPT,
        # It would else get types from npm by itself for a JavaScript file.
        settings={"js/ts": {"tsserver": {"automaticTypeAcquisition": {"enabled": False}}}},
        pulls=True,
        watched=WEB,
    ),
    Language(
        "Svelte",
        "svelte",
        (".svelte",),
        **script("svelte-server", "svelte-language-server/bin/server.js", "--stdio"),
        own_alone=True,  # It judges tsconfig.json by TypeScript 6, and the project has 7
        watched=WEB,
    ),
    Language(
        "YAML",
        "yaml",
        (".yml", ".yaml"),
        **script("node-servers", "yaml-language-server/bin/yaml-language-server", "--stdio"),
        settings={"yaml": {"validate": True, "schemaStore": {"enable": False}}},
    ),
    Language(
        "JSON",
        "json",
        (".json", ".jsonc"),
        **script("node-servers", "vscode-json-languageserver/bin/vscode-json-languageserver", "--stdio"),
        # These may have comments, which their tools read past, and an exemption from a rule has to say why beside it.
        other_ids={"tsconfig*.json": "jsonc", "*.jsonc": "jsonc"},
        options={"provideFormatter": False},
        settings={"json": {"validate": {"enable": True}}},
    ),
    Language(
        "TOML",
        "toml",
        (".toml",),
        **program("tombi", f"tombi-cli-1.12.8-{install.machine()}-unknown-linux-musl/tombi", "lsp", "--offline"),
        settles=True,
    ),
    Language(
        "Markdown",
        "markdown",
        (".md",),
        **program("rumdl", "rumdl", "server", "--stdio"),
        loaded_when="Indexing complete",
        watched=(".md",),
    ),
]


def listed(value: Any) -> Any:
    """A value of a JSON file, with a tuple for a list."""
    return tuple(cast("list[Any]", value)) if isinstance(value, list) else value


def table() -> tuple[dict[str, Language], dict[str, float]]:
    """The languages by file name ending, and the limits."""
    languages, limits = LANGUAGES if sys.platform == "linux" else [], LIMITS
    if instead := os.environ.get("OPSFLOOR_LSP_TABLE"):
        read = json.loads(pathlib.Path(instead).read_text(encoding="utf-8"))
        languages = [Language(**{name: listed(value) for name, value in one.items()}) for one in read["languages"]]
        limits = LIMITS | read.get("limits", {})
    return {ending: language for language in languages for ending in language.extensions}, limits
