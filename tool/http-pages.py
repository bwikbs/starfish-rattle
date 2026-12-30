#!/usr/bin/env python3
"""tool/http-pages.py [NAME..]: draws the pages of the lists (default: all) from the file and over HTTP, which has to give the same bytes.

The server is this script, on a port of the loopback that the system picks. It tells the charset of pages as UTF-8, as without that
a page which names none looks different from a file, but none for those that begin with `enc`. A page that names a style sheet or an
image which there is has to ask the server for one. An address such as `file:a.css` is sent as `http:a.css`, which means the same there,
as a page from a server may read no file. The program is $STARFISH (the release build of cargo).
Exit code: 0 all are the same, 1 some are not, 2 bad arguments.
"""
import http.server
import os
import pathlib
import re
import socketserver
import subprocess
import sys
import tempfile
import threading

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHEET, IMAGE = (".css",), (".png", ".jpg", ".jpeg")
sent = []


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=str(ROOT))

    def guess_type(self, path):
        name = pathlib.Path(path)
        if name.suffix == ".html":
            return "text/html" if name.name.startswith("enc") else "text/html;charset=utf-8"
        return {".css": "text/css", ".txt": "text/plain", ".png": "image/png"}.get(name.suffix.lower(), "image/jpeg")

    def copyfile(self, source, outputfile):
        data = source.read()
        outputfile.write(data.replace(b'"file:', b'"http:') if self.path.endswith(".html") else data)

    def log_request(self, code="-", size="-"):
        if int(code) == 200:
            sent.append(self.path.split("?")[0].lower())

    def log_message(self, *args):
        pass


def names_one(html, suffixes):
    """Whether the page itself names a file with one of these endings that there is."""
    text = html.read_bytes().decode("latin-1")
    names = re.findall(r"""(?:src|href)\s*=\s*["']?([^"' >?#]+)""", text)
    return any(name.lower().endswith(suffixes) and ":" not in name and (html.parent / name).is_file() for name in names)


def draw(starfish, page, width, out):
    out.unlink(missing_ok=True)
    run = subprocess.run([starfish, "render", page, "--width", width, "-o", out], capture_output=True, text=True, timeout=60)
    # A page that is there has no message, such as that of a 404.
    return out.read_bytes() if run.returncode == 0 and not run.stderr else run.stderr or "no picture"


def main(names):
    starfish = os.environ.get("STARFISH") or pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/starfish"
    lists = [ROOT / "tool" / name for name in ("m2-pages.txt", "m2b-pages.txt", "m3-pages.txt", "m4-pages.txt", "m5-pages.txt", "m6-pages.txt")]
    lines = [line.split() for path in lists for line in path.read_text().splitlines() if line and line[0] != "#"]
    pages = {line[0]: line[1:3] for line in lines}
    if any(name not in pages for name in names):
        print(__doc__.splitlines()[0], file=sys.stderr)
        return 2
    # Not `http.server.HTTPServer`, which looks up the name of this computer.
    socketserver.ThreadingTCPServer.daemon_threads = True
    server = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    failed, sheets, images = 0, 0, 0
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder) / "page.png"
        for name in names or pages:
            html, width = pages[name]
            from_file = draw(starfish, ROOT / html, width, out)
            sent.clear()
            from_server = draw(starfish, f"http://127.0.0.1:{server.server_address[1]}/{html}", width, out)
            count = [sum(path.endswith(suffixes) for path in sent) for suffixes in (SHEET, IMAGE)]
            why = [f"it asked for no {what}" for what, suffixes, n in (("sheet", SHEET, count[0]), ("image", IMAGE, count[1]))
                   if n == 0 and names_one(ROOT / html, suffixes)]
            if from_file != from_server or isinstance(from_file, str):
                why.insert(0, from_server if isinstance(from_server, str) else "the pictures differ")
            print(f"FAIL {name}: {'; '.join(why)}" if why else f"same {name} ({count[0]} sheets, {count[1]} images)")
            failed += bool(why)
            sheets, images = sheets + count[0], images + count[1]
    server.shutdown()
    print(f"{len(names or pages) - failed} of {len(names or pages)} pages are the same; {sheets} sheets and {images} images over HTTP")
    return int(failed > 0)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
