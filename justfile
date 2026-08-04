set positional-arguments := true

default:
    @just --list

install:
    cargo install --path crates/sgw-cli

test:
    cargo test

fmt:
    cargo fmt --all

sgw *args:
    cargo run -q -p sgw-cli --bin sgw -- "$@"
