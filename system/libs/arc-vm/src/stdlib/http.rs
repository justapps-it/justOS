//! `import http`: HTTP and HTTPS requests (blocking).
//!
//! Network failures are `Err(message)`; any HTTP response, including 404 or
//! 500, is `Ok({status, body, headers})`.

use super::text;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::value::Value;
use crate::vm::Vm;

pub(super) fn call(vm: &mut Vm, name: &str, args: &[Value]) -> Result<Value, String> {
    let (method, url, body, headers) = match name {
        "http.get" => ("GET".to_owned(), &args[0], None, args.get(1)),
        "http.post" => ("POST".to_owned(), &args[0], args.get(1), args.get(2)),
        "http.request" => (text(&args[0], name)?.to_uppercase(), &args[1], args.get(2), args.get(3)),
        _ => return Err(format!("builtin `{name}` is not implemented by this runtime")),
    };
    let url = text(url, name)?;
    let mut header_list = Vec::new();
    match headers {
        None | Some(Value::Nil) => {}
        Some(Value::Map(m)) => {
            for (k, v) in m.borrow().iter() {
                header_list.push((k.to_value().to_string(), v.to_string()));
            }
        }
        Some(other) => return Err(format!("`{name}`: headers must be a map, found {}", other.type_name())),
    }
    let body = match body {
        None | Some(Value::Nil) => None,
        Some(Value::Str(s)) => Some(s.to_string()),
        // Maps, lists and structs are sent as JSON.
        Some(v @ (Value::Map(_) | Value::List(_) | Value::Struct(_))) => {
            if !header_list.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                header_list.push(("Content-Type".into(), "application/json".into()));
            }
            Some(super::json::stringify(v, None)?)
        }
        Some(other) => Some(other.to_string()),
    };
    Ok(match vm.system.http(&method, url, body.as_deref(), &header_list) {
        Ok((status, body, headers)) => {
            let headers = headers.into_iter().map(|(k, v)| (crate::value::MapKey::Str(k.into()), Value::str(&v))).collect();
            vm.ok(super::record([("status", Value::Int(status)), ("body", Value::str(&body)), ("headers", Value::map(headers))]))
        }
        Err(e) => vm.err(e),
    })
}

#[cfg(feature = "std")]
use crate::system::Response;

/// The request through `ureq` ([`StdSystem`](crate::system::StdSystem)).
#[cfg(feature = "net")]
pub(crate) fn send(method: &str, url: &str, body: Option<&str>, headers: &[(String, String)]) -> Result<Response, String> {
    use std::io::Read;
    use std::time::Duration;
    /// Larger responses are an error rather than exhausting memory.
    const MAX_BODY: u64 = 64 << 20;
    let mut agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("ArcScript/", env!("CARGO_PKG_VERSION")));
    if let Some(proxy) = proxy_for(url, |name| std::env::var(name).ok()) {
        agent = agent.proxy(ureq::Proxy::new(&proxy).map_err(|e| format!("proxy {proxy}: {e}"))?);
    }
    let agent = agent.build();
    let mut request = agent.request(method, url);
    for (k, v) in headers {
        request = request.set(k, v);
    }
    let result = match body {
        Some(b) => request.send_string(b),
        None => request.call(),
    };
    let response = match result {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => return Err(t.to_string()),
    };
    let status = i64::from(response.status());
    let headers =
        response.headers_names().into_iter().filter_map(|n| response.header(&n).map(|v| (n.to_ascii_lowercase(), v.to_owned()))).collect();
    let mut bytes = Vec::new();
    response.into_reader().take(MAX_BODY + 1).read_to_end(&mut bytes).map_err(|e| format!("{url}: {e}"))?;
    if bytes.len() as u64 > MAX_BODY {
        return Err(format!("{url}: response larger than 64 MB"));
    }
    Ok((status, String::from_utf8_lossy(&bytes).into_owned(), headers))
}

#[cfg(all(feature = "std", not(feature = "net")))]
pub(crate) fn send(_method: &str, _url: &str, _body: Option<&str>, _headers: &[(String, String)]) -> Result<Response, String> {
    Err("this runtime was built without network support".into())
}

/// The proxy for `url` from `HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY`
/// (either case), unless `NO_PROXY` or a loopback host excludes it.
#[cfg(feature = "std")]
#[cfg_attr(not(feature = "net"), allow(dead_code))]
fn proxy_for(url: &str, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let var = |names: &[&str]| names.iter().filter_map(|n| env(n)).find(|v| !v.trim().is_empty());
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host_port.split(':').next().unwrap_or(""),
    }
    .to_ascii_lowercase();
    let ip = host.parse::<std::net::IpAddr>().ok();
    if host == "localhost" || ip.is_some_and(|ip| ip.is_loopback()) {
        return None;
    }
    let no_proxy = var(&["NO_PROXY", "no_proxy"]).unwrap_or_default();
    for entry in no_proxy.split(',').map(|e| e.trim().to_ascii_lowercase()).filter(|e| !e.is_empty()) {
        if entry == "*" {
            return None;
        }
        if let (Some((net, bits)), Some(std::net::IpAddr::V4(ip))) = (entry.split_once('/'), ip) {
            if let (Ok(net), Ok(bits @ 0..=32)) = (net.parse::<std::net::Ipv4Addr>(), bits.parse::<u32>()) {
                let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
                if u32::from(ip) & mask == u32::from(net) & mask {
                    return None;
                }
            }
            continue;
        }
        let domain = entry.trim_start_matches("*.").trim_start_matches('.');
        if host == domain || host.ends_with(&format!(".{domain}")) {
            return None;
        }
    }
    match scheme.to_ascii_lowercase().as_str() {
        "https" => var(&["HTTPS_PROXY", "https_proxy"]),
        _ => var(&["HTTP_PROXY", "http_proxy"]),
    }
    .or_else(|| var(&["ALL_PROXY", "all_proxy"]))
}

#[cfg(test)]
mod tests {
    use super::proxy_for;

    #[test]
    fn proxy_selection() {
        let env = |no_proxy: &'static str| {
            move |name: &str| match name {
                "HTTPS_PROXY" => Some("http://proxy:8080".to_owned()),
                "NO_PROXY" => Some(no_proxy.to_owned()),
                _ => None,
            }
        };
        let none = env("");
        assert_eq!(proxy_for("https://example.com/x", none).as_deref(), Some("http://proxy:8080"));
        assert_eq!(proxy_for("http://example.com/x", none), None);
        assert_eq!(proxy_for("https://localhost:3000/", none), None);
        assert_eq!(proxy_for("https://127.0.0.1:1/", none), None);
        assert_eq!(proxy_for("https://[::1]:80/", none), None);
        let some = env("internal.org, .corp.net,10.0.0.0/8");
        assert_eq!(proxy_for("https://api.internal.org/", some), None);
        assert_eq!(proxy_for("https://user:pw@x.corp.net:443/", some), None);
        assert_eq!(proxy_for("https://10.1.2.3/", some), None);
        assert_eq!(proxy_for("https://11.1.2.3/", some).as_deref(), Some("http://proxy:8080"));
        assert_eq!(proxy_for("https://notinternal.org/", some).as_deref(), Some("http://proxy:8080"));
        assert_eq!(proxy_for("https://anything/", env("*")), None);
    }
}
