//! A server's address as a person types it.

use std::net::{Ipv4Addr, Ipv6Addr};

/// Where a group's server is. `name` is the host, with the port when it is
/// not the usual one, and goes in every signed message, so that a message for
/// one server is worth nothing to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    pub url: String,
    pub name: String,
}

impl ServerAddress {
    /// The address in `text`, or None if it is not one. HTTPS always, except
    /// to this same computer, for trying a server out.
    pub fn parse(text: &str) -> Option<ServerAddress> {
        let typed = text.trim().trim_end_matches('/');
        let (scheme, rest) = typed.split_once("://").unwrap_or(("https", typed));
        let scheme = scheme.to_ascii_lowercase();
        // An IPv6 address has colons of its own, inside brackets.
        let port_at = rest.rfind(']').map_or(0, |end| end + 1);
        let (host, port) = match rest[port_at..].rfind(':') {
            Some(colon) => rest.split_at(port_at + colon),
            None => (rest, ""),
        };
        let host = host.to_ascii_lowercase();
        if !is_host(&host) {
            return None;
        }
        let port: Option<u16> = match port.trim_start_matches(':') {
            "" => None,
            digits if digits.bytes().all(|b| b.is_ascii_digit()) => Some(digits.parse().ok()?),
            _ => return None,
        };
        let usual = match scheme.as_str() {
            "https" => 443,
            "http" if host == "localhost" || host == "127.0.0.1" => 80,
            _ => return None,
        };
        let name = match port {
            Some(port) if port != usual => format!("{host}:{port}"),
            _ => host,
        };
        Some(ServerAddress {
            url: format!("{scheme}://{name}"),
            name,
        })
    }
}

/// A host name or an IP address. A name is labels of letters, digits and inner
/// hyphens. Anything else in a URL, such as a path or a user, has a
/// character that is none of these.
fn is_host(host: &str) -> bool {
    let in_brackets = host.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
    if host.parse::<Ipv4Addr>().is_ok()
        || in_brackets.is_some_and(|it| it.parse::<Ipv6Addr>().is_ok())
    {
        return true;
    }
    let label = |label: &str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    // The last label starts with a letter, or it would be a broken IP address.
    let last = host.rsplit('.').next().unwrap_or_default();
    host.split('.').all(label) && last.starts_with(|c: char| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_type_becomes_one_address() {
        for typed in [
            "quitting.group.com",
            " https://Quitting.Group.com/ ",
            "https://quitting.group.com:443",
        ] {
            let address = ServerAddress::parse(typed).expect(typed);
            assert_eq!(address.url, "https://quitting.group.com");
            assert_eq!(address.name, "quitting.group.com");
        }
        let port = ServerAddress::parse("quitting.group.com:8443").unwrap();
        assert_eq!(port.name, "quitting.group.com:8443");
        let ipv6 = ServerAddress::parse("https://[2001:DB8::1]:8443").unwrap();
        assert_eq!(ipv6.name, "[2001:db8::1]:8443");
        let here = ServerAddress::parse("http://localhost:8080").unwrap();
        assert_eq!(here.url, "http://localhost:8080");
    }

    #[test]
    fn anything_else_is_no_address() {
        for typed in [
            "",
            "http://quitting.group.com",
            "ftp://quitting.group.com",
            "https://quitting.group.com/path",
            "https://quitting.group.com?x=1",
            "https://user@quitting.group.com",
            "https://quitting.group.com:port",
            "https://quitting.group.com:99999",
            "two words.com",
            "-bad.com",
            "1.2.3.4.5",
            "[::1",
            "2001:db8::1",
        ] {
            assert_eq!(ServerAddress::parse(typed), None, "{typed}");
        }
    }
}
