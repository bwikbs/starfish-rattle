# starfish-rattle

A port of the browser engine [starfish-rs](https://github.com/bwikbs/starfish-rs) to
[Rattle](https://github.com/anthropics/rattle). It renders a static HTML page to a PNG.

```sh
tool/rattle.sh build      # with Rattle; prints the path of the program
cargo build --release     # the same source with rustc
starfish render docs/examples/demo.html -o out.png --width 800
```

`tool/rattle.sh` needs a bootstrapped Rattle; set `RATTLE_HOME` to its `rattle/` folder.
Text needs DejaVu Sans in `/usr/share/fonts/truetype/dejavu/`, or `--font PATH`.

Rattle builds are `--unproved` so far: the code is tested, and nothing in it is proved.
Rattle runs on x86-64 Linux only.

The road map and the interfaces are in [docs/PLAN.md](docs/PLAN.md).

## Licence

MIT, see [LICENSE](LICENSE). Code taken from other projects is listed in [NOTICE](NOTICE). `crates/jpeg` follows
libjpeg-turbo in part and is also under the [IJG](crates/jpeg/README.ijg) and zlib licences.
