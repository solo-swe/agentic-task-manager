//! The server's ports on localhost: which one it listens on, asked of the system.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use crate::with_ipv6;

/// Something accepts connections on `127.0.0.1:port` or `[::1]:port` (`localhost` may resolve to either). Both asked
/// at once: on a free port each can take the whole timeout (Windows tries again before giving up: ATM-482).
pub fn port_in_use(port: u16) -> bool {
    let addresses = [
        SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
    ];
    let ask = |a: &SocketAddr| TcpStream::connect_timeout(a, Duration::from_millis(500)).is_ok();
    std::thread::scope(|scope| {
        let asks: Vec<_> = addresses
            .iter()
            .map(|a| scope.spawn(move || ask(a)))
            .collect();
        asks.into_iter().any(|asked| asked.join().unwrap_or(false))
    })
}

/// The first free port of the `tries` from `first`: listening on `127.0.0.1` and, where there is IPv6, on `[::1]` too
/// ([`crate::with_ipv6`] decides).
pub fn listen(first: u16, tries: u16) -> Option<(TcpListener, Option<TcpListener>)> {
    (first..first.saturating_add(tries)).find_map(|candidate| {
        let v4 =
            (!port_in_use(candidate)).then(|| TcpListener::bind((Ipv4Addr::LOCALHOST, candidate)));
        with_ipv6(
            v4?.ok()?,
            TcpListener::bind((Ipv6Addr::LOCALHOST, candidate)),
        )
    })
}
