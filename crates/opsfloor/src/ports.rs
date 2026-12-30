//! Takes the port on this computer's own addresses.
//!
//! A browser can try `127.0.0.1` or `::1` for our name, and gives the secret to whoever answers. So the program MUST have both, unless
//! this computer has no `::1`.

use std::{
    io::{self, ErrorKind},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use opsfloor_guard::HOST;
use tokio::net::TcpListener;

/// What a system says that knows no IPv6 at all. Rust has no name for it.
const NO_SUCH_FAMILY: i32 = if cfg!(windows) {
    10047
} else if cfg!(target_os = "macos") {
    47
} else {
    97
};

/// Why the program cannot have the port.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NoPort {
    /// The guard tells whom it refuses to start `OpsFloor` again, and that leads here when it still runs.
    #[error(
        "The port {port} is taken on {address}. OpsFloor may run already: Stop it with Ctrl+C in its window, and start it again. While \
         it runs, its page is at http://{HOST}:{port}/. If it does not run, another program has the port"
    )]
    Taken { address: IpAddr, port: u16 },
    #[error("The system does not let OpsFloor listen on {address} at the port {port}")]
    Refused {
        address: IpAddr,
        port: u16,
        source: io::Error,
    },
}

/// Listens on every address that a browser can try for our name.
pub(crate) async fn take(port: u16) -> Result<Vec<TcpListener>, NoPort> {
    let (old, new) = (Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into());
    let mut listeners = vec![
        TcpListener::bind((old, port))
            .await
            .map_err(|why| no_port(old, port, why))?,
    ];
    match TcpListener::bind((new, port)).await {
        Ok(listener) => listeners.push(listener),
        Err(why) => {
            let at_any_port = TcpListener::bind((new, 0)).await.map(drop);
            if !lacks_the_address(&why, at_any_port) {
                return Err(no_port(new, port, why));
            }
            tracing::info!("This computer has no ::1, so OpsFloor listens on 127.0.0.1 alone");
        }
    }
    Ok(listeners)
}

fn no_port(address: IpAddr, port: u16, source: io::Error) -> NoPort {
    if source.kind() == ErrorKind::AddrInUse {
        NoPort::Taken { address, port }
    } else {
        NoPort::Refused {
            address,
            port,
            source,
        }
    }
}

/// Whether the computer lacks the address, going by what the system said at our port and then at any free one. Only then is it safe to go
/// on without it: after every other failure, somebody else may listen there.
fn lacks_the_address(at_our_port: &io::Error, at_any_port: io::Result<()>) -> bool {
    let says_so = |why: &io::Error| {
        why.kind() == ErrorKind::AddrNotAvailable || why.raw_os_error() == Some(NO_SUCH_FAMILY)
    };
    at_our_port.kind() != ErrorKind::AddrInUse && at_any_port.is_err_and(|why| says_so(&why))
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};

    use tokio::net::TcpListener;

    use super::{NO_SUCH_FAMILY, NoPort, lacks_the_address, take};

    fn error(kind: ErrorKind) -> io::Error {
        kind.into()
    }

    #[test]
    fn a_computer_without_the_address_says_so_at_every_port() {
        let missing = || error(ErrorKind::AddrNotAvailable);
        assert!(lacks_the_address(&missing(), Err(missing())));
        let no_family = || io::Error::from_raw_os_error(NO_SUCH_FAMILY);
        assert!(lacks_the_address(&no_family(), Err(no_family())));
    }

    #[test]
    fn every_other_failure_is_a_reason_to_stop() {
        let missing = || error(ErrorKind::AddrNotAvailable);
        // Somebody has our port, whatever the system says about the others.
        assert!(!lacks_the_address(
            &error(ErrorKind::AddrInUse),
            Err(missing())
        ));
        // The address is there, and only our port is refused.
        for why in [ErrorKind::PermissionDenied, ErrorKind::AddrNotAvailable] {
            assert!(!lacks_the_address(&error(why), Ok(())));
        }
        // Nothing is known about the address, such as when the program may open no more files.
        for why in [ErrorKind::PermissionDenied, ErrorKind::Other] {
            assert!(!lacks_the_address(&error(why), Err(error(why))));
        }
    }

    #[tokio::test]
    async fn it_does_not_start_when_somebody_has_one_of_the_addresses() {
        for address in ["127.0.0.1:0", "[::1]:0"] {
            // A computer that runs this test may lack ::1, and then there is nothing to try.
            let Ok(other) = TcpListener::bind(address).await else {
                continue;
            };
            let port = other.local_addr().unwrap().port();
            let why = take(port).await.unwrap_err();
            assert!(matches!(why, NoPort::Taken { .. }), "{why}");
            assert!(why.to_string().contains("Stop it with Ctrl+C"), "{why}");
        }
    }
}
