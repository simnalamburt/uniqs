uniqs
========
[`uniq(1)`] alternative with streaming support.

```console
$ uniqs -h
uniq(1) alternative with streaming support

Usage: uniqs [OPTIONS] [INPUT] [OUTPUT]
       uniqs <COMMAND>

Commands:
  completion  Generate shell completion script for specified shell
  help        Print this message or the help of the given subcommand(s)

Arguments:
  [INPUT]   Path of the input file (default: stdin)
  [OUTPUT]  Path of the output file (default: stdout)

Options:
  -c, --count    Prefix lines by the number of occurrences
  -h, --help     Print help (see more with '--help')
  -V, --version  Print version
```

### Comparison with [`uniq(1)`]
`... \| sort \| uniq` | `... \| uniqs` | `... \| uniqs -c`
--------------|---------|------------
![Video of the results when using sort-then-uniq](https://i.hyeon.me/uniqs/sort-then-uniq.webp) | ![Video of the results when using uniqs](https://i.hyeon.me/uniqs/uniqs.webp) | ![Video of the results when using uniqs with a count option](https://i.hyeon.me/uniqs/uniqs-c.webp)


### Installation
Using Homebrew in macOS:
```bash
brew install simnalamburt/x/uniqs
```

Using Cargo:
```bash
cargo install uniqs
```

### Cross-compilation
Since this is a pure Rust project, it can be cross-compiled without installing a
separate toolchain.
```bash
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo build -r --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl
```

For macOS:
```bash
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo --config .cargo/darwin.toml build -r --target x86_64-apple-darwin --target aarch64-apple-darwin
```

&nbsp;

--------
*uniqs* is primarily distributed under the terms of both the [Apache License
(Version 2.0)] and the [MIT license]. See [COPYRIGHT] for details.

[`uniq(1)`]: https://www.gnu.org/software/coreutils/manual/html_node/uniq-invocation.html
[MIT license]: LICENSE-MIT
[Apache License (Version 2.0)]: LICENSE-APACHE
[COPYRIGHT]: COPYRIGHT
