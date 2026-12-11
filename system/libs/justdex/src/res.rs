//! An app's resources, as `aapt` packs them in the `.apk`: the table
//! `resources.arsc` (strings, colours, sizes, numbers and the files of the
//! layouts) and the layouts themselves, in Android's binary XML.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

const STRING_POOL: u16 = 0x0001;
const TABLE: u16 = 0x0002;
const XML: u16 = 0x0003;
const XML_START: u16 = 0x0102;
const XML_END: u16 = 0x0103;
const TABLE_PACKAGE: u16 = 0x0200;
const TABLE_TYPE: u16 = 0x0201;

/// A value of the table or of an attribute.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    /// `@type/name`: another resource.
    Ref(u32),
    /// `?attr`: a theme attribute (not followed).
    Attr(u32),
    Str(String),
    Float(f32),
    /// A size and its unit: 0 px, 1 dp, 2 sp, 3 pt, 4 in, 5 mm.
    Dim(f32, u8),
    Int(i32),
    Bool(bool),
    Color(u32),
    /// A style, an array or plurals: its items (name, value).
    Bag(Vec<(u32, Value)>),
}

impl Value {
    pub fn int(&self) -> Option<i32> {
        match *self {
            Value::Int(i) => Some(i),
            Value::Bool(b) => Some(b as i32),
            Value::Color(c) => Some(c as i32),
            Value::Float(f) | Value::Dim(f, _) => Some(f as i32),
            _ => None,
        }
    }
}

/// An element of a layout.
#[derive(Debug, Clone, Default)]
pub struct Element {
    /// The tag: `LinearLayout`, `com.example.MyView`, `include`...
    pub name: String,
    /// Attributes by local name (`text`, `layout_width`...).
    pub attrs: Vec<(String, Value)>,
    pub children: Vec<Element>,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&Value> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }
}

struct Entry {
    kind: Rc<str>,
    name: Rc<str>,
    value: Value,
    /// How well the entry's configuration fits: the default one wins.
    fit: u8,
}

/// The resources of one app.
#[derive(Default)]
pub struct Resources {
    entries: BTreeMap<u32, Entry>,
    files: BTreeMap<String, Vec<u8>>,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

/// The strings of a string pool chunk starting at `at`.
fn string_pool(d: &[u8], at: usize) -> Option<Vec<String>> {
    let count = u32_at(d, at + 8)? as usize;
    let flags = u32_at(d, at + 16)?;
    let start = at + u32_at(d, at + 20)? as usize;
    let header = u16_at(d, at + 2)? as usize;
    let utf8 = flags & 0x100 != 0;
    let mut out = Vec::with_capacity(count.min(1 << 16));
    for i in 0..count {
        let o = start + u32_at(d, at + header + i * 4)? as usize;
        out.push(if utf8 {
            // Characters, then bytes, each in one or two bytes.
            let len8 = |o: usize| -> Option<(usize, usize)> {
                let b = *d.get(o)? as usize;
                if b & 0x80 != 0 {
                    Some((((b & 0x7F) << 8) | *d.get(o + 1)? as usize, 2))
                } else {
                    Some((b, 1))
                }
            };
            let (_, a) = len8(o)?;
            let (n, b) = len8(o + a)?;
            let s = o + a + b;
            String::from_utf8_lossy(d.get(s..s + n)?).into_owned()
        } else {
            let mut n = u16_at(d, o)? as usize;
            let mut s = o + 2;
            if n & 0x8000 != 0 {
                n = ((n & 0x7FFF) << 16) | u16_at(d, o + 2)? as usize;
                s += 2;
            }
            let units: Vec<u16> = (0..n).map_while(|k| u16_at(d, s + k * 2)).collect();
            String::from_utf16_lossy(&units)
        });
    }
    Some(out)
}

/// A `Res_value` (type at `o + 3`, data at `o + 4`).
fn value(d: &[u8], o: usize, strings: &[String]) -> Option<Value> {
    let ty = *d.get(o + 3)?;
    let data = u32_at(d, o + 4)?;
    Some(match ty {
        0x00 => Value::Null,
        0x01 => Value::Ref(data),
        0x02 => Value::Attr(data),
        0x03 => Value::Str(strings.get(data as usize).cloned().unwrap_or_default()),
        0x04 => Value::Float(f32::from_bits(data)),
        0x05 | 0x06 => {
            const RADIX: [f32; 4] = [1.0 / 256.0, 1.0 / 32768.0, 1.0 / 8388608.0, 1.0 / 2147483648.0];
            let n = (data & 0xFFFF_FF00) as i32 as f32 * RADIX[(data >> 4 & 3) as usize];
            Value::Dim(n, (data & 0xF) as u8)
        }
        0x10 | 0x11 => Value::Int(data as i32),
        0x12 => Value::Bool(data != 0),
        0x1C | 0x1D | 0x1E | 0x1F => Value::Color(if ty == 0x1D || ty == 0x1F { data | 0xFF00_0000 } else { data }),
        _ => Value::Int(data as i32),
    })
}

/// A layout (or any binary XML file): its root element.
pub fn parse_xml(d: &[u8]) -> Option<Element> {
    if u16_at(d, 0)? != XML {
        return None;
    }
    let end = (u32_at(d, 4)? as usize).min(d.len());
    let mut at = u16_at(d, 2)? as usize;
    let mut strings = Vec::new();
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    while at + 8 <= end {
        let ty = u16_at(d, at)?;
        let header = u16_at(d, at + 2)? as usize;
        let size = u32_at(d, at + 4)? as usize;
        if size < 8 {
            return None;
        }
        let ext = at + header;
        let name = |i: u32| strings.get(i as usize).cloned().unwrap_or_default();
        match ty {
            STRING_POOL => strings = string_pool(d, at)?,
            XML_START => {
                let mut e = Element { name: name(u32_at(d, ext + 4)?), ..Element::default() };
                let first = ext + u16_at(d, ext + 8)? as usize;
                let step = u16_at(d, ext + 10)? as usize;
                for k in 0..u16_at(d, ext + 12)? as usize {
                    let a = first + k * step;
                    let n = name(u32_at(d, a + 4)?);
                    let raw = u32_at(d, a + 8)?;
                    let v = match value(d, a + 12, &strings)? {
                        // A plain string keeps its raw text.
                        Value::Str(_) if raw != u32::MAX => Value::Str(name(raw)),
                        v => v,
                    };
                    e.attrs.push((n, v));
                }
                stack.push(e);
            }
            XML_END => {
                let e = stack.pop()?;
                match stack.last_mut() {
                    Some(p) => p.children.push(e),
                    None => root = Some(e),
                }
            }
            _ => {}
        }
        at += size;
    }
    root
}

/// A configuration's fit: 2 for the default one, 1 for Italian or English
/// texts, 0 for the others.
fn fit(d: &[u8], cfg: usize) -> u8 {
    let size = u32_at(d, cfg).unwrap_or(0) as usize;
    let rest = d.get(cfg + 4..cfg + size.max(4)).unwrap_or(&[]);
    if rest.iter().all(|&b| b == 0) {
        return 2;
    }
    let lang = d.get(cfg + 8..cfg + 10).unwrap_or(&[]);
    let other = rest.iter().enumerate().any(|(i, &b)| b != 0 && !(4..6).contains(&i));
    if (lang == b"it" || lang == b"en") && !other {
        1
    } else {
        0
    }
}

impl Resources {
    /// The resources of an `.apk` (empty if it has none).
    pub fn from_apk(apk: &[u8]) -> Resources {
        let mut r = Resources::default();
        if !apk.starts_with(b"PK") {
            return r;
        }
        let Some(files) = justzip::unzip(apk) else { return r };
        for f in files {
            if f.name == "resources.arsc" {
                r.table(&f.data);
            } else if f.name.starts_with("res/") && f.name.ends_with(".xml") {
                r.files.insert(f.name, f.data);
            }
        }
        r
    }

    fn table(&mut self, d: &[u8]) -> Option<()> {
        if u16_at(d, 0)? != TABLE {
            return None;
        }
        let end = (u32_at(d, 4)? as usize).min(d.len());
        let mut at = u16_at(d, 2)? as usize;
        let mut values = Vec::new();
        while at + 8 <= end {
            let size = u32_at(d, at + 4)? as usize;
            match u16_at(d, at)? {
                STRING_POOL => values = string_pool(d, at)?,
                TABLE_PACKAGE => self.package(d, at, size, &values)?,
                _ => {}
            }
            if size < 8 {
                return None;
            }
            at += size;
        }
        Some(())
    }

    fn package(&mut self, d: &[u8], pkg: usize, size: usize, values: &[String]) -> Option<()> {
        let id = u32_at(d, pkg + 8)?;
        let types = string_pool(d, pkg + u32_at(d, pkg + 268)? as usize)?;
        let keys = string_pool(d, pkg + u32_at(d, pkg + 276)? as usize)?;
        let end = (pkg + size).min(d.len());
        let mut at = pkg + u16_at(d, pkg + 2)? as usize;
        while at + 8 <= end {
            let csize = u32_at(d, at + 4)? as usize;
            if csize < 8 {
                return None;
            }
            if u16_at(d, at)? == TABLE_TYPE {
                let header = u16_at(d, at + 2)? as usize;
                let tid = *d.get(at + 8)? as u32;
                let sparse = *d.get(at + 9)? & 1 != 0;
                let count = u32_at(d, at + 12)? as usize;
                let start = at + u32_at(d, at + 16)? as usize;
                let fit = fit(d, at + 20);
                let kind: Rc<str> = Rc::from(types.get(tid as usize - 1).map(String::as_str).unwrap_or("?"));
                for i in 0..count {
                    let (index, off) = if sparse {
                        (u16_at(d, at + header + i * 4)? as u32, u16_at(d, at + header + i * 4 + 2)? as u32 * 4)
                    } else {
                        (i as u32, u32_at(d, at + header + i * 4)?)
                    };
                    if off == u32::MAX {
                        continue;
                    }
                    let e = start + off as usize;
                    let esize = u16_at(d, e)? as usize;
                    let flags = u16_at(d, e + 2)?;
                    let name: Rc<str> = Rc::from(keys.get(u32_at(d, e + 4)? as usize).map(String::as_str).unwrap_or("?"));
                    let v = if flags & 1 != 0 {
                        // A map: parent, count, then (name, value) pairs.
                        let n = u32_at(d, e + 12)? as usize;
                        let mut items = Vec::new();
                        for k in 0..n {
                            let m = e + esize + k * 12;
                            items.push((u32_at(d, m)?, value(d, m + 4, values)?));
                        }
                        Value::Bag(items)
                    } else {
                        value(d, e + esize, values)?
                    };
                    let rid = id << 24 | tid << 16 | index;
                    if self.entries.get(&rid).is_none_or(|old| fit > old.fit) {
                        self.entries.insert(rid, Entry { kind: kind.clone(), name, value: v, fit });
                    }
                }
            }
            at += csize;
        }
        Some(())
    }

    /// The value of resource `id`, following references.
    pub fn get(&self, mut id: u32) -> Option<&Value> {
        for _ in 0..16 {
            match &self.entries.get(&id)?.value {
                Value::Ref(r) if *r != id => id = *r,
                v => return Some(v),
            }
        }
        None
    }

    /// A value with its references followed (other values as they are).
    pub fn resolve<'a>(&'a self, v: &'a Value) -> &'a Value {
        match v {
            Value::Ref(id) => self.get(*id).unwrap_or(v),
            v => v,
        }
    }

    /// `type` and `name` of resource `id` (`string`, `hello`).
    pub fn name(&self, id: u32) -> Option<(&str, &str)> {
        self.entries.get(&id).map(|e| (&*e.kind, &*e.name))
    }

    /// The id of `type/name`, as `Resources.getIdentifier`.
    pub fn id(&self, kind: &str, name: &str) -> Option<u32> {
        self.entries.iter().find(|(_, e)| &*e.kind == kind && &*e.name == name).map(|(id, _)| *id)
    }

    /// A string resource (or the text of any other value).
    pub fn string(&self, id: u32) -> Option<String> {
        Some(match self.get(id)? {
            Value::Str(s) => s.clone(),
            Value::Int(i) => alloc::format!("{i}"),
            Value::Bool(b) => alloc::format!("{b}"),
            Value::Bag(items) => {
                // Plurals: "other", or the first.
                let other = items.iter().find(|(k, _)| *k == 0x0100_0004).or(items.first());
                match other.map(|(_, v)| self.resolve(v)) {
                    Some(Value::Str(s)) => s.clone(),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The items of an array resource.
    pub fn array(&self, id: u32) -> Option<Vec<Value>> {
        match self.get(id)? {
            Value::Bag(items) => Some(items.iter().map(|(_, v)| self.resolve(v).clone()).collect()),
            _ => None,
        }
    }

    /// The layout of resource `id`.
    pub fn layout(&self, id: u32) -> Option<Element> {
        match self.get(id)? {
            Value::Str(path) => parse_xml(self.files.get(path)?),
            _ => None,
        }
    }
}
