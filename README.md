# starfish-rattle

A port of the browser engine [starfish-rs](https://github.com/bwikbs/starfish-rs) to
[Rattle](https://github.com/anthropics/rattle). It renders a static HTML page to a PNG.

```sh
tool/rattle.sh build      # with Rattle; prints the path of the program
cargo build --release     # the same source with rustc
starfish render docs/examples/demo.html -o out.png --width 800
```

## What it draws

- **Text:** wrapping, alignment, bold, underline, overline and line-through, in DejaVu Sans.
- **Layout:** blocks and lines, margins that collapse, floats, relative, absolute and fixed positions, inline-blocks,
  flexbox, lists, minimum and maximum sizes, `box-sizing`.
- **Painting:** colours, borders, linear gradients, rounded corners, one outer shadow, opacity.
- **Images:** PNG and JPEG files, from paths beside the page or absolute ones.
- **CSS:** type, class, id, child and descendant selectors, `!important`, `style=`, and presentational attributes.

Not yet: tables, form controls, borders of one side, boxes of inline elements, `overflow`, `z-index`, grid, italic and
monospaced text, scripts other than Latin, Greek and Cyrillic, `@media`, `var()`, `calc()`, `:first-child` and other
pseudo-classes, linked style sheets, JavaScript, and anything over the network. [docs/PLAN-M2.md](docs/PLAN-M2.md), 1.2 lists
the known differences from Chrome, and [docs/PLAN.md](docs/PLAN.md) what comes next.

## Notes

`tool/rattle.sh` needs a bootstrapped Rattle; set `RATTLE_HOME` to its `rattle/` folder.
Text needs DejaVu Sans in `/usr/share/fonts/truetype/dejavu/`, or `--font PATH`.

Rattle builds are `--unproved` so far: the code is tested, and nothing in it is proved.
Rattle runs on x86-64 Linux only.

The interfaces and work packages are in [docs/](docs/).

## Licence

MIT, see [LICENSE](LICENSE). Code taken from other projects is listed in [NOTICE](NOTICE). `crates/jpeg` follows
libjpeg-turbo in part and is also under the [IJG](crates/jpeg/README.ijg) and zlib licences.
