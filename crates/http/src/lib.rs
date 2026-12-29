// Ported from starfish-rs crates/net/src/http.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! `GET` over plain HTTP/1.1, one connection for each. No redirect is followed here.

mod response;

use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

pub use response::{Response, read_response};
use response::message;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// How long the body can be, in bytes.
    pub body: u64,
    /// When all has to be there. Only the lookup of a name can take longer, as nothing can stop it.
    pub until: Instant,
    /// Whether nothing on this computer or in a private network may be reached.
    pub public_only: bool,
}

/// The "bad ports" of the Fetch Standard, where other protocols are.
const BAD_PORTS: [u16; 83] = [
    0, 1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102, 103, 104, 109, 110, 111,
    113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465, 512, 513, 514, 515, 526, 530, 531, 532, 540, 548,
    554, 556, 563, 587, 601, 636, 989, 990, 993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665,
    6666, 6667, 6668, 6669, 6679, 6697, 10080,
];

/// One request, without following redirects, and the address that answered it. The error is a message for people.
pub fn get(host: &str, port: u16, target: &str, limits: &Limits) -> Result<(Response, IpAddr), String> {
    // Else a line break could add a header.
    if ![host, target].iter().all(|text| !text.is_empty() && text.bytes().all(|b| matches!(b, b'!'..=b'~'))) {
        return Err("the address has a character that cannot be sent".to_string());
    }
    if BAD_PORTS.contains(&port) {
        return Err(format!("port {port} is for something else than web pages"));
    }
    time_left(limits.until).map_err(message)?;
    let found: Vec<SocketAddr> = (host, port).to_socket_addrs().map_err(|e| format!("looking up {host}: {e}"))?.collect();
    let addresses = allowed(found, limits.public_only);
    if addresses.is_empty() {
        return Err(format!("{host} is no address that this page may reach"));
    }
    // It connects to what was checked. Another lookup could have another answer.
    let (stream, address) = connect(&addresses, limits.until, |address, time| TcpStream::connect_timeout(address, time)).map_err(message)?;
    let mut stream = Timed { stream, until: limits.until };
    stream.write_all(request(host, port, target).as_bytes()).map_err(message)?;
    Ok((read_response(&mut stream, limits.body)?, address.ip()))
}

fn allowed(mut addresses: Vec<SocketAddr>, public_only: bool) -> Vec<SocketAddr> {
    addresses.retain(|address| !public_only || is_public(address.ip()));
    addresses
}

/// Whether an address is one of the internet, and not of this computer or a network around it.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            // This computer, private ones, that of the link, those behind a provider, and from 224 on groups and unused ones.
            [0 | 10 | 127 | 224.., ..] | [100, 64..=127, ..] | [169, 254, ..] | [172, 16..=31, ..] | [192, 168, ..]
                // For protocols between two networks, and to measure them.
                | [192, 0, 0, _] | [198, 18 | 19, ..]
                // For examples, and the relays of 6to4.
                | [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _] | [192, 88, 99, _]
        ),
        // 2000::/3, without what is for protocols, such as Teredo, for examples, or 6to4. So none has an IPv4 address within.
        IpAddr::V6(v6) => {
            matches!(v6.segments(), [0x2000..=0x3FFF, ..])
                && !matches!(v6.segments(), [0x2001, 0..=0x1FF | 0xDB8, ..] | [0x2002, ..] | [0x3FFF, 0..=0xFFF, ..])
        }
    }
}

/// The first of `addresses`, which are not none, that `open` can connect to. Each has its share of the time that is left, so that
/// one without an answer leaves some for the others.
fn connect<T>(
    addresses: &[SocketAddr],
    until: Instant,
    mut open: impl FnMut(&SocketAddr, Duration) -> io::Result<T>,
) -> io::Result<(T, SocketAddr)> {
    let mut failed = io::Error::from(ErrorKind::AddrNotAvailable);
    for (i, address) in addresses.iter().enumerate() {
        match open(address, time_left(until)? / (addresses.len() - i) as u32) {
            Ok(stream) => return Ok((stream, *address)),
            Err(e) => failed = e,
        }
    }
    Err(failed)
}

fn request(host: &str, port: u16, target: &str) -> String {
    let port = if port == 80 { String::new() } else { format!(":{port}") };
    format!(
        "GET {target} HTTP/1.1\r\nHost: {host}{port}\r\nUser-Agent: starfish\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
    )
}

/// An error if `until` is over. Sockets take no time of zero.
fn time_left(until: Instant) -> io::Result<Duration> {
    until.checked_duration_since(Instant::now()).ok_or(ErrorKind::TimedOut.into())
}

/// A connection that fails when its time is over, however often a little comes. A timeout of the socket is only for one read.
struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(time_left(self.until)?))?;
        self.stream.read(buffer)
    }
}

impl Write for Timed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(time_left(self.until)?))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
mod tests;
