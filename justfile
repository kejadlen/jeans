default: all

fmt:
    cargo fmt --all

clippy:
    cargo clippy --all-targets -- -D warnings

coverage:
    ./bin/coverage


all: fmt clippy coverage
