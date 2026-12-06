# Run jeans

The jeans plugin runs the `jeans` on your `PATH`, and its stakeholder skill
installs one from the latest GitHub release when there's none. To install it
yourself, download your platform's archive from the
[releases](https://github.com/kejadlen/jeans/releases), or build the binary
from a checkout of this repository.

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
