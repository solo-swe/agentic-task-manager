//! Asking the server on a local port who it is: the request sent, the answer read, both atm-common's
//! (`dashboard::whoami_request`, `dashboard::identity_answered`).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use atm_common::ServerIdentity;
use atm_common::dashboard::{identity_answered, whoami_request};

/// The atm server on `port` who it is: none if nothing, or not an atm server, answers in `timeout`. On `127.0.0.1`
/// only: an atm server always listens there (its `[::1]` listener only keeps that address from anyone else), and each
/// address tried costs the whole timeout on a port nothing listens on where connecting to it isn't refused at once
/// (Windows tries again for about two seconds: ATM-482). At most a MiB of answer is read.
pub fn ask(port: u16, timeout: Duration) -> Option<ServerIdentity> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    stream.write_all(whoami_request(port).as_bytes()).ok()?;
    let mut response = Vec::new();
    stream.take(1 << 20).read_to_end(&mut response).ok()?;
    identity_answered(response, port)
}
