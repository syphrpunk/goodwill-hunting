set positional-arguments := true

default:
    @just --list

install:
    cargo install --path crates/sgw-cli
    cargo install --path crates/sgw-tui

test:
    cargo test

fmt:
    cargo fmt --all

sgw *args:
    cargo run -q -p sgw-cli --bin sgw -- "$@"

tui *args:
    cargo run -q -p sgw-tui --bin sgw-tui -- "$@"

# Serve the live HTML dashboard on loopback (add --open to launch a browser).
serve *args:
    cargo run -q -p sgw-cli --bin sgw -- serve "$@"

# Write a static snapshot of the dashboard to disk.
report *args:
    cargo run -q -p sgw-cli --bin sgw -- report "$@"

# Collect every tracked keyword profile whose schedule is due.
sync-due *args:
    cargo run -q -p sgw-cli --bin sgw -- track-sync-due "$@"

# Fetch item details (descriptions) for tracked items so specs can be mined.
details *args:
    cargo run -q -p sgw-cli --bin sgw -- track-detail-sync "$@"
