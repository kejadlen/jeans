# Run jeans

`bin/jeans` is a [DotSlash](https://dotslash-cli.com) file that fetches a
prebuilt binary from a GitHub release. No release exists yet, so the file is a
placeholder that fails until the first one. Until then, build the binary from
a checkout of this repository.

```bash
cargo build
target/debug/jeans
```

Or enter `nix develop` first, which provides the toolchain. Invoked with no
arguments, `jeans` lists its commands.

To run the checks that CI runs, use [just](https://just.systems):

```bash
just all
```

That formats the code, runs clippy, and runs the Rust tests under a coverage
gate. The tests run real jj in temporary repositories.
