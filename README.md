# starfish-rattle

A port of the browser engine [starfish-rs](https://github.com/bwikbs/starfish-rs) to
[Rattle](https://github.com/anthropics/rattle). It renders a static HTML page to a PNG.

```sh
tool/rattle.sh build      # with Rattle; prints the path of the program
cargo build --release     # the same source with rustc
starfish render docs/examples/demo.html -o out.png --width 800
```

## What it draws

- **Text:** wrapping, alignment, bold, italic, monospaced, underline, overline and line-through, letter spacing, preserved
  white space, in DejaVu Sans and DejaVu Sans Mono. Korean, Chinese and Japanese come from one TrueType font.
- **Layout:** blocks and lines, margins that collapse, floats, relative, absolute and fixed positions, inline-blocks,
  flexbox, tables, lists, `vertical-align`, minimum and maximum sizes, `box-sizing`, and quirks mode for pages without a
  doctype.
- **Painting:** colours, borders side by side, boxes of inline elements, linear gradients, rounded corners, one outer shadow,
  opacity, `overflow`, `z-index`, and form controls as plain boxes that take no input.
- **Encodings:** UTF-8, windows-1252 (ISO-8859-1) and UTF-16, by the byte order mark, `<meta charset>` or `@charset`.
- **Images:** PNG and JPEG, from files and `data:` URLs.
- **Addresses:** paths, `file:` and `data:` URLs, from the page or its `<base href>`. The page itself can be a `file:` URL, too.
- **CSS:** `<style>`, `<link rel=stylesheet>` and `@import`, type, class, id and attribute selectors with
  all combinators, `:first-child`, `:nth-child()`, `:not()` and the like, `::before` and `::after`, `@media`, `var()`,
  `calc()`, `!important`, `style=`, and presentational attributes.

Not yet: grid, `transform`, inline SVG, justified text, `position: sticky`, dashed and dotted borders, radial gradients,
background images, web fonts and CFF fonts, right-to-left text, other encodings such as EUC-KR, what is in an
`<iframe>`, `<video>` or `<canvas>` (only its room is there), JavaScript, and anything over the network.
[docs/PLAN-M2.md](docs/PLAN-M2.md), 1.2, [docs/PLAN-M2B.md](docs/PLAN-M2B.md), 2.4 and 8, and
[docs/PLAN-M3.md](docs/PLAN-M3.md), 1.4 list the known differences from Chrome, and [docs/PLAN.md](docs/PLAN.md) what
comes next.

## Notes

`tool/rattle.sh` needs a bootstrapped Rattle; set `RATTLE_HOME` to its `rattle/` folder.
Text needs DejaVu Sans in `/usr/share/fonts/truetype/dejavu/`, or `--font PATH`. Korean needs a font such as NanumGothic, or
`--font-fallback PATH`.

Rattle builds are `--unproved` so far: the code is tested, and nothing in it is proved.
Rattle runs on x86-64 Linux only.

The interfaces and work packages are in [docs/](docs/).

## Licence

MIT, see [LICENSE](LICENSE). Code taken from other projects is listed in [NOTICE](NOTICE). `crates/jpeg` follows
libjpeg-turbo in part and is also under the [IJG](crates/jpeg/README.ijg) and zlib licences.
