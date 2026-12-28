"""Run the platform's release build without embedding local Rust source roots."""

import os
from pathlib import Path
import subprocess
import sys


def release_flags(env, repository, home):
    # Cargo uses unit separators so paths with spaces stay one argument.
    encoded = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = encoded.split("\x1f") if encoded else env.get("RUSTFLAGS", "").split()
    # rustc applies the last matching prefix first.
    for path, alias in ((home, "home"), (repository, "WatchBridge")):
        flags.append(f"--remap-path-prefix={path}={alias}")
    return "\x1f".join(flags)


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    env = os.environ.copy()
    env["CARGO_ENCODED_RUSTFLAGS"] = release_flags(env, root, Path.home())
    command = ["bun", "run", "tauri", "build", *sys.argv[1:]]
    sys.exit(subprocess.run(command, env=env, cwd=root).returncode)
