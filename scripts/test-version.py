"""Exercise the just recipes without touching the checkout's version or Git state."""
from pathlib import Path
import shutil
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    for name in ("Cargo.toml", "Cargo.lock", "justfile", "scripts/version.py", "rust-toolchain.toml"):
        (root / name).parent.mkdir(exist_ok=True)
        shutil.copyfile(name, root / name)
    crates = ("lumen-core", "lumen-desktop")
    for crate in crates:
        member = Path("crates") / crate
        (root / member / "src").mkdir(parents=True)
        (root / member / "src/lib.rs").touch()
        shutil.copyfile(member / "Cargo.toml", root / member / "Cargo.toml")

    def run(*args):
        return subprocess.check_output(["just", *args], cwd=root, text=True).strip()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

    git("init", "-q")
    git("config", "user.name", "Version test")
    git("config", "user.email", "test@example.invalid")
    git("config", "commit.gpgSign", "false")
    git("config", "tag.gpgSign", "false")
    git("add", ".")
    git("commit", "-qm", "Initial workspace")
    (root / "unrelated").touch()
    git("add", "unrelated")

    run("set-version", "1.2.3-rc.1+build.7")
    assert run("version") == "1.2.3-rc.1+build.7"
    assert git("tag", "--points-at", "HEAD") == "v1.2.3-rc.1+build.7"
    for part, expected in (("patch", "1.2.4"), ("minor", "1.3.0"), ("major", "2.0.0")):
        run("bump", part)
        assert run("version") == expected
        assert git("tag", "--points-at", "HEAD") == f"v{expected}"
        assert git("diff", "--cached", "--name-only") == "unrelated"
        assert not git("diff", "HEAD", "--", "Cargo.toml", "Cargo.lock")
        for crate in crates:
            assert f'name = "{crate}"\nversion = "{expected}"' in (root / "Cargo.lock").read_text()

    lock = (root / "Cargo.lock").read_bytes()
    result = subprocess.run(["just", "set-version", "01.2.3"], cwd=root, capture_output=True)
    assert result.returncode and run("version") == "2.0.0"
    assert (root / "Cargo.lock").read_bytes() == lock

    head = git("rev-parse", "HEAD")
    git("tag", "v2.0.1")
    result = subprocess.run(["just", "bump", "patch"], cwd=root, capture_output=True)
    assert result.returncode and git("rev-parse", "HEAD") == head
    assert not git("diff", "HEAD", "--", "Cargo.toml", "Cargo.lock")

    git("config", "user.name", "")
    result = subprocess.run(["just", "bump", "minor"], cwd=root, capture_output=True)
    assert result.returncode and not git("tag", "--list", "v2.1.0")
    assert not git("diff", "HEAD", "--", "Cargo.toml", "Cargo.lock")
    git("config", "user.name", "Version test")

    (root / "Cargo.lock").write_bytes(lock + b"\n# in progress\n")
    result = subprocess.run(["just", "bump", "minor"], cwd=root, capture_output=True)
    assert result.returncode and git("rev-parse", "HEAD") == head
    assert (root / "Cargo.lock").read_bytes().endswith(b"# in progress\n")
