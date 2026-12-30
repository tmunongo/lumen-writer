set positional-arguments

python := if os() == "windows" { "python" } else { "python3" }
export DEVELOPER_DIR := env("DEVELOPER_DIR", if path_exists("/Applications/Xcode.app/Contents/Developer") == "true" { "/Applications/Xcode.app/Contents/Developer" } else { "" })

default:
    @just --list

# Start the desktop app, optionally opening a project folder or --long.
dev *args:
    cargo run --locked -p lumen-desktop -- "$@"

build:
    cargo build --workspace --locked

release:
    cargo build --release --workspace --locked

# Package the optimized app for this host in target/release.
package: release
    bash scripts/package-desktop

# Enable staged checks for this checkout.
hooks:
    git config --local core.hooksPath .githooks

fmt:
    cargo fmt --all

lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Supply an optional test name to run a subset.
test *args:
    cargo test --workspace --locked "$@"

check: lint build test
    git diff --exit-code -- fixtures

# Render the desktop views to build/desktop on macOS or Linux.
render:
    LUMEN_SCREENSHOTS="$PWD/build/desktop" cargo run --locked -p lumen-desktop --example render

# Exercise the browser-backed PDF exporter.
test-pdf:
    cargo test --locked -p lumen-core paginated_pdf -- --ignored

# Show the shared Rust version.
version:
    @{{python}} scripts/version.py

# Bump patch, minor or major, commit the version files and tag locally.
bump part="patch":
    @{{python}} scripts/version.py bump "$1"

# Commit and tag an exact SemVer locally, including prerelease or build metadata.
set-version version:
    @{{python}} scripts/version.py set "$1"

# Test bumps and rollback in a disposable workspace.
test-version:
    @{{python}} scripts/test-version.py
