# dirpick task runner. Run `just` for the menu or `just --choose` to pick a recipe.

# List available commands.
[private]
default:
    @just --list

# Install this checkout into ~/.local/bin and verify the command.
sync:
    scripts/sync.sh

# Install into a temporary root and run the installed-binary checks.
install-check:
    scripts/install-check.sh

# Run dirpick from this checkout, for example: just run --help
run *args:
    cargo run --locked -- {{args}}

# Download the locked dependencies.
fetch:
    cargo fetch --locked

# Run format, clippy, test, and notice checks.
check: fmt-check lint test notices-check

# Run the test suite, including the PTY journeys.
test:
    cargo test --locked

# Run clippy on all targets with warnings denied.
lint:
    cargo clippy --all-targets --locked -- -D warnings

# Format the code.
fmt:
    cargo fmt

# Fail if the code is not formatted.
fmt-check:
    cargo fmt --check

# Build a debug binary.
build:
    cargo build --locked

# Build an optimized binary at target/release/dirpick.
build-release:
    cargo build --release --locked

# Regenerate THIRD_PARTY_NOTICES.txt from locked registry sources.
notices:
    python3 -B scripts/dependency_notices.py

# Fail if the third-party notice bundle is out of date.
notices-check:
    python3 -B scripts/dependency_notices.py --check

# Recapture the README terminal screenshots in assets/readme/.
readme-screenshots:
    cargo build --locked
    uv run scripts/readme_screenshots.py

# Regenerate the README diagram SVGs (set ARCHIFY to the archify skill directory).
readme-diagrams:
    scripts/readme-diagrams.sh

# Remove build output.
clean:
    cargo clean
