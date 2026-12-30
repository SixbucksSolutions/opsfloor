# /// script
# requires-python = ">=3.15"
# dependencies = []
# ///
r"""Gets the language servers that router.py starts, each at a pinned version.

RFC 2119 keywords; the capitals are load-bearing.

    uv run .claude/skills/language-servers/install.py [--check]

- It is safe to run at any time. What is there already is left alone. A run waits for another one, and removes what one
  that was killed has left behind.
- It goes on when a server fails, says which one did and why, and ends with exit 1.
- --check gets nothing. It says what is missing, and ends with exit 1 when something is.
- The servers run on Linux alone, as router.py does. On another system it says so and ends well, so that the set-up of a
  clone goes on there.
- Each server goes to <folder>/<tool>-<version>/. The folder is OPSFLOOR_DEV_TOOLS, else
  ~/.local/share/opsfloor-dev-tools. All checkouts of a computer share it.
- A download MUST have the SHA-256 written here, or nothing of it is kept. A tool is unpacked beside its place and then
  renamed, so a folder with its final name is whole.
- The servers that are npm packages are pinned by the package-lock.json of their folder here, which has a hash for each of
  them, and no script of a package is run.
- rust-analyzer and the source of Rust's own library are rustup's, for the toolchain that this repository uses.
"""

import argparse
import contextlib
import hashlib
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from collections.abc import Generator

HERE = pathlib.Path(__file__).resolve().parent
GITHUB = "https://github.com/{}/releases/download/{}"

# Tool: version, address, and the SHA-256 for each kind of machine. "{machine}" in an address is that kind.
TOOLS: dict[str, tuple[str, str, dict[str, str]]] = {
    "rumdl": (
        "0.4.4",  # Behind: 0.4.5 is of 2026-12-29, and a version younger than 3 days waits (ADR 0012)
        GITHUB.format("rvben/rumdl", "v0.4.4/rumdl-v0.4.4-{machine}-unknown-linux-gnu.tar.gz"),
        {
            "aarch64": "3da7d55102f93641d27953b262a2f8dd4a7b6b56101744d5cad55d0bf80cb9a9",
            "x86_64": "ca0b6e1508e57ff0dfb370ac6567e08a969a8e89354b31ab41bbf3554e68388e",
        },
    ),
    "tombi": (
        "1.12.8",  # Behind: 1.12.9 to 1.12.11 are of 2026-12-28 and 2026-12-29, and wait for the same reason
        GITHUB.format("tombi-toml/tombi", "v1.12.8/tombi-cli-1.12.8-{machine}-unknown-linux-musl.tar.gz"),
        {
            "aarch64": "0ff1a0ca40e0f8abfcec5f548af92d569210088338f786f90ab1930949d28b05",
            "x86_64": "d44543644993567702348fb0014339e4c134f48b203abd419893bb3c34adb902",
        },
    ),
}
# The folders here that name npm packages. Svelte's is one of its own, since its server needs TypeScript 6 beside it.
PACKAGES = ("node-servers", "svelte-server")
RUST_PARTS = ("rust-analyzer", "rust-src")


class FailedError(Exception):
    """Why a server could not be got, in words for the reader."""


def tools_folder() -> pathlib.Path:
    chosen = os.environ.get("OPSFLOOR_DEV_TOOLS")
    return pathlib.Path(chosen) if chosen else pathlib.Path.home() / ".local" / "share" / "opsfloor-dev-tools"


def machine() -> str:
    return {"arm64": "aarch64", "AMD64": "x86_64"}.get(platform.machine(), platform.machine())


def place(tool: str) -> pathlib.Path:
    """The folder of a tool of TOOLS or PACKAGES."""
    if tool in PACKAGES:
        version = hashlib.sha256((HERE / tool / "package-lock.json").read_bytes()).hexdigest()[:12]
    else:
        version = TOOLS[tool][0]
    return tools_folder() / f"{tool}-{version}"


def run(*command: str) -> str:
    """The output of a command, which has to succeed. It runs here, where rustup finds the repository's toolchain."""
    try:
        done = subprocess.run(command, cwd=HERE, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)
    except OSError as problem:
        raise FailedError(f"{command[0]} cannot be started: {problem.strerror}") from problem
    if done.returncode:
        said = done.stderr.splitlines()
        why = [one.strip() for one in said if "error" in one.lower()][:4] or said[-4:]
        raise FailedError(f"`{' '.join(command[:3])}` ended with {done.returncode}: {' | '.join(why)}")
    return done.stdout


def download(tool: str, into: pathlib.Path) -> None:
    _, address, digests = TOOLS[tool]
    address = address.format(machine=machine())
    archive = into / address.rsplit("/", 1)[1]
    with (
        urllib.request.urlopen(address, timeout=60) as answer,  # noqa: S310  # Each address in TOOLS begins with https
        archive.open("wb") as file,
    ):
        shutil.copyfileobj(answer, file)
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if found != digests[machine()]:
        raise FailedError(f"The download has SHA-256 {found}, not the pinned one. Nothing of it was kept")
    shutil.unpack_archive(archive, into / "whole", filter="data")


def npm(tool: str, into: pathlib.Path) -> None:
    whole = into / "whole"
    shutil.copytree(HERE / tool, whole, ignore=shutil.ignore_patterns("node_modules"))
    options = ("--ignore-scripts", "--no-audit", "--no-fund", "--cache", str(into / "cache"))
    run("npm", "ci", "--prefix", str(whole), *options)


@contextlib.contextmanager
def alone() -> Generator[None]:
    """Holds the folder for this run. The system lets go of the lock when a run ends in any way, so what is unfinished in
    the folder once it is held belongs to nobody."""
    import fcntl  # Not there on Windows, where nothing is installed

    tools_folder().mkdir(parents=True, exist_ok=True)
    with (tools_folder() / ".lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("Waiting for another run of this installer.", flush=True)
            fcntl.flock(lock, fcntl.LOCK_EX)
        for left in (one for tool in (*TOOLS, *PACKAGES) for one in tools_folder().glob(f".{tool}-*")):
            shutil.rmtree(left, ignore_errors=True)
        yield


def get(tool: str) -> None:
    with tempfile.TemporaryDirectory(prefix=f".{tool}-", dir=tools_folder()) as beside:
        into = pathlib.Path(beside)
        (npm if tool in PACKAGES else download)(tool, into)
        os.sync()  # Else a power cut could leave a folder with its final name and empty files
        (into / "whole").rename(place(tool))


def rust_missing() -> list[str]:
    has = run("rustup", "component", "list", "--installed").split()
    return [part for part in RUST_PARTS if not any(one.startswith(part) for one in has)]


def main() -> int:
    choices = argparse.ArgumentParser(description="Gets the language servers of this repository's plugin.")
    choices.add_argument("--check", action="store_true", help="Say what is missing, and get nothing")
    check = choices.parse_args().check
    if sys.platform != "linux" or machine() not in ("aarch64", "x86_64"):
        print("The language servers run on Linux alone, on aarch64 and x86_64. Nothing was installed.")
        return 0
    with contextlib.nullcontext() if check else alone():
        return see_to_all(check=check)


def see_to_all(*, check: bool) -> int:
    lacking: list[str] = []
    for tool in (*TOOLS, *PACKAGES):
        if place(tool).is_dir():
            continue
        print(f"{place(tool).name}: {'missing' if check else 'getting it'}", flush=True)
        try:
            if check:
                lacking.append(tool)
            else:
                get(tool)
        except (FailedError, OSError, shutil.ReadError) as problem:
            lacking.append(tool)
            print(f"{place(tool).name}: FAILED. {problem}", file=sys.stderr, flush=True)
    try:
        if check:
            os.environ["RUSTUP_AUTO_INSTALL"] = "0"  # Else rustup would get a missing toolchain, only to list it
        if parts := rust_missing():
            print(f"{' and '.join(parts)}: {'missing' if check else 'getting them'}", flush=True)
            if check:
                lacking += parts
            else:
                run("rustup", "component", "add", *parts)
    except FailedError as problem:
        lacking.append("rust-analyzer")
        print(f"rust-analyzer: {'missing' if check else 'FAILED'}. {problem}", file=sys.stderr, flush=True)
    if lacking:
        print(f"Not every language server is there. {'Missing' if check else 'Failed'}: {', '.join(lacking)}.")
        return 1
    print(f"Every language server is there, in {tools_folder()} and in rustup's toolchain.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
