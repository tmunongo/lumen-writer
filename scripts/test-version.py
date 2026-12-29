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

    run("set-version", "1.2.3-rc.1+build.7")
    assert run("version") == "1.2.3-rc.1+build.7"
    for part, expected in (("patch", "1.2.4"), ("minor", "1.3.0"), ("major", "2.0.0")):
        run("bump", part)
        assert run("version") == expected
        for crate in crates:
            assert f'name = "{crate}"\nversion = "{expected}"' in (root / "Cargo.lock").read_text()

    lock = (root / "Cargo.lock").read_bytes()
    result = subprocess.run(["just", "set-version", "01.2.3"], cwd=root, capture_output=True)
    assert result.returncode and run("version") == "2.0.0"
    assert (root / "Cargo.lock").read_bytes() == lock
