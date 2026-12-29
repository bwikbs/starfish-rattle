use super::*;
use std::net::{Ipv4Addr, TcpListener};
use std::thread;

/// A server on a port of `address`, which calls `answer` with each connection and what came before the empty line. It ends with
/// the process, and waits for nothing longer than a minute.
fn serve_at(address: &str, answer: impl Fn(&mut TcpStream, String) + Send + 'static) -> u16 {
    let listener = TcpListener::bind((address, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            stream.set_read_timeout(Some(MINUTE)).unwrap();
            stream.set_write_timeout(Some(MINUTE)).unwrap();
            let (mut request, mut byte) = (Vec::new(), [0]);
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                request.push(byte[0]);
            }
            answer(&mut stream, String::from_utf8_lossy(&request).into_owned());
        }
    });
    port
}

/// The same bytes for each request.
fn serve(response: Vec<u8>) -> u16 {
    serve_at("127.0.0.1", move |stream, _| {
        let _ = stream.write_all(&response);
    })
}

fn ok(kind: &str, body: &[u8]) -> Vec<u8> {
    [format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes(), body].concat()
}

const MINUTE: Duration = Duration::from_secs(60);

/// Long, so that a busy computer does not fail a test which is not about time.
fn limits() -> Limits {
    Limits { body: 1 << 20, until: Instant::now() + MINUTE, public_only: false }
}

fn get_from(port: u16, limits: &Limits) -> Result<Response, String> {
    get("127.0.0.1", port, "/x", limits).map(|(response, _)| response).map_err(|failed| failed.message)
}

// From starfish-rs crates/net/src/http.rs @ a905b2d. The redirects are followed in starfish_engine.

#[test]
fn get_200_text_css_captures_bytes_and_content_type() {
    let response = get_from(serve(ok("text/css; charset=utf-8", b"p{color:red}")), &limits()).unwrap();
    assert_eq!(response.body, b"p{color:red}");
    assert_eq!(response.content_type.as_deref(), Some("text/css; charset=utf-8"));
}

#[test]
fn get_binary_body_round_trips() {
    let bytes = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0xFF, 0xFE, 0x00];
    let response = get_from(serve(ok("image/png", &bytes)), &limits()).unwrap();
    assert_eq!(response.body, bytes);
    assert_eq!(response.content_type.as_deref(), Some("image/png"));
}

/// `status_404_is_http_error` and `status_500_is_http_error` there. Here the caller decides.
#[test]
fn an_error_of_the_server_is_a_response() {
    for status in [404, 500] {
        let port = serve(format!("HTTP/1.1 {status} x\r\nContent-Length: 4\r\n\r\nnope").into_bytes());
        assert_eq!(get_from(port, &limits()).map(|r| (r.status, r.body)), Ok((status, b"nope".to_vec())));
    }
}

#[test]
fn body_over_cap_is_network_error_no_oom() {
    let port = serve(ok("application/octet-stream", &[b'x'; 4096]));
    assert_eq!(get_from(port, &Limits { body: 4095, ..limits() }), Err("it is too large".to_string()));
    assert_eq!(get_from(port, &Limits { body: 4096, ..limits() }).unwrap().body.len(), 4096);
}

#[test]
fn timeout_is_timeout_error() {
    // It takes the request and says nothing until the other side goes away.
    let port = serve_at("127.0.0.1", |stream, _| {
        let _ = stream.read(&mut [0]);
    });
    let start = Instant::now();
    let limits = Limits { until: start + Duration::from_millis(100), ..limits() };
    assert_eq!(get_from(port, &limits), Err("the server took too long".to_string()));
    assert!((Duration::from_millis(100)..MINUTE / 2).contains(&start.elapsed()));
}

#[test]
fn connection_refused_is_network_error_no_panic() {
    // Nothing listens on it anymore.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert!(get_from(port, &limits()).is_err());
}

// Not from there.

#[test]
fn a_server_that_trickles_is_cut_off() {
    for head in ["", "HTTP/1.1 200 OK\r\nContent-Length: 999999\r\n\r\n", "HTTP/1.1 200 OK\r\n\r\n", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"] {
        let port = serve_at("127.0.0.1", move |stream, _| {
            let _ = stream.write_all(head.as_bytes());
            // Each read of the client gets something long before its time is over.
            for _ in 0..6000 {
                if stream.write_all(b"1").is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        });
        let start = Instant::now();
        let limits = Limits { until: start + Duration::from_millis(200), ..limits() };
        let expected = if head.contains("chunked") { ["its headers are too long", "the server took too long"] } else { ["the server took too long"; 2] };
        let result = get_from(port, &limits).unwrap_err();
        assert!(expected.contains(&result.as_str()), "{head:?}: {result}");
        assert!(start.elapsed() < MINUTE / 2, "{head:?}");
    }
}

#[test]
fn a_server_that_does_not_read_is_cut_off() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let start = Instant::now();
    let mut stream = Timed { stream: TcpStream::connect(listener.local_addr().unwrap()).unwrap(), until: start + Duration::from_millis(200) };
    let block = vec![0; 1 << 20];
    // The system takes some MB for a connection that nobody reads, and then no more.
    let result = (0..1000).try_for_each(|_| stream.write_all(&block));
    assert_eq!(result.map_err(message), Err("the server took too long".to_string()));
    assert!(start.elapsed() < MINUTE / 2);
}

#[test]
fn a_server_that_goes_away_is_an_error() {
    // The request does not fit into what the system holds, so it is written after the server has gone, too.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || drop(listener.accept()));
    let target = format!("/{}", "x".repeat(32 << 20));
    assert!(get("127.0.0.1", port, &target, &limits()).is_err());
    assert!(get_from(serve(Vec::new()), &limits()).is_err());
}

/// These are refused before anything is looked up or connected to.
#[test]
fn what_is_not_asked_for() {
    let port = serve(ok("text/css", b""));
    for (host, target) in [("127.0.0.1", "/a b"), ("127.0.0.1", "/a\r\nX: y"), ("127.0.0.1", "/\u{E9}"), ("127.0.0.1", "/\x7F"), ("127.0.0.1", ""), ("127.0.0.1\r\nX: y", "/"), ("127.0.0.1 ", "/"), ("", "/")] {
        let message = get(host, port, target, &limits()).unwrap_err().message;
        assert_eq!(message, "the address has a character that cannot be sent", "{host:?} {target:?}");
    }
    assert!(get("127.0.0.1", port, "/!~", &limits()).is_ok());
    for port in [0, 1, 22, 25, 6000, 6667, 10080] {
        assert_eq!(get_from(port, &limits()), Err(format!("port {port} is for something else than web pages")));
    }
    assert!(BAD_PORTS.is_sorted() && !BAD_PORTS.contains(&80) && !BAD_PORTS.contains(&8080));
    // `h` is no name that is looked up here, as there is no time left.
    let late = Limits { until: Instant::now(), ..limits() };
    assert_eq!(get("h", 80, "/", &late).unwrap_err().message, "the server took too long");
}

#[test]
fn the_request_says_nothing_about_the_user() {
    let port = serve_at("127.0.0.1", |stream, request| {
        let _ = stream.write_all(&ok("text/plain", request.as_bytes()));
    });
    let (response, address) = get("127.0.0.1", port, "/a?b=%20", &limits()).unwrap();
    assert_eq!(address, IpAddr::V4(Ipv4Addr::LOCALHOST));
    let expected = format!(
        "GET /a?b=%20 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: starfish\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
    );
    assert_eq!(String::from_utf8(response.body).unwrap(), expected);
    assert!(request("h", 80, "/").contains("\r\nHost: h\r\n"));
}

#[test]
fn a_page_from_the_internet_reaches_nothing_here() {
    let port = serve(ok("text/css", b"a{}"));
    for host in ["127.0.0.1", "localhost"] {
        assert!(get(host, port, "/", &limits()).is_ok(), "{host}");
        let message = get(host, port, "/", &Limits { public_only: true, ..limits() }).unwrap_err().message;
        assert_eq!(message, format!("{host} is no address that this page may reach"));
    }
}

/// A name can have a public and a private address, in any order.
#[test]
fn only_public_addresses_of_a_name_are_left() {
    let of = |list: &[&str]| list.iter().map(|a| SocketAddr::new(a.parse().unwrap(), 80)).collect::<Vec<SocketAddr>>();
    let mixed = of(&["127.0.0.1", "8.8.8.8", "::1", "2001:4860:4860::8888", "10.0.0.1"]);
    assert_eq!(allowed(mixed.clone(), true), of(&["8.8.8.8", "2001:4860:4860::8888"]));
    assert_eq!(allowed(mixed.clone(), false), mixed);
    assert!(allowed(of(&["192.168.0.1", "fe80::1"]), true).is_empty());
}

#[test]
fn which_addresses_are_public() {
    // The first and the last of each range, and those beside them.
    for (inside, outside) in [
        (["0.0.0.0", "0.255.255.255"], ["1.0.0.0", "1.0.0.0"]),
        (["10.0.0.0", "10.255.255.255"], ["9.255.255.255", "11.0.0.0"]),
        (["100.64.0.0", "100.127.255.255"], ["100.63.255.255", "100.128.0.0"]),
        (["127.0.0.0", "127.255.255.255"], ["126.255.255.255", "128.0.0.0"]),
        (["169.254.0.0", "169.254.255.255"], ["169.253.255.255", "169.255.0.0"]),
        (["172.16.0.0", "172.31.255.255"], ["172.15.255.255", "172.32.0.0"]),
        (["192.0.0.0", "192.0.0.255"], ["191.255.255.255", "192.0.1.0"]),
        (["192.168.0.0", "192.168.255.255"], ["192.167.255.255", "192.169.0.0"]),
        (["198.18.0.0", "198.19.255.255"], ["198.17.255.255", "198.20.0.0"]),
        (["224.0.0.0", "255.255.255.255"], ["223.255.255.255", "223.255.255.255"]),
        (["::", "1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"], ["2000::", "2000::"]),
        (["4000::", "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"], ["3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", "2606::1"]),
        (["::1", "::ffff:8.8.8.8"], ["8.8.8.8", "2001:4860:4860::8888"]),
        (["192.0.2.0", "192.0.2.255"], ["192.0.1.255", "192.0.3.0"]),
        (["198.51.100.0", "198.51.100.255"], ["198.51.99.255", "198.51.101.0"]),
        (["203.0.113.0", "203.0.113.255"], ["203.0.112.255", "203.0.114.0"]),
        (["192.88.99.0", "192.88.99.255"], ["192.88.98.255", "192.88.100.0"]),
        (["2001::", "2001:1ff:ffff:ffff:ffff:ffff:ffff:ffff"], ["2000:ffff:ffff:ffff:ffff:ffff:ffff:ffff", "2001:200::"]),
        (["2001:db8::", "2001:db8:ffff:ffff:ffff:ffff:ffff:ffff"], ["2001:db7:ffff:ffff:ffff:ffff:ffff:ffff", "2001:db9::"]),
        (["2002::", "2002:ffff:ffff:ffff:ffff:ffff:ffff:ffff"], ["2001:ffff:ffff:ffff:ffff:ffff:ffff:ffff", "2003::"]),
        (["3fff::", "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff"], ["3ffe:ffff:ffff:ffff:ffff:ffff:ffff:ffff", "3fff:1000::"]),
        // This computer, by 6to4.
        (["2002:7f00:1::", "2002:7f00:1::1"], ["1.1.1.1", "2606:4700::1111"]),
        (["fe80::1", "fc00::1"], ["93.184.216.34", "2a00::1"]),
    ] {
        for address in inside {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
        for address in outside {
            assert!(is_public(address.parse().unwrap()), "{address}");
        }
    }
}

#[test]
fn addresses_are_tried_in_their_order() {
    let addresses: Vec<SocketAddr> = (1..=4).map(|i| SocketAddr::new(Ipv4Addr::new(127, 0, 0, i).into(), 80)).collect();
    let until = Instant::now() + Duration::from_secs(4000);
    let mut tried = Vec::new();
    let (third, address) = connect(&addresses, until, |address, time| {
        tried.push((*address, time.as_secs().div_ceil(100)));
        if tried.len() == 3 { Ok(3) } else { Err(ErrorKind::ConnectionRefused.into()) }
    })
    .unwrap();
    assert_eq!((third, address), (3, addresses[2]));
    // A quarter of the time, then a third and a half of what is left, which here is all.
    assert_eq!(tried, [(addresses[0], 10), (addresses[1], 14), (addresses[2], 20)]);
    let refused = connect::<()>(&addresses, until, |_, _| Err(ErrorKind::ConnectionRefused.into()));
    assert_eq!(refused.unwrap_err().kind(), ErrorKind::ConnectionRefused);
    let late = connect::<()>(&addresses, Instant::now(), |_, _| panic!("no time is left"));
    assert_eq!(late.unwrap_err().kind(), ErrorKind::TimedOut);
}

#[test]
fn servers_on_ipv6() {
    // Not every computer has it.
    if TcpListener::bind("[::1]:0").is_err() {
        return;
    }
    let port = serve_at("::1", |stream, _| {
        let _ = stream.write_all(&ok("text/css", b"a{}"));
    });
    assert_eq!(get("::1", port, "/", &limits()).unwrap().1.to_string(), "::1");
    assert!(get("::1", port, "/", &Limits { public_only: true, ..limits() }).is_err());
}
