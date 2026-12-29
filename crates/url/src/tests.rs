use super::*;

fn parse(text: &str, base: &str) -> Option<String> {
    let base = Url::parse(base, None).unwrap();
    Url::parse(text, Some(&base)).map(|url| url.to_string())
}

fn alone(text: &str) -> Option<String> {
    Url::parse(text, None).map(|url| url.to_string())
}

// From starfish-rs crates/net/src/resolve.rs @ a905b2d. Its tests of paths are with `load_page` of the engine.

#[test]
fn file_url_passes_through_unchanged() {
    assert_eq!(Url::parse("file:///x/y.html", None), Some(Url::File("/x/y.html".to_string())));
    assert_eq!(alone("file:///x/y.html").unwrap(), "file:///x/y.html");
}

#[test]
fn http_url_passes_through() {
    let url = Url::Http { host: "example.com".to_string(), port: 80, target: "/".to_string() };
    assert_eq!(Url::parse("http://example.com/", None), Some(url));
    assert_eq!(alone("http://example.com/").unwrap(), "http://example.com/");
}

#[test]
fn join_relative_against_file_base() {
    for (text, expected) in [
        ("theme.css", "file:///a/b/theme.css"),
        ("sub/i.png", "file:///a/b/sub/i.png"),
        ("/abs.css", "file:///abs.css"),
        ("http://h/x.css", "http://h/x.css"),
    ] {
        assert_eq!(parse(text, "file:///a/b/page.html").as_deref(), Some(expected));
    }
}

#[test]
fn join_relative_against_dir_base() {
    assert_eq!(parse("theme.css", "file:///a/b/").unwrap(), "file:///a/b/theme.css");
    assert_eq!(parse("img/p.png", "file:///a/b/").unwrap(), "file:///a/b/img/p.png");
}

// Not from there. Each is as `new URL()` of Chrome gives it, without the query of a file, unless it says otherwise.

/// It was one of `images.rs`, with paths. What changed is that `..` ends at the root, and that a `File:` is read.
#[test]
fn resolve_relative_and_absolute() {
    let base = Url::from_path(Path::new("/base/page/x.html")).unwrap();
    let path = |src: &str| Url::parse(src, Some(&base))?.to_path()?.into_os_string().into_string().ok();
    for (src, expected) in [
        ("px.png", "/base/page/px.png"),
        ("/a/px.png", "/a/px.png"),
        (" \n./a.p\tng ", "/base/page/a.png"),
        ("\u{1} a\u{1}.png\u{1f}", "/base/page/a\u{1}.png"),
        ("a.png?x#y", "/base/page/a.png"),
        ("a.png#x?y", "/base/page/a.png"),
        ("a%20b%2B+%.png%2", "/base/page/a b++%.png%2"),
        ("%2541%zz", "/base/page/%41%zz"),
        ("a\\b.png", "/base/page/a/b.png"),
        ("a%5cb.png", "/base/page/a\\b.png"),
        ("./c:d.png", "/base/page/c:d.png"),
        ("1:a.png", "/base/page/1:a.png"),
        ("a b:c.png", "/base/page/a b:c.png"),
        ("nope/../a.png", "/base/page/a.png"),
        ("../%2E%2e/a.png", "/a.png"),
        ("../../../../a.png", "/a.png"),
        ("a//../b", "/base/page/a/b"),
        (".//a", "/base/page//a"),
        ("///a", "/a"),
        ("/../../a", "/a"),
        ("a.png/", "/base/page/a.png/"),
        ("File:a", "/base/page/a"),
    ] {
        assert_eq!(path(src).as_deref(), Some(expected), "{src}");
    }
    let others = ["http://a/b.png", "data:image/png;base64,", "C:/a", "//host/a", "\\\\host/a"];
    for src in others.into_iter().chain(["a%2Fb", "a%00", "a%2fb"]) {
        assert_eq!(path(src), None, "{src}");
    }
}

#[test]
fn files() {
    for (text, expected) in [
        ("", "/a/b/page.html"),
        ("#x", "/a/b/page.html"),
        ("?x", "/a/b/page.html"),
        ("file:", "/a/b/page.html"),
        ("file:?x", "/a/b/page.html"),
        (".", "/a/b/"),
        ("..", "/a/"),
        ("c/..", "/a/b/"),
        ("c/.", "/a/b/c/"),
        ("%2e.", "/a/"),
        ("%2e%2E/c", "/a/c"),
        ("%\n2e", "/a/b/"),
        ("...", "/a/b/..."),
        ("a%2eb", "/a/b/a%2eb"),
        ("a//b", "/a/b/a//b"),
        ("/", "/"),
        ("//", "/"),
        ("////a", "/a"),
        ("file:c", "/a/b/c"),
        ("file:/c", "/c"),
        ("FILE:\\\\\\c\\d", "/c/d"),
        ("//localhost/c", "/c"),
        ("file://LOCAL%68ost\\c", "/c"),
        ("//localhost", "/"),
        // Only Chrome on Windows knows letters of drives.
        ("/C:/../c", "/c"),
        ("/C|/c", "/C%7C/c"),
        ("a:/c", ""),
        (":a", "/a/b/:a"),
        ("a%zz%\u{e9} \"#", "/a/b/a%zz%%C3%A9%20%22"),
        ("!$&'()*+,-.;=@[]_~", "/a/b/!$&'()*+,-.;=@[]_~"),
        ("<>^`{|}\u{7f}\u{1}a", "/a/b/%3C%3E%5E%60%7B%7C%7D%7F%01a"),
    ] {
        let expected = (!expected.is_empty()).then(|| format!("file://{expected}"));
        assert_eq!(parse(text, "file:///a/b/page.html"), expected, "{text:?}");
    }
    assert_eq!(alone("file:c/d").unwrap(), "file:///c/d");
    assert_eq!(parse("file:c", "http://h/a/b").unwrap(), "file:///c");
    // Chrome reads files of `127.0.0.1`, too.
    for text in ["//h/c", "file://127.0.0.1/c", "file://localhost:1/c", "file://localhost./c", "file://u@localhost/c", "file://%/c"] {
        assert_eq!(parse(text, "file:///a"), None, "{text}");
    }
    for text in ["", "#", "a", "/a", "//localhost/a", "?a"] {
        assert_eq!(alone(text), None, "{text}");
    }
}

#[test]
fn http() {
    for (text, expected) in [
        ("", "http://h:81/a/b?q"),
        ("#x", "http://h:81/a/b?q"),
        ("?", "http://h:81/a/b?"),
        ("?x?/../'\"<>\u{e9} `{|}^\\", "http://h:81/a/b?x?/../%27%22%3C%3E%C3%A9%20`{|}^\\"),
        ("c?x#y?z", "http://h:81/a/c?x"),
        ("/c", "http://h:81/c"),
        ("\\c", "http://h:81/c"),
        ("..", "http://h:81/"),
        (".//c", "http://h:81/a//c"),
        ("http:c", "http://h:81/a/c"),
        ("http:/c", "http://h:81/c"),
        ("http:?c", "http://h:81/a/b?c"),
        ("//g/c", "http://g/c"),
        ("/\\g\\c", "http://g/c"),
        ("http:////g/c", "http://g/c"),
    ] {
        assert_eq!(parse(text, "http://h:81/a/b?q").as_deref(), Some(expected), "{text:?}");
    }
    for (text, expected) in [
        ("HTTP://H.x", "http://h.x/"),
        ("http:h", "http://h/"),
        ("http:/\\/h?a\\b/../c", "http://h/?a\\b/../c"),
        ("http://h:80/", "http://h/"),
        ("http://h:/", "http://h/"),
        ("http://h:00080/", "http://h/"),
        ("http://h\t:8\n1/", "http://h:81/"),
        ("http://h:0", "http://h:0/"),
        ("http://h:65535/", "http://h:65535/"),
        ("http://@h/", "http://h/"),
        ("http://:@h/", "http://h/"),
        ("http://a%2eB/", "http://a.b/"),
        ("http://a_b-!$&'()+,;=`{}~\"/", "http://a_b-!$&'()+,;=`{}~\"/"),
        ("http://1.2.3.4:5/", "http://1.2.3.4:5/"),
        ("http://%31.2.3.4/", "http://1.2.3.4/"),
        ("http://0.0.0.255/", "http://0.0.0.255/"),
        ("http://1.2.3.a/", "http://1.2.3.a/"),
        ("http://1.0xg/", "http://1.0xg/"),
        ("http://+1/", "http://+1/"),
    ] {
        assert_eq!(alone(text).as_deref(), Some(expected), "{text:?}");
    }
    for text in [
        "http:", "http://", "http:///", "http://?a", "http://#h", "http://:80/", "http://u@/", "http://h:65536/", "http://h:8a/",
        "http://h:+1/", "http://h:99999999999999999999/", "http://h:8:9/", "http://a%/", "http://a%2fb/", "http://a%00b/", "http://a|b/",
        "http://a<b/", "http://a^b/", "http://a[b/", "http://a\u{7f}/", "http://a%0ab/",
    ] {
        assert_eq!(alone(text), None, "{text:?}");
    }
}

/// Chrome takes these, but nothing can be loaded from there.
#[test]
fn what_cannot_be_loaded() {
    for text in [
        "https://h/", "ftp://h/", "about:blank", "mailto:a@b", "javascript:1", "x:y", "http://u@h/", "http://u:p@h/", "http://[::1]/",
        "http://a b/", "http://a*b/", "http://\u{e9}/", "http://%C3%A9/", "http://\u{ff11}.2.3.4/",
        // All that is a number is refused but for the usual way to write it, also what is invalid.
        "http://127.1/", "http://2130706433/", "http://0x7f.0.0.1/", "http://0x7f000001/", "http://127.0.0.0x1/", "http://127.0.0.0x/",
        "http://127.0.0.01/", "http://0177.0.0.1/", "http://127.0.0.1./", "http://1.2.3.256/", "http://a.1/", "http://1.2.3.4.5/",
    ] {
        assert_eq!(alone(text), None, "{text}");
        assert_eq!(parse(text, "file:///a/b"), None, "{text}");
    }
}

#[test]
fn data() {
    for (text, expected) in [
        ("DATA:,a", "data:,a"),
        ("da\nta:,a", "data:,a"),
        ("data:", "data:"),
        ("data:a#b,c", "data:a"),
        (" data: a b ", "data: a b"),
        ("data:,a\n\tb\r\u{1}\u{e9}\u{7f}", "data:,a%0A%09b%0D%01%C3%A9%7F"),
        ("data:a/../b\\%zz", "data:a/../b\\%zz"),
        ("data:a \"<>'^`{|}?a \"<>'^`{|}", "data:a \"<>'^`{|}?a%20%22%3C%3E%27^`{|}"),
        // Chrome keeps the space here.
        ("data:a  #b", "data:a %20"),
        // Not as in Chrome, which has `data:/b`.
        ("data:/a/../b", "data:/a/../b"),
    ] {
        assert_eq!(alone(text).as_deref(), Some(expected), "{text:?}");
        assert_eq!(parse(text, "http://h/").as_deref(), Some(expected), "{text:?}");
    }
    assert_eq!(parse("#x", "data:,a").as_deref(), Some("data:,a"));
    for text in ["", "a", "/a", "//h/a", "?a", "a#b"] {
        assert_eq!(parse(text, "data:,a"), None, "{text}");
    }
}

#[test]
fn paths() {
    let url = |path: &str| Url::from_path(Path::new(path)).map(|url| url.to_string());
    for (path, expected) in [
        ("/a/b.html", "file:///a/b.html"),
        ("/", "file:///"),
        ("/a/", "file:///a/"),
        ("//a//b", "file:///a/b"),
        ("/a/./b/../c", "file:///a/c"),
        ("/../a", "file:///a"),
        ("/..", "file:///"),
        ("/a b?c#d%e\\f|", "file:///a%20b%3Fc%23d%25e%5Cf%7C"),
        ("/%2e%2e/\u{e9}\n", "file:///%252e%252e/%C3%A9%0A"),
    ] {
        assert_eq!(url(path).as_deref(), Some(expected), "{path}");
    }
    for path in ["a/b", "", "/a\0"] {
        assert_eq!(url(path), None, "{path:?}");
    }
    // Each byte, also one that is no UTF-8.
    let name: Vec<u8> = (1..=255).filter(|b| *b != b'/').collect();
    let path = Path::new("/a").join(OsStr::from_bytes(&name));
    let url = Url::from_path(&path).unwrap();
    assert_eq!(url.to_path(), Some(path));
    assert_eq!(Url::parse(&url.to_string(), None), Some(url));
    assert_eq!(Url::Data("/a".to_string()).to_path(), None);
    assert!(Url::File("/a".to_string()).is_file() && !Url::Data("/a".to_string()).is_file());
}

/// Each as what Chrome loads, with the page `file:///a/page.html`.
#[test]
fn base() {
    let page = Url::File("/a/page.html".to_string());
    for (href, expected) in [
        ("sub/", "file:///a/sub/"),
        ("s\nub", "file:///a/sub"),
        ("", "file:///a/page.html"),
        ("http://h/b", "http://h/b"),
        ("data:,x/", "file:///a/page.html"),
        (" JAVA\nscript:1", "file:///a/page.html"),
    ] {
        assert_eq!(page.base(href).map(|url| url.to_string()).as_deref(), Some(expected), "{href:?}");
    }
    for href in ["https://h/", "about:blank", "x:y", "http://h:x/", "https://", "//h/b/"] {
        assert_eq!(page.base(href), None, "{href}");
    }
}

/// No bytes make it panic, and what it gives is the same when it is parsed again.
#[test]
fn random_addresses() {
    const PIECES: &[&str] = &[
        "file:", "http:", "data:", "https:", "//", "/", "\\", "..", ".", "%2e", "%", "%41", ":", "@", "?", "#", "h", "localhost", "1.2.3.4",
        "0x", "80", " ", "\t", "\n", "\u{1}", "\u{e9}", "\u{1f600}", "[", "]", "|", ",", ";base64", "'", "\"",
    ];
    let bases = ["file:///a/b", "http://h:81/a/b?q", "data:,a"].map(|text| Url::parse(text, None).unwrap());
    let mut seed = 1u32;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % n
    };
    let mut found = 0;
    for round in 0..20_000 {
        let text = if round % 2 == 0 {
            (0..next(9)).map(|_| PIECES[next(PIECES.len())]).collect::<String>()
        } else {
            let bytes: Vec<u8> = (0..next(9)).map(|_| next(256) as u8).collect();
            format!("{}{}", PIECES[next(4)], String::from_utf8_lossy(&bytes))
        };
        for base in [None, Some(&bases[next(3)])] {
            let Some(url) = Url::parse(&text, base) else { continue };
            found += 1;
            assert_eq!(Url::parse(&url.to_string(), None), Some(url.clone()), "{text:?}");
            if let Some(path) = url.to_path() {
                assert!(path.is_absolute(), "{text:?}");
            }
            if let Url::Data(rest) = &url {
                decode_data(rest);
            }
        }
    }
    assert!(found > 10_000, "{found}");
}
