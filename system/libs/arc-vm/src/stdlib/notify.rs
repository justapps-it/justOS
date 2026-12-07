//! `os.notify`: desktop notifications through the freedesktop
//! notification service (`org.freedesktop.Notifications` on the D-Bus
//! session bus).
//!
//! The one method call needed is small enough to speak D-Bus directly over
//! the bus socket (SASL `EXTERNAL` authentication, `Hello`, `Notify`), so
//! runtimes stay free of a D-Bus library. Notifications carry the app's
//! title as `app_name` and its app id as `app_icon` and `desktop-entry`
//! hint, so the notification center groups them per app.

#[allow(unused_imports)]
use crate::prelude::*;
/// Send a notification; returns its id.
#[cfg(target_os = "linux")]
pub(crate) fn notify(app_name: &str, app_id: &str, summary: &str, body: &str) -> Result<u32, String> {
    linux::notify(app_name, app_id, summary, body)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn notify(_app_name: &str, _app_id: &str, _summary: &str, _body: &str) -> Result<u32, String> {
    Err("notifications are only available on Linux".into())
}

/// D-Bus message encoding (little endian), independent of the transport.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod wire {
    pub const METHOD_CALL: u8 = 1;
    pub const METHOD_RETURN: u8 = 2;
    pub const ERROR: u8 = 3;

    /// A message body or header under construction.
    #[derive(Default)]
    pub struct Writer {
        pub buf: Vec<u8>,
    }

    impl Writer {
        pub fn align(&mut self, n: usize) {
            while self.buf.len() % n != 0 {
                self.buf.push(0);
            }
        }

        pub fn byte(&mut self, v: u8) {
            self.buf.push(v);
        }

        pub fn u32(&mut self, v: u32) {
            self.align(4);
            self.buf.extend_from_slice(&v.to_le_bytes());
        }

        pub fn i32(&mut self, v: i32) {
            self.u32(v as u32);
        }

        /// A string or an object path.
        pub fn str(&mut self, s: &str) {
            self.u32(s.len() as u32);
            self.buf.extend_from_slice(s.as_bytes());
            self.buf.push(0);
        }

        pub fn signature(&mut self, s: &str) {
            self.buf.push(s.len() as u8);
            self.buf.extend_from_slice(s.as_bytes());
            self.buf.push(0);
        }

        /// An array whose elements are aligned to `align`, written by `items`.
        pub fn array(&mut self, align: usize, items: impl FnOnce(&mut Writer)) {
            self.u32(0);
            let len_at = self.buf.len() - 4;
            self.align(align);
            let start = self.buf.len();
            items(self);
            let len = (self.buf.len() - start) as u32;
            self.buf[len_at..len_at + 4].copy_from_slice(&len.to_le_bytes());
        }
    }

    /// A complete method call: header, header fields and `body` (already
    /// encoded with signature `signature`).
    pub fn method_call(serial: u32, destination: &str, path: &str, interface: &str, member: &str, signature: &str, body: &[u8]) -> Vec<u8> {
        let mut w = Writer::default();
        w.buf.extend_from_slice(&[b'l', METHOD_CALL, 0, 1]);
        w.u32(body.len() as u32);
        w.u32(serial);
        w.array(8, |w| {
            let mut field = |code: u8, sig: &str, value: &str| {
                w.align(8);
                w.byte(code);
                w.signature(sig);
                if sig == "g" {
                    w.signature(value);
                } else {
                    w.str(value);
                }
            };
            field(1, "o", path);
            field(2, "s", interface);
            field(3, "s", member);
            field(6, "s", destination);
            if !signature.is_empty() {
                field(8, "g", signature);
            }
        });
        w.align(8);
        w.buf.extend_from_slice(body);
        w.buf
    }

    /// The body of `Notify(app_name, replaces_id, app_icon, summary, body,
    /// actions, hints, expire_timeout)`, signature `susssasa{sv}i`.
    pub fn notify_body(app_name: &str, app_id: &str, summary: &str, body: &str) -> Vec<u8> {
        let mut w = Writer::default();
        w.str(app_name);
        w.u32(0);
        w.str(app_id);
        w.str(summary);
        w.str(body);
        w.array(4, |_| {});
        w.array(8, |w| {
            w.align(8);
            w.str("desktop-entry");
            w.signature("s");
            w.str(app_id);
        });
        w.i32(-1);
        w.buf
    }

    /// The parts of a received message the client looks at.
    #[derive(Debug, PartialEq)]
    pub struct Message {
        pub kind: u8,
        pub reply_serial: Option<u32>,
        pub error_name: Option<String>,
        pub signature: String,
        pub body: Vec<u8>,
        pub little_endian: bool,
    }

    /// Total length of the message starting with the 16 byte `fixed` header.
    pub fn message_len(fixed: &[u8; 16]) -> Result<usize, String> {
        let le = match fixed[0] {
            b'l' => true,
            b'B' => false,
            _ => return Err("invalid D-Bus message".into()),
        };
        let read = |at: usize| {
            let b = [fixed[at], fixed[at + 1], fixed[at + 2], fixed[at + 3]];
            (if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }) as usize
        };
        let (body, fields) = (read(4), read(12));
        let len = (16 + fields).next_multiple_of(8) + body;
        if len > 1 << 27 {
            return Err("D-Bus message too large".into());
        }
        Ok(len)
    }

    struct Reader<'a> {
        data: &'a [u8],
        pos: usize,
        le: bool,
    }

    impl Reader<'_> {
        fn align(&mut self, n: usize) {
            self.pos = self.pos.next_multiple_of(n);
        }

        fn take(&mut self, n: usize) -> Result<&[u8], String> {
            let end = self.pos.checked_add(n).filter(|&e| e <= self.data.len()).ok_or("truncated D-Bus message")?;
            let out = &self.data[self.pos..end];
            self.pos = end;
            Ok(out)
        }

        fn u32(&mut self) -> Result<u32, String> {
            self.align(4);
            let b: [u8; 4] = self.take(4)?.try_into().map_err(|_| "truncated D-Bus message")?;
            Ok(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
        }

        fn str(&mut self) -> Result<String, String> {
            let len = self.u32()? as usize;
            let s = String::from_utf8_lossy(self.take(len)?).into_owned();
            self.take(1)?;
            Ok(s)
        }

        fn signature(&mut self) -> Result<String, String> {
            let len = self.take(1)?[0] as usize;
            let s = String::from_utf8_lossy(self.take(len)?).into_owned();
            self.take(1)?;
            Ok(s)
        }
    }

    pub fn parse(data: &[u8]) -> Result<Message, String> {
        let mut r = Reader { data, pos: 0, le: data.first() == Some(&b'l') };
        let kind = r.take(4)?[1];
        let body_len = r.u32()? as usize;
        r.u32()?;
        let fields_len = r.u32()? as usize;
        let fields_end = r.pos + fields_len;
        let mut msg =
            Message { kind, reply_serial: None, error_name: None, signature: String::new(), body: Vec::new(), little_endian: r.le };
        while r.pos < fields_end {
            r.align(8);
            let code = r.take(1)?[0];
            let sig = r.signature()?;
            match sig.as_str() {
                "u" => {
                    let v = r.u32()?;
                    if code == 5 {
                        msg.reply_serial = Some(v);
                    }
                }
                "s" | "o" => {
                    let v = r.str()?;
                    if code == 4 {
                        msg.error_name = Some(v);
                    }
                }
                "g" => {
                    let v = r.signature()?;
                    if code == 8 {
                        msg.signature = v;
                    }
                }
                other => return Err(format!("unexpected D-Bus header field type {other:?}")),
            }
        }
        r.pos = fields_end;
        r.align(8);
        msg.body = r.take(body_len)?.to_vec();
        Ok(msg)
    }

    impl Message {
        /// The first value of the body when it is a `u32` or a string.
        pub fn first_u32(&self) -> Option<u32> {
            self.signature.starts_with('u').then(|| Reader { data: &self.body, pos: 0, le: self.little_endian }.u32().ok()).flatten()
        }

        pub fn first_str(&self) -> Option<String> {
            self.signature.starts_with('s').then(|| Reader { data: &self.body, pos: 0, le: self.little_endian }.str().ok()).flatten()
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::wire::{self, Message};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixStream};
    use std::time::Duration;

    pub fn notify(app_name: &str, app_id: &str, summary: &str, body: &str) -> Result<u32, String> {
        let mut bus = Bus::session().map_err(|e| format!("cannot reach the notification service: {e}"))?;
        let reply = bus.call(
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "Notify",
            "susssasa{sv}i",
            &wire::notify_body(app_name, app_id, summary, body),
        )?;
        reply.first_u32().ok_or_else(|| "unexpected reply from the notification service".into())
    }

    struct Bus {
        stream: BufReader<UnixStream>,
        serial: u32,
    }

    impl Bus {
        fn session() -> Result<Bus, String> {
            let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")
                .ok()
                .filter(|a| !a.is_empty())
                .or_else(|| std::env::var("XDG_RUNTIME_DIR").ok().map(|dir| format!("unix:path={dir}/bus")));
            let address = address.ok_or("no D-Bus session bus (DBUS_SESSION_BUS_ADDRESS is not set)")?;
            let stream = address.split(';').find_map(|a| connect(a).ok()).ok_or_else(|| format!("cannot connect to {address}"))?;
            stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
            stream.set_write_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
            let mut bus = Bus { stream: BufReader::new(stream), serial: 0 };
            bus.authenticate()?;
            bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", "", &[])?;
            Ok(bus)
        }

        /// SASL `EXTERNAL`: the bus checks our uid on the socket.
        fn authenticate(&mut self) -> Result<(), String> {
            use std::os::unix::fs::MetadataExt;
            let uid = std::fs::metadata("/proc/self").map_err(|e| e.to_string())?.uid();
            let hex: String = uid.to_string().bytes().map(|b| format!("{b:02x}")).collect();
            let s = self.stream.get_mut();
            s.write_all(b"\0").and_then(|_| s.write_all(format!("AUTH EXTERNAL {hex}\r\n").as_bytes())).map_err(|e| e.to_string())?;
            let mut line = String::new();
            self.stream.read_line(&mut line).map_err(|e| e.to_string())?;
            if !line.starts_with("OK ") {
                return Err(format!("D-Bus authentication failed: {}", line.trim()));
            }
            self.stream.get_mut().write_all(b"BEGIN\r\n").map_err(|e| e.to_string())
        }

        fn call(&mut self, dest: &str, path: &str, iface: &str, member: &str, sig: &str, body: &[u8]) -> Result<Message, String> {
            self.serial += 1;
            let serial = self.serial;
            let msg = wire::method_call(serial, dest, path, iface, member, sig, body);
            self.stream.get_mut().write_all(&msg).map_err(|e| e.to_string())?;
            // Skip signals and anything else until our reply arrives.
            loop {
                let mut fixed = [0u8; 16];
                self.stream.read_exact(&mut fixed).map_err(|e| format!("no reply from D-Bus: {e}"))?;
                let mut data = vec![0u8; wire::message_len(&fixed)?];
                data[..16].copy_from_slice(&fixed);
                self.stream.read_exact(&mut data[16..]).map_err(|e| e.to_string())?;
                let reply = wire::parse(&data)?;
                if reply.reply_serial != Some(serial) {
                    continue;
                }
                return match reply.kind {
                    wire::METHOD_RETURN => Ok(reply),
                    wire::ERROR => {
                        let name = reply.error_name.clone().unwrap_or_default();
                        Err(match reply.first_str() {
                            Some(text) => format!("{text} ({name})"),
                            None => name,
                        })
                    }
                    _ => continue,
                };
            }
        }
    }

    /// Connect to one `unix:path=...` or `unix:abstract=...` address.
    fn connect(address: &str) -> Result<UnixStream, String> {
        let params = address.strip_prefix("unix:").ok_or("unsupported D-Bus transport")?;
        for param in params.split(',') {
            if let Some(path) = param.strip_prefix("path=") {
                return UnixStream::connect(unescape(path)).map_err(|e| e.to_string());
            }
            if let Some(name) = param.strip_prefix("abstract=") {
                let addr = SocketAddr::from_abstract_name(unescape(name).as_bytes()).map_err(|e| e.to_string())?;
                return UnixStream::connect_addr(&addr).map_err(|e| e.to_string());
            }
        }
        Err("unsupported D-Bus address".into())
    }

    /// Undo the `%xx` escapes of D-Bus addresses.
    fn unescape(s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::wire::*;

    #[test]
    fn method_calls_round_trip() {
        let body = notify_body("Notes", "org.arcos.notes", "Saved", "3 notes");
        let msg =
            method_call(7, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "x.y", "Notify", "susssasa{sv}i", &body);
        let fixed: [u8; 16] = msg[..16].try_into().unwrap();
        assert_eq!(message_len(&fixed).unwrap(), msg.len());
        assert_eq!(msg.len() % 8, body.len() % 8);
        let parsed = parse(&msg).unwrap();
        assert_eq!((parsed.kind, parsed.signature.as_str()), (METHOD_CALL, "susssasa{sv}i"));
        assert_eq!(parsed.body, body);
        assert_eq!(parsed.first_str().as_deref(), Some("Notes"));
        // app_name, replaces_id 0, app_icon = the app id, the desktop-entry hint.
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("org.arcos.notes") && text.contains("desktop-entry"), "{text}");
        assert_eq!(&body[12..16], &0u32.to_le_bytes());
        assert_eq!(&body[body.len() - 4..], &(-1i32).to_le_bytes());
    }

    #[test]
    fn replies_are_parsed() {
        // A METHOD_RETURN with REPLY_SERIAL 7 and a u32 body, big endian.
        let mut w = Writer::default();
        w.buf.extend_from_slice(&[b'B', METHOD_RETURN, 0, 1]);
        w.buf.extend_from_slice(&4u32.to_be_bytes());
        w.buf.extend_from_slice(&9u32.to_be_bytes());
        let fields = [5u8, 1, b'u', 0, 0, 0, 0, 7, 8, 1, b'g', 0, 1, b'u', 0];
        w.buf.extend_from_slice(&(fields.len() as u32).to_be_bytes());
        w.buf.extend_from_slice(&fields);
        w.align(8);
        w.buf.extend_from_slice(&42u32.to_be_bytes());
        let msg = parse(&w.buf).unwrap();
        assert_eq!((msg.kind, msg.reply_serial, msg.first_u32()), (METHOD_RETURN, Some(7), Some(42)));
        assert!(parse(&w.buf[..20]).is_err());
    }
}
