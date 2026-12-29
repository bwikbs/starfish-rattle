//! `GET` over plain HTTP/1.1, one connection for each. No redirect is followed here.

mod response;

pub use response::{Response, read_response};
