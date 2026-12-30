"""Read the workspace version or commit and tag a new one locally."""
from pathlib import Path
import re
import subprocess
import sys

manifest = Path("Cargo.toml")
lock = Path("Cargo.lock")
original = manifest.read_bytes()
match = re.search(rb'(?m)^\[workspace\.package\]\r?\nversion = "([^"]+)"', original)
if not match:
    sys.exit("Missing workspace package version")
old = match[1].decode()
if len(sys.argv) == 1:
    print(old)
    sys.exit()

action, value = sys.argv[1:]
if action == "bump":
    parts = ["major", "minor", "patch"]
    if value not in parts:
        sys.exit("Choose major, minor or patch")
    numbers = list(map(int, re.split(r"[-+]", old, maxsplit=1)[0].split(".")))
    index = parts.index(value)
    numbers[index] += 1
    numbers[index + 1:] = [0] * (2 - index)
    value = ".".join(map(str, numbers))
elif action != "set" or not re.fullmatch(r"[0-9][0-9A-Za-z.+-]*", value):
    sys.exit("Supply a semantic version, for example 1.2.0-rc.1")

tag = f"v{value}"
files = [str(manifest), str(lock)]
if subprocess.check_output(["git", "status", "--porcelain", "--", *files]):
    sys.exit("Commit or stash changes to Cargo.toml and Cargo.lock before versioning.")
if subprocess.check_output(["git", "tag", "--list", tag]):
    sys.exit(f"{tag} already exists. Choose a different version.")

# Cargo validates SemVer and updates only workspace packages in the lockfile.
before = lock.read_bytes()
try:
    manifest.write_bytes(original[:match.start(1)] + value.encode() + original[match.end(1):])
    subprocess.run(["cargo", "update", "--offline", "--workspace", "--quiet"], check=True)
    subprocess.run(["git", "commit", "--only", "-m", f"Release {tag}", "--", *files], check=True)
except BaseException as error:
    manifest.write_bytes(original)
    if lock.read_bytes() != before:
        lock.write_bytes(before)
    if isinstance(error, subprocess.CalledProcessError):
        sys.exit("Version unchanged")
    raise
if subprocess.run(["git", "tag", tag]).returncode:
    sys.exit(f"Version committed but tagging failed. Check HEAD before retrying git tag {tag}.")
print(f"{old} → {value} (local tag {tag})")
