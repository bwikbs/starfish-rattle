#!/usr/bin/env python3
"""Compare the boxes of random grids with Chrome, to 1/64 px (docs/PLAN-M6.md, 5.2).

  tool/m6-random.py [SEED [COUNT]]    each page has a seed of its own: SEED, SEED + 1, ..

STARFISH is our program and CHROME that of Chrome. Prints each page that differs, and exits with 1 if one does.
What docs/PLAN-M6.md 1.4 says is not made: a line before the first one of an axis that has no template. Nor are baselines across (1.3).
"""
import html, json, os, random, re, struct, subprocess, sys, tempfile

STYLE = "<!DOCTYPE html><style>body{margin:0;font-size:0;line-height:0}b{display:inline-block;vertical-align:top}</style>"
# The content boxes, by the order in which a grid or a flex container has its items.
SCRIPT = """<script>onload=()=>{const out=[];for(const f of document.querySelectorAll('iframe')){const o=[];
const walk=e=>{const s=getComputedStyle(e),r=e.getBoundingClientRect(),n=k=>Math.floor((parseFloat(s[k])||0)*64+.01)/64;
if(e.tagName!='WBR')o.push([r.x+n('borderLeftWidth')+n('paddingLeft'),r.y+n('borderTopWidth')+n('paddingTop'),
r.width-n('borderLeftWidth')-n('borderRightWidth')-n('paddingLeft')-n('paddingRight'),
r.height-n('borderTopWidth')-n('borderBottomWidth')-n('paddingTop')-n('paddingBottom')].map(x=>Math.round(x*64)));
let c=[...e.children];if(/grid|flex/.test(s.display)){const k=x=>getComputedStyle(x).position=='absolute'?0:+getComputedStyle(x).order;
c.sort((a,b)=>k(a)-k(b))}c.forEach(walk)};
walk(f.contentDocument.body);out.push(o)}document.body.textContent='BOXES'+JSON.stringify(out)+'END'}</script>"""


def chrome(pages):
    boxes = []
    for i in range(0, len(pages), 100):
        # A bar that comes and goes would leave margins that are of the narrower width.
        frames = "".join(f'<iframe width=800 height=600 scrolling=no style="border:0" srcdoc="{html.escape(p)}"></iframe>' for p in pages[i:i + 100])
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/p.html", "w") as f:
                f.write("<!DOCTYPE html><meta charset=utf-8>" + SCRIPT + frames)
            command = [os.environ.get("CHROME", "google-chrome"), "--headless=new", "--disable-gpu", "--no-first-run", "--hide-scrollbars",
                       "--force-device-scale-factor=1", f"--user-data-dir={folder}/user", "--dump-dom", f"file://{folder}/p.html"]
            out = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, timeout=120).stdout
        boxes += json.loads(re.search(r"BOXES(\[.*)END", out)[1])
    return boxes


def ours(page):
    with tempfile.NamedTemporaryFile("w", suffix=".html") as f:
        f.write(page)
        f.flush()
        command = [os.environ.get("STARFISH", "target/release/starfish"), "dump", "layout", f.name, "--width", "800"]
        out = subprocess.run(command, stdout=subprocess.PIPE, text=True, timeout=20, check=True).stdout
    rows = [line.split() for line in out.splitlines()]
    boxes = [r[3:7] for r in rows if r[0] == "B" and r[2] in ("BlockContainer", "InlineBlock", "Image")]
    return [[round(struct.unpack(">f", bytes.fromhex(v))[0] * 64) for v in b] for b in boxes[1:]]


def compare(pages):
    """The indices of `pages` that differ, each with the first box that does."""
    found = []
    for i, (page, want) in enumerate(zip(pages, chrome(pages))):
        got = ours(page)
        if got != want:
            at = next((k for k, (a, b) in enumerate(zip(got, want)) if a != b), min(len(got), len(want)))
            found.append((i, f"box {at}: ours {got[at:at + 1]} Chrome {want[at:at + 1]} of {len(got)} and {len(want)}"))
    return found


class Maker:
    def __init__(self, seed):
        self.r = random.Random(seed)

    def some(self, chance, make):
        return make() if self.r.random() < chance else ""

    def px(self, most):
        return f"{self.r.choice([self.r.randint(0, most), round(self.r.uniform(0, most), 2)])}px"

    def breadth(self, is_max=False):
        fixed = [self.px(120), f"{self.r.choice([5, 10, 25, 33.3, 50])}%"]
        fr = [f"{self.r.choice([0, .2, .5, 1, 1, 1, 2, 3])}fr"] * 2
        return self.r.choice(fixed + ["auto", "auto", "min-content", "max-content"] + (fr if is_max else []))

    def track(self):
        if self.r.random() < .3:
            return f"minmax({self.breadth()},{self.breadth(True)})"
        return f"fit-content({self.sized()})" if self.r.random() < .1 else self.breadth(True)

    def sized(self):
        return self.r.choice([self.px(120), self.px(120), "10%", "33.3%"])

    def fill(self):
        track = lambda: self.r.choice([self.sized(), self.sized(), f"minmax({self.sized()},{self.breadth(True)})", f"minmax({self.breadth()},{self.sized()})"])
        beside = lambda: "".join(self.names() + " " + track() for _ in range(self.r.choice([0, 0, 1, 2]))) + self.names()
        run = " ".join(self.names() + track() for _ in range(self.r.choice([1, 1, 2, 3]))) + self.names()
        return f"{beside()} repeat({self.r.choice(['auto-fill', 'auto-fit'])},{run}) {beside()}"

    def tracks(self):
        if self.r.random() < .2:
            return self.fill()
        n, out = self.r.randint(1, 5), []
        while n > 0:
            k = self.r.randint(1, n)
            run = " ".join(self.names() + self.track() for _ in range(self.r.randint(1, 2))) + self.names()
            repeats = self.r.random() < .3
            out.append(self.names() + (f"repeat({k},{run})" if repeats else self.track()))
            n -= k if repeats else 1
        return " ".join(out) + self.names()

    def names(self):
        return self.some(.2, lambda: f" [{self.r.choice(['a', 'b', 'a b', 'a-start', 'b-end', 'c-end'])}] ")

    def areas(self):
        columns, rows = self.r.randint(1, 5), self.r.randint(1, 4)
        cells = [["."] * columns for _ in range(rows)]
        for name in "abc":
            x, y = self.r.randrange(columns), self.r.randrange(rows)
            right = self.r.randrange(x, columns)
            area = [(i, j) for j in range(y, self.r.randint(y, rows - 1) + 1) for i in range(x, right + 1)]
            if all(cells[j][i] == "." for i, j in area):
                for i, j in area:
                    cells[j][i] = name
        return "grid-template-areas:" + " ".join(f'"{" ".join(row)}"' for row in cells) + ";"

    def lines(self, axis, has_template):
        if self.r.random() < .4:
            name = lambda: self.r.choice("aaabbcz") + self.r.choice(["", "", "", "-start", "-end"])
            line = lambda: name() + self.r.choice(["", "", " 1", " 2", " 3"] + ([" -1", " -2", " -4"] if has_template else []))
            span = lambda: "span " + name() + self.r.choice(["", " 2"])
            number = self.r.randint(1, 6)
            return f"grid-{axis}:" + self.r.choice([name(), line(), f"{line()}/{line()}", f"{line()}/{span()}", f"{number}/{span()}", span(), f"{line()}/span 2"]
                + ([f"{span()}/{line()}", f"{span()}/{number}"] if has_template else [])) + ";"
        n = self.r.choice([1, 2, 3, 4, 5, 6] + ([-1, -2, -3, -5] if has_template else []))
        span = f"span {self.r.randint(1, 4)}"
        # From the last line back is before the first one if there is no template.
        back = [f"{span}/{n}", f"auto/{n}"] if has_template else [f"span 2/{abs(n) + 2}"]
        return f"grid-{axis}:" + self.r.choice([str(n), span, span, f"{n}/{span}", f"{n}/{abs(n) + 2}"] + back) + ";"

    def align(self, names, more=()):
        words = ["normal", "stretch", "start", "center", "end", "center", "end", *more]
        return "".join(self.some(.2, lambda: f"{name}:{self.r.choice(words)};") for name in names)

    def edges(self):
        side = lambda: self.r.choice([self.px(12), "0", "5%"])
        return self.some(.2, lambda: f"margin:{side()} {side()} {side()} {self.r.choice(['-7px', side()])};") \
            + self.some(.1, lambda: f"margin-{self.r.choice(['left', 'right', 'top', 'bottom', 'inline', 'block'])}:auto;") \
            + self.some(.15, lambda: f"padding:{side()} {side()};") + self.some(.1, lambda: "border:3px solid;") \
            + self.some(.1, lambda: "box-sizing:border-box;")

    def limits(self):
        size = lambda most: self.r.choice([self.px(most), self.px(most), "50%", "110%"])
        return self.some(.15, lambda: f"width:{size(150)};") + self.some(.15, lambda: f"height:{size(60)};") \
            + self.some(.12, lambda: f"min-width:{size(90)};") + self.some(.1, lambda: f"max-width:{size(90)};") \
            + self.some(.1, lambda: f"min-height:{size(50)};") + self.some(.08, lambda: f"max-height:{size(50)};") \
            + self.some(.12, lambda: "overflow:hidden;")

    def item(self, columns, rows, depth):
        style = self.some(.3, lambda: self.lines("column", columns)) + self.some(.3, lambda: self.lines("row", rows)) \
            + self.some(.1, lambda: f"grid-area:{self.r.choice('abcz')};") + self.edges() + self.limits() \
            + self.align(["justify-self"]) + self.align(["align-self"], ["baseline"] * 3) \
            + self.some(.1, lambda: f"order:{self.r.randint(-1, 2)};") + self.some(.06, lambda: "position:relative;left:3px;top:10%;")
        if depth and self.r.random() < .2:
            return self.grid(style, depth - 1) if self.r.random() < .6 else self.flex(style)
        if self.r.random() < .04:
            # Its lines would be those of its containing block (1.3).
            style = re.sub("grid-[^;]*;", "", style) + "position:absolute;"
        return f"<div style='{style}'>{self.content()}</div>"

    def content(self):
        line = self.some(.3, lambda: ";vertical-align:baseline")
        bits = [f"<b style='width:{self.px(70)};height:{self.px(25)}{line}'></b>" for _ in range(self.r.choice([0, 1, 1, 2, 3]))]
        return "<wbr>".join(bits)

    def flex(self, style):
        style += "display:flex;" + self.some(.4, lambda: "flex-direction:column;") + self.some(.3, lambda: "flex-wrap:wrap;") + self.some(.3, lambda: "gap:5px;")
        items = [f"<div style='{self.some(.4, lambda: 'flex:1;')}{self.some(.3, lambda: 'width:' + self.px(80) + ';')}'>{self.content()}</div>" for _ in range(self.r.randint(0, 3))]
        return f"<div style='{style}'>{''.join(items)}</div>"

    def grid(self, style, depth):
        columns, rows = self.r.random() < .85, self.r.random() < .5
        style += f"display:{self.r.choice(['grid'] * 7 + ['inline-grid'])};" + self.some(.25, lambda: "grid-auto-flow:column;") \
            + self.align(["justify-content", "align-content"], ["space-between", "space-around", "space-evenly"]) \
            + self.align(["justify-items"]) + self.align(["align-items"], ["baseline"] * 3) + self.some(.5, lambda: f"gap:{self.r.choice([self.px(15), '3px 5%', '10% 4px'])};") \
            + (f"grid-template-columns:{self.tracks()};" if columns else "") + (f"grid-template-rows:{self.tracks()};" if rows else "") + self.some(.3, self.areas) \
            + self.some(.25, lambda: f"grid-auto-rows:{self.track()} {self.track()};") + self.some(.25, lambda: f"grid-auto-columns:{self.track()} {self.track()};")
        return f"<div style='{style}'>" + "".join(self.item(columns, rows, depth) for _ in range(self.r.randint(0, 12))) + "</div>"

    def page(self):
        size = self.r.choice(["", f"width:{self.px(500)};", f"width:{self.px(500)};", "float:left;"]) + self.some(.4, lambda: f"height:{self.px(300)};") \
            + self.some(.15, lambda: f"min-height:{self.px(300)};") + self.some(.1, lambda: f"max-height:{self.px(200)};") \
            + self.some(.1, lambda: f"max-width:{self.px(300)};") + self.some(.1, lambda: f"min-width:{self.px(300)};")
        return STYLE + self.some(.3, lambda: f"<div style='width:{self.px(300)}'>") + self.grid(size + self.some(.2, self.edges), 1)


if __name__ == "__main__":
    first, count = ([int(a) for a in sys.argv[1:]] + [1, 3000][len(sys.argv) - 1:])[:2]
    pages = [Maker(first + i).page() for i in range(count)]
    found = compare(pages)
    for i, what in found:
        print(f"seed {first + i}: {what}\n  {pages[i][len(STYLE):]}")
    print(f"{len(found)} of {count} differ, seeds {first} to {first + count - 1}")
    sys.exit(bool(found))
