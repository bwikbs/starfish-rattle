# starfish-rattle

A port of the browser engine [starfish-rs](https://github.com/bwikbs/starfish-rs) to
[Rattle](https://github.com/anthropics/rattle). It renders a static HTML page to a PNG.

```sh
tool/rattle.sh build      # with Rattle; prints the path of the program
cargo build --release     # the same source with rustc
starfish render docs/examples/demo.html -o out.png --width 800
starfish render http://127.0.0.1:8000/ -o out.png
```

## What it draws

- **Text:** wrapping, alignment, bold, italic, monospaced, underline, overline and line-through, letter spacing, preserved
  white space, in DejaVu Sans and DejaVu Sans Mono, and in the fonts of `@font-face` (TrueType, WOFF and WOFF2) by family, weight,
  style and `unicode-range`. Korean, Chinese and Japanese come from one TrueType font.
- **Layout:** blocks and lines, margins that collapse, floats, relative, absolute and fixed positions, inline-blocks,
  flexbox with `order`, grids with tracks, gaps, areas, lines by number and name, automatic placement, `auto-fill` and `auto-fit`, and alignment, tables, lists, `vertical-align`, minimum and maximum sizes, `box-sizing`, `transform` as far as it moves a box, and
  quirks mode for pages without a doctype.
- **Painting:** colours, borders side by side, boxes of inline elements, linear gradients, rounded corners, one outer shadow,
  opacity, `overflow`, `z-index`, and form controls as plain boxes that take no input.
- **Encodings:** UTF-8, windows-1252 (ISO-8859-1) and UTF-16, by the byte order mark, `Content-Type`, `<meta charset>` or `@charset`.
- **Images:** PNG, JPEG, and the shapes and paths of an inline `<svg>` with their fills and strokes, also by `<use>` and `<symbol>`.
- **Addresses:** pages, style sheets, images and fonts from files and over plain `http:`, and all but pages from `data:` URLs, too.
  They start from the page or its `<base href>`, and redirects are followed. **`https:` is not supported**, so most sites cannot
  be drawn.
- **CSS:** `<style>`, `<link rel=stylesheet>` and `@import`, type, class, id and attribute selectors with
  all combinators, `:first-child`, `:nth-child()`, `:not()` and the like, `::before` and `::after`, `@media`, `var()`,
  `calc()`, `!important`, `style=`, and presentational attributes.

Not yet: `subgrid` and `dense` in a grid, `align-content` in a flexbox, turning and scaling by `transform` outside of an `<svg>`, justified text, `position: sticky`, dashed and dotted borders, radial and conic gradients,
the `alt` text of missing images, `display: flow-root`, list markers inside of the text, background images, CFF fonts, right-to-left text,
kerning between a letter and a space, other encodings such as EUC-KR, what is in an `<iframe>`, `<video>` or `<canvas>`, dashes, gradients, masks, images and text in an `<svg>`, SVG files, JavaScript, `https:`, and
compressed responses.
[docs/PLAN-M2.md](docs/PLAN-M2.md), 1.2, [docs/PLAN-M2B.md](docs/PLAN-M2B.md), 2.4 and 8,
[docs/PLAN-M3.md](docs/PLAN-M3.md), 1.4, [docs/PLAN-M4.md](docs/PLAN-M4.md), 1.4 and 9, [docs/PLAN-M5.md](docs/PLAN-M5.md), 1.5 and 9, and
[docs/PLAN-M6.md](docs/PLAN-M6.md), 9 list the known differences from Chrome, and [docs/PLAN.md](docs/PLAN.md) what comes next.

## The network

- **Drawing a local file can send requests**, as in a browser: what it names with `http:` is asked for, and those servers see it. To
  draw a file that you do not trust without that, run the program without a network, such as with `unshare -rn`.
- A request has no `Referer`, no cookies and nothing about you or your computer. There is no cache, and no proxy is used.
- A page from a server cannot read files. One from a public address cannot reach this computer or a private network either. The
  same holds for what a style sheet from there imports, also if the page is a local file.
- A font from another server than that of the page is used only if that server allows it with `Access-Control-Allow-Origin`, as in
  a browser. For a local file every server is another one. Only the fonts that the text needs are asked for.
- A server has 10 seconds for a page, and then 30 for all that is in it. A lookup of a name can take longer.
- These limits are for loading. **Nothing limits the time and memory of drawing**: a page of under a megabyte that is made for it
  can take a minute, and one of a few megabytes gigabytes. For a page that you do not trust, set limits from outside, such as with `timeout` and `ulimit -v`.
- A page that comes with an error, such as 404, is drawn. Its status is on stderr, and the exit code is 0.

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
