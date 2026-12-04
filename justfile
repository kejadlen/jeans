default: all

fmt:
    cargo fmt --all

clippy:
    cargo clippy --all-targets -- -D warnings

coverage:
    ./bin/coverage

# Runs the Ruby suite from the original plugin against the Rust binary.
# Expected to fail until the port lands.
parity:
    cargo build --quiet
    JEANS="$PWD/target/debug/jeans" ruby test/jeans_test.rb

all: fmt clippy coverage
