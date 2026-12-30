// Ported from starfish-rs crates/cli/src/main.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The `starfish` command: renders an HTML page to a PNG, or prints a stage of the pipeline.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use starfish_engine::{DumpStage, FontPaths, MAX_DIMENSION, dump, encode_png, load_fonts, load_page, render};
use starfish_font::{DEFAULT_BOLD_PATH, DEFAULT_MONO_BOLD_PATH, DEFAULT_MONO_PATH, DEFAULT_REGULAR_PATH};

fn main() -> ExitCode {
    exit_code(text(std::env::args_os().skip(1).collect()).and_then(run))
}

/// `std::env::args` panics on an argument that is not UTF-8.
fn text(args: Vec<OsString>) -> Result<Vec<String>, String> {
    args.into_iter().map(|a| a.into_string().map_err(|a| format!("argument {a:?} is not UTF-8"))).collect()
}

fn exit_code(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("starfish: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "\
usage: starfish render <input.html> -o <out.png> [--width N] [FONTS]
       starfish dump <dom|style|layout|display> <input.html> [--width N] [FONTS]
fonts: [--font PATH] [--font-bold PATH] [--font-fallback PATH], the last for characters that the others lack
input: a file, or a file: or http: URL";

fn run(args: Vec<String>) -> Result<(), String> {
    let mut iter = args.into_iter();

    let stage = match iter.next().as_deref() {
        Some("render") => None,
        Some("dump") => Some(match iter.next().as_deref() {
            Some("dom") => DumpStage::Dom,
            Some("style") => DumpStage::Style,
            Some("layout") => DumpStage::Layout,
            Some("display") => DumpStage::Display,
            Some(other) => return Err(format!("unknown stage '{other}'\n{USAGE}")),
            None => return Err(format!("missing stage\n{USAGE}")),
        }),
        Some(other) => return Err(format!("unknown command '{other}'\n{USAGE}")),
        None => return Err(format!("missing command\n{USAGE}")),
    };

    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut width: u32 = 800;
    let mut font = DEFAULT_REGULAR_PATH.to_string();
    let mut font_bold: Option<String> = None;
    let mut font_fallback: Option<String> = None;

    while let Some(arg) = iter.next() {
        let mut value = || iter.next().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
        match arg.as_str() {
            "-o" | "--output" if stage.is_none() => output = Some(value()?),
            "--width" => width = parse_width(&value()?)?,
            "--font" => font = value()?,
            "--font-bold" => font_bold = Some(value()?),
            "--font-fallback" => font_fallback = Some(value()?),
            flag if flag.starts_with('-') => return Err(format!("unknown flag '{flag}'\n{USAGE}")),
            positional => {
                if input.is_some() {
                    return Err(format!("unexpected argument '{positional}'\n{USAGE}"));
                }
                input = Some(positional.to_string());
            }
        }
    }

    let input = input.ok_or_else(|| format!("missing <input.html>\n{USAGE}"))?;
    if stage.is_none() && output.is_none() {
        return Err(format!("missing -o <out.png>\n{USAGE}"));
    }

    let (html, mut loader) = load_page(&input)?;
    if let Some(status) = loader.error_status() {
        eprintln!("starfish: {input}: the server answered {status}");
    }
    if let Some(path) = &font_bold {
        // `load_fonts` does without a bold face, which is wrong for one that was asked for.
        std::fs::read(path).map_err(|e| format!("reading font {path}: {e}"))?;
    }
    let mut fonts = load_fonts(&FontPaths {
        regular: &font,
        bold: Some(font_bold.as_deref().unwrap_or(DEFAULT_BOLD_PATH)),
        mono: Some(DEFAULT_MONO_PATH),
        mono_bold: Some(DEFAULT_MONO_BOLD_PATH),
        fallback: font_fallback.as_deref(),
    })?;

    if let Some(stage) = stage {
        return print(&dump(stage, &html, None, width as f32, Some(&mut loader), &mut fonts));
    }
    let output = output.unwrap_or_default();
    let pixmap = render(&html, None, width as f32, Some(&mut loader), &mut fonts);
    std::fs::write(&output, encode_png(&pixmap)).map_err(|e| format!("writing {output}: {e}"))?;
    print(&format!("wrote {output} ({}x{})\n", pixmap.width(), pixmap.height()))
}

fn parse_width(value: &str) -> Result<u32, String> {
    match value.parse() {
        Ok(width) if (1..=MAX_DIMENSION).contains(&width) => Ok(width),
        _ => Err(format!("invalid --width '{value}': it must be a whole number from 1 to {MAX_DIMENSION}")),
    }
}

/// Not `print!`, which panics if stdout is a full disk or a closed pipe.
fn print(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout();
    out.write_all(text.as_bytes()).and_then(|()| out.flush()).map_err(|e| format!("writing stdout: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/demo.html");

    fn error(args: &[&str]) -> String {
        run(args.iter().map(|a| a.to_string()).collect()).expect_err("must fail")
    }

    #[test]
    fn arguments_must_be_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let args = |second: &[u8]| text(vec![OsString::from("dump"), OsString::from_vec(second.to_vec())]);
        assert_eq!(args("\u{e9}".as_bytes()), Ok(vec!["dump".to_string(), "\u{e9}".to_string()]));
        let message = args(b"a\xff.html").unwrap_err();
        assert!(message.starts_with("argument \"a"), "{message}");
        assert!(message.ends_with(".html\" is not UTF-8"), "{message}");
    }

    #[test]
    fn only_an_error_makes_the_command_fail() {
        // `ExitCode` has no `==`.
        let name = |code: ExitCode| format!("{code:?}");
        assert_eq!(name(exit_code(Ok(()))), name(ExitCode::SUCCESS));
        assert_eq!(name(exit_code(Err("x".to_string()))), name(ExitCode::FAILURE));
        assert_ne!(name(ExitCode::SUCCESS), name(ExitCode::FAILURE));
    }

    #[test]
    fn render_writes_a_png_as_wide_as_asked() {
        let out = std::env::temp_dir().join(format!("starfish-cli-test-{}.png", std::process::id()));
        let out = out.to_str().unwrap();
        for (args, width) in [(vec![], 800u32), (vec!["--width", "300"], 300)] {
            let args = [vec!["render", DEMO, "-o", out], args].concat();
            run(args.iter().map(|a| a.to_string()).collect()).unwrap();
            // The width is the first field of the first chunk.
            let png = std::fs::read(out).unwrap();
            std::fs::remove_file(out).unwrap();
            assert_eq!(png[16..20], width.to_be_bytes());
        }
    }

    #[test]
    fn images_are_found_from_the_folder_of_the_page() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        let (page, golden) = (format!("{root}docs/examples/e2m4/index.html"), format!("{root}tests/golden/m2/e2m4.png"));
        let out = std::env::temp_dir().join(format!("starfish-cli-test-{}-images.png", std::process::id()));
        let out = out.to_str().unwrap();
        let args = ["render", &page, "-o", out, "--width", "500"];
        run(args.iter().map(|a| a.to_string()).collect()).unwrap();
        let (png, golden) = (std::fs::read(out).unwrap(), std::fs::read(golden).unwrap());
        std::fs::remove_file(out).unwrap();
        // The page is lower without its images.
        assert_eq!(png[16..24], golden[16..24]);
    }

    /// PLAN-M3, 6: what a server sends with an error is drawn, too.
    #[test]
    fn a_page_can_come_from_a_server() {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let input = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut stream = listener.accept().unwrap().0;
            let _ = stream.read(&mut [0; 1000]);
            let _ = stream.write_all(b"HTTP/1.1 404 x\r\nContent-Length: 4\r\n\r\nnope");
        });
        let out = std::env::temp_dir().join(format!("starfish-cli-test-{}-server.png", std::process::id()));
        run(["render", &input, "-o", out.to_str().unwrap()].iter().map(|a| a.to_string()).collect()).unwrap();
        std::fs::remove_file(out).unwrap();
        // It is gone now.
        assert!(error(&["dump", "dom", &input]).starts_with(&format!("reading {input}: ")));
    }

    /// PLAN-M3, 8.6: 0x80 is one byte of windows-1252, and three of UTF-8.
    #[test]
    fn a_page_from_a_server_has_a_limit_for_its_text() {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let input = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 1000]);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3000000\r\n\r\n");
                let _ = stream.write_all(&[0x80; 3_000_000]);
            }
        });
        assert_eq!(error(&["dump", "dom", &input]), format!("reading {input}: its text is too large"));
    }

    #[test]
    fn bad_arguments_are_errors() {
        let cases: [(&[&str], &str); 10] = [
            (&[], "missing command\nusage: "),
            (&["paint"], "unknown command 'paint'\nusage: "),
            (&["dump"], "missing stage\nusage: "),
            (&["dump", "css", "a.html"], "unknown stage 'css'\nusage: "),
            (&["render", "-o", "a.png"], "missing <input.html>\nusage: "),
            (&["render", "a.html"], "missing -o <out.png>\nusage: "),
            (&["render", "a.html", "-o"], "-o needs a value\nusage: "),
            (&["render", "a.html", "b.html"], "unexpected argument 'b.html'\nusage: "),
            (&["render", "a.html", "--height", "3"], "unknown flag '--height'\nusage: "),
            (&["dump", "dom", "a.html", "-o", "x"], "unknown flag '-o'\nusage: "),
        ];
        for (args, start) in cases {
            let message = error(args);
            assert!(message.starts_with(start), "{args:?}: {message}");
        }
    }

    #[test]
    fn a_width_is_a_whole_number_in_range() {
        assert_eq!(parse_width("1"), Ok(1));
        assert_eq!(parse_width("20000"), Ok(20_000));
        for bad in ["0", "-1", "NaN", "inf", "20001", "99999999999999999999", "80.5", "1e3", ""] {
            let message = parse_width(bad).unwrap_err();
            assert!(message.starts_with(&format!("invalid --width '{bad}'")), "{message}");
        }
    }

    #[test]
    fn unusable_files_are_errors() {
        let folder = env!("CARGO_MANIFEST_DIR");
        for input in ["/nonexistent.html", folder] {
            let message = error(&["dump", "dom", input]);
            assert!(message.starts_with(&format!("reading {input}: ")), "{message}");
        }
        for flag in ["--font", "--font-bold", "--font-fallback"] {
            for path in ["/nonexistent.ttf", folder] {
                let message = error(&["dump", "dom", DEMO, flag, path]);
                assert!(message.starts_with(&format!("reading font {path}: ")), "{message}");
            }
            assert!(error(&["dump", "dom", DEMO, flag, DEMO]).starts_with("unusable font "));
        }
        let message = error(&["render", DEMO, "-o", "/nonexistent/out.png"]);
        assert!(message.starts_with("writing /nonexistent/out.png: "), "{message}");
    }
}
