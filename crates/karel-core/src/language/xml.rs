//! Single-world, single-program OMI input and selected-output evaluation.
use super::*;
use crate::{BeeperCount, Coord, Direction, RuntimeErrorKind, WallSide, World, WorldBounds};
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    io::Read,
};
type Result<T> = std::result::Result<T, String>;

const MAX_XML_BYTES: usize = 16 * 1024 * 1024;
const NODES_LIMIT: u32 = 300_000;
// Count expanded edges before insertion, including overlaps, so repeated
// segments cannot turn a small file into unbounded work.
const MAX_WALL_EDGE_INSERTIONS: u32 = 1_000_000;
/// XML worlds store only occupied cells and internal walls.
pub const WORLD_BOUNDS: WorldBounds = WorldBounds {
    max_width: 100_000,
    max_height: 100_000,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub world: World,
    pub budget: Budget,
    pub world_name: String,
    pub program_name: String,
    pub version: String,
    pub dumps: BTreeSet<String>,
    pub cells: BTreeSet<Coord>,
}

fn doc(s: &str) -> Result<Document<'_>> {
    if s.len() > MAX_XML_BYTES {
        return Err("XML too large".into());
    }
    Document::parse_with_options(
        s,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: NODES_LIMIT,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())
}

fn only<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Result<Node<'a, 'b>> {
    let mut it = n.children().filter(|e| e.has_tag_name(tag));
    let Some(x) = it.next() else {
        return Err(format!("missing {tag}"));
    };
    if it.next().is_some() {
        return Err(format!("multiple {tag} not supported"));
    }
    Ok(x)
}

fn opt_attr<'a>(n: Node<'a, '_>, s: &str) -> Option<&'a str> {
    n.attributes()
        .find(|a| a.name().eq_ignore_ascii_case(s))
        .map(|a| a.value())
}

fn attr<'a>(n: Node<'a, '_>, s: &str) -> Result<&'a str> {
    opt_attr(n, s).ok_or_else(|| format!("missing {s}"))
}

#[inline]
fn set_first<'a>(slot: &mut Option<&'a [u8]>, val: &'a [u8]) {
    if slot.is_none() {
        *slot = Some(val);
    }
}

#[cold]
#[inline(never)]
fn parse_u32_slow(bytes: &[u8]) -> Option<u32> {
    std::str::from_utf8(bytes).ok()?.parse::<u32>().ok()
}

#[inline]
fn parse_u32(bytes: &[u8]) -> Option<u32> {
    if !bytes.is_empty() && bytes.len() <= 9 {
        let mut n = 0u32;
        for &b in bytes {
            let d = b.wrapping_sub(b'0');
            if d > 9 {
                return parse_u32_slow(bytes);
            }
            n = n * 10 + u32::from(d);
        }
        return Some(n);
    }
    parse_u32_slow(bytes)
}

#[cold]
#[inline(never)]
fn parse_u64_slow(bytes: &[u8]) -> Option<u64> {
    std::str::from_utf8(bytes).ok()?.parse::<u64>().ok()
}

#[inline]
fn parse_u64(bytes: &[u8]) -> Option<u64> {
    if !bytes.is_empty() && bytes.len() <= 18 {
        let mut n = 0u64;
        for &b in bytes {
            let d = b.wrapping_sub(b'0');
            if d > 9 {
                return parse_u64_slow(bytes);
            }
            n = n * 10 + u64::from(d);
        }
        return Some(n);
    }
    parse_u64_slow(bytes)
}

#[inline]
fn num_bytes(val: Option<&[u8]>, key: &str) -> Result<u32> {
    let b = val.ok_or_else(|| format!("missing {key}"))?;
    parse_u32(b).ok_or_else(|| format!("invalid {key}"))
}

fn num(n: Node<'_, '_>, s: &str) -> Result<u32> {
    num_bytes(opt_attr(n, s).map(str::as_bytes), s)
}

#[inline]
fn count(bytes: &[u8]) -> Result<BeeperCount> {
    if bytes == b"INFINITO" {
        return Ok(BeeperCount::Infinite);
    }
    parse_u32(bytes)
        .filter(|&n| n <= MAX as u32)
        .map(BeeperCount::Finite)
        .ok_or_else(|| "invalid beeper count".into())
}

#[inline]
fn parse_direction(bytes: &[u8]) -> Result<Direction> {
    match bytes {
        b"NORTE" => Ok(Direction::North),
        b"SUR" => Ok(Direction::South),
        b"ESTE" => Ok(Direction::East),
        b"OESTE" => Ok(Direction::West),
        _ => Err("invalid direction".into()),
    }
}

const DUMP_MUNDO: u16 = 1 << 0;
const DUMP_UNIVERSO: u16 = 1 << 1;
const DUMP_POSICION: u16 = 1 << 2;
const DUMP_ORIENTACION: u16 = 1 << 3;
const DUMP_MOCHILA: u16 = 1 << 4;
const DUMP_AVANZA: u16 = 1 << 5;
const DUMP_GIRA: u16 = 1 << 6;
const DUMP_COGE: u16 = 1 << 7;
const DUMP_DEJA: u16 = 1 << 8;
const DUMP_INSTRUCCIONES: u16 = 1 << 9;

// Sorted lexicographically so BTreeSet construction appends in order.
const SORTED_DUMPS: [(u16, &str); 10] = [
    (DUMP_AVANZA, "AVANZA"),
    (DUMP_COGE, "COGE_ZUMBADOR"),
    (DUMP_DEJA, "DEJA_ZUMBADOR"),
    (DUMP_GIRA, "GIRA_IZQUIERDA"),
    (DUMP_INSTRUCCIONES, "INSTRUCCIONES"),
    (DUMP_MOCHILA, "MOCHILA"),
    (DUMP_MUNDO, "MUNDO"),
    (DUMP_ORIENTACION, "ORIENTACION"),
    (DUMP_POSICION, "POSICION"),
    (DUMP_UNIVERSO, "UNIVERSO"),
];

#[cold]
#[inline(never)]
fn dump_bit_slow(bytes: &[u8]) -> Result<u16> {
    for (bit, name) in SORTED_DUMPS {
        if name.as_bytes().eq_ignore_ascii_case(bytes) {
            return Ok(bit);
        }
    }
    let label = std::str::from_utf8(bytes)
        .unwrap_or("")
        .to_ascii_uppercase();
    Err(format!("unknown dump {label}"))
}

#[inline]
fn dump_bit(bytes: &[u8]) -> Result<u16> {
    match bytes {
        b"AVANZA" => Ok(DUMP_AVANZA),
        b"GIRA_IZQUIERDA" => Ok(DUMP_GIRA),
        b"COGE_ZUMBADOR" => Ok(DUMP_COGE),
        b"DEJA_ZUMBADOR" => Ok(DUMP_DEJA),
        b"MUNDO" => Ok(DUMP_MUNDO),
        b"UNIVERSO" => Ok(DUMP_UNIVERSO),
        b"POSICION" => Ok(DUMP_POSICION),
        b"ORIENTACION" => Ok(DUMP_ORIENTACION),
        b"MOCHILA" => Ok(DUMP_MOCHILA),
        b"INSTRUCCIONES" => Ok(DUMP_INSTRUCCIONES),
        _ => dump_bit_slow(bytes),
    }
}

fn dumps_from_mask(mask: u16) -> BTreeSet<String> {
    if mask == 0 {
        return BTreeSet::new();
    }
    let mut out = BTreeSet::new();
    for (bit, name) in SORTED_DUMPS {
        if mask & bit != 0 {
            out.insert(String::from(name));
        }
    }
    out
}

fn dump_flags(dumps: &BTreeSet<String>) -> u16 {
    let mut flags = 0u16;
    for d in dumps {
        flags |= match d.as_str() {
            "MUNDO" => DUMP_MUNDO,
            "UNIVERSO" => DUMP_UNIVERSO,
            "POSICION" => DUMP_POSICION,
            "ORIENTACION" => DUMP_ORIENTACION,
            "MOCHILA" => DUMP_MOCHILA,
            "AVANZA" => DUMP_AVANZA,
            "GIRA_IZQUIERDA" => DUMP_GIRA,
            "COGE_ZUMBADOR" => DUMP_COGE,
            "DEJA_ZUMBADOR" => DUMP_DEJA,
            _ => 0,
        };
    }
    flags
}

#[inline]
fn dir(d: Direction) -> &'static str {
    match d {
        Direction::North => "NORTE",
        Direction::South => "SUR",
        Direction::West => "OESTE",
        Direction::East => "ESTE",
    }
}

#[inline]
fn push_u32(out: &mut String, mut n: u32) {
    let mut buf = [0u8; 10];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(s) = std::str::from_utf8(&buf[i..]) {
        out.push_str(s);
    }
}

#[inline]
fn push_u64(out: &mut String, mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(s) = std::str::from_utf8(&buf[i..]) {
        out.push_str(s);
    }
}

#[inline]
fn push_amount(out: &mut String, count: BeeperCount) {
    match count {
        BeeperCount::Finite(n) => push_u32(out, n),
        BeeperCount::Infinite => out.push_str("INFINITO"),
    }
}

#[inline]
fn push_escaped(out: &mut String, s: &str) {
    if !s
        .as_bytes()
        .iter()
        .any(|&b| matches!(b, b'&' | b'"' | b'<' | b'>' | b'\t' | b'\n' | b'\r'))
    {
        out.push_str(s);
        return;
    }
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
}

const ACTIONS: [&str; 4] = ["AVANZA", "GIRA_IZQUIERDA", "COGE_ZUMBADOR", "DEJA_ZUMBADOR"];

fn apply_limit_attr(b: &mut Budget, name: &[u8], value: &[u8]) -> Result<()> {
    match name {
        b"instruccionesMaximasAEjecutar" => {
            b.instructions = parse_u64(value).ok_or("bad instruction limit")?;
        }
        b"longitudStack" => b.depth = parse_u32(value).ok_or("bad limit longitudStack")?,
        b"memoriaStack" => b.memory = parse_u32(value).ok_or("bad limit memoriaStack")?,
        b"llamadaMaxima" => b.arguments = parse_u32(value).ok_or("bad limit llamadaMaxima")?,
        _ => {
            let name = std::str::from_utf8(name).unwrap_or("");
            return Err(format!("unknown limit {name}"));
        }
    }
    Ok(())
}

fn apply_command_limit(b: &mut Budget, name: Option<&[u8]>, val: Option<&[u8]>) -> Result<()> {
    let name = name.ok_or("missing nombre")?;
    let i = match name {
        b"AVANZA" => 0,
        b"GIRA_IZQUIERDA" => 1,
        b"COGE_ZUMBADOR" => 2,
        b"DEJA_ZUMBADOR" => 3,
        _ => return Err("unknown command".into()),
    };
    let val = val.ok_or("missing maximoNumeroDeEjecuciones")?;
    let val = if val == b"-1" {
        u64::MAX
    } else {
        parse_u64(val).ok_or("bad command limit")?
    };
    *[&mut b.moves, &mut b.turns, &mut b.picks, &mut b.puts][i] = val;
    Ok(())
}

fn limits(n: Node<'_, '_>) -> Result<Budget> {
    let mut b = Budget::default();
    for a in n.attributes() {
        apply_limit_attr(&mut b, a.name().as_bytes(), a.value().as_bytes())?;
    }
    for c in n.children().filter(Node::is_element) {
        if !c.has_tag_name("comando") {
            return Err("expected comando".into());
        }
        apply_command_limit(
            &mut b,
            opt_attr(c, "nombre").map(str::as_bytes),
            opt_attr(c, "maximoNumeroDeEjecuciones").map(str::as_bytes),
        )?;
    }
    Ok(b)
}

fn add_wall_segment(
    w: &mut World,
    edges_left: &mut u32,
    x1: Option<&[u8]>,
    y1: Option<&[u8]>,
    x2: Option<&[u8]>,
    y2: Option<&[u8]>,
) -> Result<()> {
    let x = num_bytes(x1, "x1")?;
    let y = num_bytes(y1, "y1")?;
    let x2 = x2
        .map(|v| parse_u32(v).ok_or_else(|| "invalid x2".to_string()))
        .transpose()?;
    let y2 = y2
        .map(|v| parse_u32(v).ok_or_else(|| "invalid y2".to_string()))
        .transpose()?;
    let (x2, y2) = match (x2, y2) {
        (None, None) => return Err("missing wall end".into()),
        (a, b) => (a.unwrap_or(x), b.unwrap_or(y)),
    };
    if x.max(x2) > w.width() || y.max(y2) > w.height() || (x == x2) == (y == y2) {
        return Err("invalid wall".into());
    }
    if (x == x2 && (x == 0 || x == w.width())) || (y == y2 && (y == 0 || y == w.height())) {
        return Ok(());
    }
    let length = x.abs_diff(x2) + y.abs_diff(y2);
    *edges_left = edges_left
        .checked_sub(length)
        .ok_or("too many expanded wall edges")?;
    if x == x2 {
        for row in y.min(y2) + 1..=y.max(y2) {
            w.add_wall(Coord::new(x, row), Direction::East)
                .map_err(|e| e.to_string())?;
        }
    } else {
        for col in x.min(x2) + 1..=x.max(x2) {
            w.add_wall(Coord::new(col, y), Direction::North)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn wall(w: &mut World, edges_left: &mut u32, n: Node<'_, '_>) -> Result<()> {
    add_wall_segment(
        w,
        edges_left,
        opt_attr(n, "x1").map(str::as_bytes),
        opt_attr(n, "y1").map(str::as_bytes),
        opt_attr(n, "x2").map(str::as_bytes),
        opt_attr(n, "y2").map(str::as_bytes),
    )
}

const CC_WS: u8 = 1 << 0;
const CC_NAME_START: u8 = 1 << 1;
const CC_NAME_CONT: u8 = 1 << 2;
const CC_VAL_DQ: u8 = 1 << 3;
const CC_VAL_SQ: u8 = 1 << 4;

const CHAR_CLASS: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let b = i as u8;
        let mut flags = 0u8;
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
            flags |= CC_WS;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            flags |= CC_NAME_START | CC_NAME_CONT;
        } else if b.is_ascii_digit() || b == b'-' || b == b'.' {
            flags |= CC_NAME_CONT;
        }
        if b >= 0x20 && b < 0x7F && b != b'<' && b != b'&' {
            if b != b'"' {
                flags |= CC_VAL_DQ;
            }
            if b != b'\'' {
                flags |= CC_VAL_SQ;
            }
        }
        table[i] = flags;
        i += 1;
    }
    table
};

enum FastErr {
    Fallback,
    Invalid(String),
}
type FastResult<T> = std::result::Result<T, FastErr>;

impl FastErr {
    #[cold]
    fn invalid(msg: impl Into<String>) -> Self {
        Self::Invalid(msg.into())
    }
}

impl From<String> for FastErr {
    #[cold]
    fn from(msg: String) -> Self {
        Self::Invalid(msg)
    }
}

struct ProgramInfo<'a> {
    name: &'a [u8],
    world_ref: Option<&'a [u8]>,
    pos: Coord,
    dir: Direction,
    bag: BeeperCount,
}

enum NextTag<'a> {
    Open(&'a [u8]),
    Close,
}

/// Match canonical attribute names by bitmask (fast exact path) with case-insensitive fallback.
macro_rules! ci_attrs {
    ($k:expr, $v:expr; $($bit:literal : $lit:literal => $slot:ident),+ $(,)?) => {
        match $k {
            $($lit => {
                set_first(&mut $slot, $v);
                Some($bit)
            })+
            _ => {
                $(if $k.eq_ignore_ascii_case($lit) {
                    set_first(&mut $slot, $v);
                } else)+ {}
                None
            }
        }
    };
}

/// Zero-DOM single-pass XML scanner for the ASCII entity-free subset of OMI XML.
///
/// Any XML construct outside this strict subset (prolog/PI, comments, CDATA, DTD,
/// entities, namespaces, attribute whitespace normalization, non-ASCII names/values,
/// non-whitespace text, unknown sibling containers, or syntax errors) returns
/// `FastErr::Fallback` and delegates to `roxmltree` for full XML 1.0 compliance.
struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    nodes: u32,
}

impl<'a> Scanner<'a> {
    #[inline]
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
            nodes: 1, // Document root node, matching roxmltree.
        }
    }

    #[inline]
    fn bump_node(&mut self) -> FastResult<()> {
        if self.nodes >= NODES_LIMIT {
            return Err(FastErr::invalid("nodes limit reached"));
        }
        self.nodes += 1;
        Ok(())
    }

    #[inline]
    fn skip_ws(&mut self) -> bool {
        let slice = &self.bytes[self.pos..];
        let mut i = 0;
        while i < slice.len() && (CHAR_CLASS[slice[i] as usize] & CC_WS) != 0 {
            i += 1;
        }
        self.pos += i;
        i > 0
    }

    #[inline]
    fn skip_content_ws(&mut self) -> FastResult<()> {
        if self.skip_ws() {
            self.bump_node()?;
        }
        Ok(())
    }

    #[inline]
    fn read_name(&mut self) -> FastResult<&'a [u8]> {
        let slice = &self.bytes[self.pos..];
        let Some(&first) = slice.first() else {
            return Err(FastErr::Fallback);
        };
        if (CHAR_CLASS[first as usize] & CC_NAME_START) == 0 {
            return Err(FastErr::Fallback);
        }
        let mut i = 1;
        while i < slice.len() && (CHAR_CLASS[slice[i] as usize] & CC_NAME_CONT) != 0 {
            i += 1;
        }
        if let Some(&next) = slice.get(i)
            && (next == b':' || next >= 0x80)
        {
            return Err(FastErr::Fallback);
        }
        self.pos += i;
        Ok(&slice[..i])
    }

    #[inline]
    fn next_child_tag(&mut self) -> FastResult<NextTag<'a>> {
        let bytes = self.bytes;
        let len = bytes.len();
        let mut p = self.pos;
        let ws_start = p;
        while p < len && (CHAR_CLASS[bytes[p] as usize] & CC_WS) != 0 {
            p += 1;
        }
        if p > ws_start {
            self.bump_node()?;
        }
        if p >= len || bytes[p] != b'<' {
            return Err(FastErr::Fallback);
        }
        if p + 1 < len && bytes[p + 1] == b'/' {
            self.pos = p;
            return Ok(NextTag::Close);
        }
        p += 1;
        if p >= len || (CHAR_CLASS[bytes[p] as usize] & CC_NAME_START) == 0 {
            return Err(FastErr::Fallback);
        }
        let nstart = p;
        p += 1;
        while p < len && (CHAR_CLASS[bytes[p] as usize] & CC_NAME_CONT) != 0 {
            p += 1;
        }
        if p < len && (bytes[p] == b':' || bytes[p] >= 0x80) {
            return Err(FastErr::Fallback);
        }
        self.pos = p;
        self.bump_node()?;
        Ok(NextTag::Open(&bytes[nstart..p]))
    }

    #[inline]
    fn expect_close_tag(&mut self, close_seq: &[u8]) -> FastResult<()> {
        if self.bytes[self.pos..].starts_with(close_seq) {
            self.pos += close_seq.len();
            return Ok(());
        }
        self.expect_close_tag_slow(close_seq)
    }

    #[cold]
    #[inline(never)]
    fn expect_close_tag_slow(&mut self, close_seq: &[u8]) -> FastResult<()> {
        let prefix = &close_seq[..close_seq.len() - 1];
        if !self.bytes[self.pos..].starts_with(prefix) {
            return Err(FastErr::Fallback);
        }
        self.pos += prefix.len();
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'>') {
            return Err(FastErr::Fallback);
        }
        self.pos += 1;
        Ok(())
    }

    #[inline]
    fn finish_empty(&mut self, close_seq: &[u8], self_closing: bool) -> FastResult<()> {
        if self_closing {
            return Ok(());
        }
        if self.bytes[self.pos..].starts_with(close_seq) {
            self.pos += close_seq.len();
            return Ok(());
        }
        self.skip_content_ws()?;
        self.expect_close_tag(close_seq)
    }

    #[cold]
    #[inline(never)]
    fn read_attr_val_slow(&mut self) -> FastResult<&'a [u8]> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'=') {
            return Err(FastErr::Fallback);
        }
        self.pos += 1;
        self.skip_ws();
        let Some(&quote) = self.bytes.get(self.pos) else {
            return Err(FastErr::Fallback);
        };
        let cc = match quote {
            b'"' => CC_VAL_DQ,
            b'\'' => CC_VAL_SQ,
            _ => return Err(FastErr::Fallback),
        };
        self.pos += 1;
        let vslice = &self.bytes[self.pos..];
        let mut i = 0;
        while i < vslice.len() && (CHAR_CLASS[vslice[i] as usize] & cc) != 0 {
            i += 1;
        }
        if vslice.get(i) != Some(&quote) {
            return Err(FastErr::Fallback);
        }
        self.pos += i + 1;
        Ok(&vslice[..i])
    }

    /// Parses attributes until `>` (`Ok(false)`) or `/>` (`Ok(true)`).
    ///
    /// `on_attr` returns `Some(bit)` (`0..16`) for exact canonical attribute names so
    /// exact-duplicate detection uses a register bitmask with zero stack array overhead.
    /// Non-canonical/extra names return `None` and are deduplicated in up to two register
    /// slots (more falls back to `roxmltree`).
    #[inline]
    fn parse_attrs(
        &mut self,
        mut on_attr: impl FnMut(&'a [u8], &'a [u8]) -> Option<u8>,
    ) -> FastResult<bool> {
        let bytes = self.bytes;
        let len = bytes.len();
        let mut p = self.pos;
        let mut mask = 0u16;
        let mut extra0: &[u8] = b"";
        let mut extra1: &[u8] = b"";
        loop {
            let ws_start = p;
            while p < len && (CHAR_CLASS[bytes[p] as usize] & CC_WS) != 0 {
                p += 1;
            }
            if p >= len {
                return Err(FastErr::Fallback);
            }
            let b = bytes[p];
            if b == b'>' {
                self.pos = p + 1;
                return Ok(false);
            }
            if b == b'/' {
                if p + 1 < len && bytes[p + 1] == b'>' {
                    self.pos = p + 2;
                    return Ok(true);
                }
                return Err(FastErr::Fallback);
            }
            if p == ws_start || (CHAR_CLASS[b as usize] & CC_NAME_START) == 0 {
                return Err(FastErr::Fallback);
            }
            let nstart = p;
            p += 1;
            while p < len && (CHAR_CLASS[bytes[p] as usize] & CC_NAME_CONT) != 0 {
                p += 1;
            }
            let name = &bytes[nstart..p];
            let val = if p + 1 < len && bytes[p] == b'=' && bytes[p + 1] == b'"' {
                p += 2;
                let vstart = p;
                while p < len && (CHAR_CLASS[bytes[p] as usize] & CC_VAL_DQ) != 0 {
                    p += 1;
                }
                if p >= len || bytes[p] != b'"' {
                    return Err(FastErr::Fallback);
                }
                let v = &bytes[vstart..p];
                p += 1;
                v
            } else {
                if p < len && (bytes[p] == b':' || bytes[p] >= 0x80) {
                    return Err(FastErr::Fallback);
                }
                self.pos = p;
                let v = self.read_attr_val_slow()?;
                p = self.pos;
                v
            };

            if let Some(bit) = on_attr(name, val) {
                let flag = 1u16 << bit;
                if mask & flag != 0 {
                    return Err(FastErr::Fallback);
                }
                mask |= flag;
            } else if name == b"xmlns" {
                return Err(FastErr::Fallback);
            } else if extra0.is_empty() {
                extra0 = name;
            } else if extra0 != name && extra1.is_empty() {
                extra1 = name;
            } else {
                return Err(FastErr::Fallback);
            }
        }
    }

    fn parse_condiciones(&mut self) -> FastResult<Budget> {
        let mut b = Budget::default();
        let mut attr_err: Option<String> = None;
        let self_closing = self.parse_attrs(|name, val| {
            let bit = match name {
                b"instruccionesMaximasAEjecutar" => Some(0),
                b"longitudStack" => Some(1),
                b"memoriaStack" => Some(2),
                b"llamadaMaxima" => Some(3),
                _ => None,
            };
            if attr_err.is_none()
                && let Err(e) = apply_limit_attr(&mut b, name, val)
            {
                attr_err = Some(e);
            }
            bit
        })?;
        if let Some(e) = attr_err {
            return Err(FastErr::Invalid(e));
        }
        if self_closing {
            return Ok(b);
        }
        loop {
            match self.next_child_tag()? {
                NextTag::Close => {
                    self.expect_close_tag(b"</condiciones>")?;
                    return Ok(b);
                }
                NextTag::Open(b"comando") => {
                    let (mut name, mut max) = (None, None);
                    let sc = self.parse_attrs(|k, v| {
                        ci_attrs!(k, v; 0: b"nombre" => name, 1: b"maximoNumeroDeEjecuciones" => max)
                    })?;
                    apply_command_limit(&mut b, name, max)?;
                    self.finish_empty(b"</comando>", sc)?;
                }
                NextTag::Open(_) => return Err(FastErr::invalid("expected comando")),
            }
        }
    }

    fn parse_mundo(
        &mut self,
        strict: bool,
        program: Option<&ProgramInfo<'a>>,
        cells: &mut BTreeSet<Coord>,
    ) -> FastResult<(&'a [u8], World)> {
        let (mut nombre, mut ancho, mut alto) = (None, None, None);
        let self_closing = self.parse_attrs(|k, v| match k {
            b"nombre" => {
                nombre = Some(v);
                Some(0)
            }
            _ => ci_attrs!(k, v; 1: b"ancho" => ancho, 2: b"alto" => alto),
        })?;
        let (pos, dir, bag) = match program {
            Some(p) => (p.pos, p.dir, p.bag),
            None => (Coord::new(1, 1), Direction::North, BeeperCount::Finite(0)),
        };
        let mut w = World::new_with_bounds(
            num_bytes(ancho, "ancho")?,
            num_bytes(alto, "alto")?,
            pos,
            dir,
            bag,
            WORLD_BOUNDS,
        )
        .map_err(|e| e.to_string())?;
        let world_name = nombre.unwrap_or(b"mundo_0");
        if self_closing {
            return Ok((world_name, w));
        }
        let mut edges_left = MAX_WALL_EDGE_INSERTIONS;
        loop {
            match self.next_child_tag()? {
                NextTag::Close => {
                    self.expect_close_tag(b"</mundo>")?;
                    return Ok((world_name, w));
                }
                NextTag::Open(b"monton") => {
                    let (mut x, mut y, mut z) = (None, None, None);
                    let sc = self.parse_attrs(
                        |k, v| ci_attrs!(k, v; 0: b"x" => x, 1: b"y" => y, 2: b"zumbadores" => z),
                    )?;
                    let c = Coord::new(num_bytes(x, "x")?, num_bytes(y, "y")?);
                    if !w.contains(c) {
                        if strict {
                            return Err(FastErr::invalid(format!("outside world: {c}")));
                        }
                    } else {
                        let z = z.ok_or_else(|| FastErr::invalid("missing zumbadores"))?;
                        w.set_beepers(c, count(z)?).map_err(|e| e.to_string())?;
                    }
                    self.finish_empty(b"</monton>", sc)?;
                }
                NextTag::Open(b"posicionDump") => {
                    let (mut x, mut y) = (None, None);
                    let sc =
                        self.parse_attrs(|k, v| ci_attrs!(k, v; 0: b"x" => x, 1: b"y" => y))?;
                    let c = Coord::new(num_bytes(x, "x")?, num_bytes(y, "y")?);
                    if !w.contains(c) {
                        if strict {
                            return Err(FastErr::invalid(format!("outside world: {c}")));
                        }
                    } else {
                        cells.insert(c);
                    }
                    self.finish_empty(b"</posicionDump>", sc)?;
                }
                NextTag::Open(b"pared") => {
                    let (mut x1, mut y1, mut x2, mut y2) = (None, None, None, None);
                    let sc = self.parse_attrs(|k, v| {
                        ci_attrs!(k, v; 0: b"x1" => x1, 1: b"y1" => y1, 2: b"x2" => x2, 3: b"y2" => y2)
                    })?;
                    add_wall_segment(&mut w, &mut edges_left, x1, y1, x2, y2)?;
                    self.finish_empty(b"</pared>", sc)?;
                }
                NextTag::Open(name) => {
                    let name = std::str::from_utf8(name).unwrap_or("");
                    return Err(FastErr::invalid(format!(
                        "unsupported world element {name}"
                    )));
                }
            }
        }
    }

    fn parse_programa(&mut self, dump_mask: &mut u16) -> FastResult<ProgramInfo<'a>> {
        let (mut nombre, mut world_ref, mut xk, mut yk, mut dk, mut mk) =
            (None, None, None, None, None, None);
        let self_closing = self.parse_attrs(|k, v| match k {
            b"nombre" => {
                nombre = Some(v);
                Some(0)
            }
            b"ruta" => Some(1),
            _ => ci_attrs!(k, v;
                2: b"mundoDeEjecucion" => world_ref,
                3: b"xKarel" => xk,
                4: b"yKarel" => yk,
                5: b"direccionKarel" => dk,
                6: b"mochilaKarel" => mk,
            ),
        })?;
        let dir = parse_direction(dk.ok_or_else(|| FastErr::invalid("missing direccionKarel"))?)?;
        let pos = Coord::new(num_bytes(xk, "xKarel")?, num_bytes(yk, "yKarel")?);
        let bag = count(mk.ok_or_else(|| FastErr::invalid("missing mochilaKarel"))?)?;
        let info = ProgramInfo {
            name: nombre.unwrap_or(b"p1"),
            world_ref,
            pos,
            dir,
            bag,
        };
        if self_closing {
            return Ok(info);
        }
        loop {
            match self.next_child_tag()? {
                NextTag::Close => {
                    self.expect_close_tag(b"</programa>")?;
                    return Ok(info);
                }
                NextTag::Open(b"despliega") => {
                    let mut tipo = None;
                    let sc = self.parse_attrs(|k, v| ci_attrs!(k, v; 0: b"tipo" => tipo))?;
                    let tipo = tipo.ok_or_else(|| FastErr::invalid("missing tipo"))?;
                    *dump_mask |= dump_bit(tipo)?;
                    self.finish_empty(b"</despliega>", sc)?;
                }
                NextTag::Open(_) => return Err(FastErr::invalid("expected despliega")),
            }
        }
    }
}

fn read_fast(s: &str, strict: bool) -> FastResult<Case> {
    let mut sc = Scanner::new(s);
    sc.skip_ws();
    if sc.bytes.get(sc.pos) != Some(&b'<') {
        return Err(FastErr::Fallback);
    }
    sc.pos += 1;
    let root_name = sc.read_name()?;
    sc.bump_node()?;
    let mut version = None;
    let root_self_closing = sc.parse_attrs(|k, v| match k {
        b"version" => {
            version = Some(v);
            Some(0)
        }
        _ => None,
    })?;
    if root_name != b"ejecucion" {
        return Err(FastErr::invalid("expected ejecucion"));
    }
    let version = match version {
        None | Some(b"1.0") => "1.0",
        Some(b"1.1") => "1.1",
        Some(_) => return Err(FastErr::invalid("unsupported XML version")),
    };

    let mut seen_mundos = false;
    let mut world: Option<(&[u8], World)> = None;
    let mut seen_programas = false;
    let mut program: Option<ProgramInfo<'_>> = None;
    let mut budget: Option<Budget> = None;
    let mut cells = BTreeSet::new();
    let mut dump_mask = 0u16;

    if !root_self_closing {
        loop {
            match sc.next_child_tag()? {
                NextTag::Close => {
                    sc.expect_close_tag(b"</ejecucion>")?;
                    break;
                }
                NextTag::Open(b"condiciones") => {
                    let b = sc.parse_condiciones()?;
                    if budget.is_some() {
                        return Err(FastErr::invalid("multiple condiciones not supported"));
                    }
                    budget = Some(b);
                }
                NextTag::Open(b"mundos") => {
                    let self_closing = sc.parse_attrs(|_, _| None)?;
                    if seen_mundos {
                        return Err(FastErr::invalid("multiple mundos not supported"));
                    }
                    seen_mundos = true;
                    if !self_closing {
                        loop {
                            match sc.next_child_tag()? {
                                NextTag::Close => {
                                    sc.expect_close_tag(b"</mundos>")?;
                                    break;
                                }
                                NextTag::Open(b"mundo") => {
                                    let parsed =
                                        sc.parse_mundo(strict, program.as_ref(), &mut cells)?;
                                    if world.is_some() {
                                        return Err(FastErr::invalid(
                                            "multiple mundo not supported",
                                        ));
                                    }
                                    world = Some(parsed);
                                }
                                NextTag::Open(_) => return Err(FastErr::Fallback),
                            }
                        }
                    }
                }
                NextTag::Open(b"programas") => {
                    let self_closing = sc.parse_attrs(|k, _| match k {
                        b"tipoEjecucion" => Some(0),
                        b"intruccionesCambioContexto" => Some(1),
                        b"milisegundosParaPasoAutomatico" => Some(2),
                        _ => None,
                    })?;
                    if seen_programas {
                        return Err(FastErr::invalid("multiple programas not supported"));
                    }
                    seen_programas = true;
                    if !self_closing {
                        loop {
                            match sc.next_child_tag()? {
                                NextTag::Close => {
                                    sc.expect_close_tag(b"</programas>")?;
                                    break;
                                }
                                NextTag::Open(b"programa") => {
                                    let parsed = sc.parse_programa(&mut dump_mask)?;
                                    if program.is_some() {
                                        return Err(FastErr::invalid(
                                            "multiple programa not supported",
                                        ));
                                    }
                                    program = Some(parsed);
                                }
                                NextTag::Open(_) => return Err(FastErr::Fallback),
                            }
                        }
                    }
                }
                NextTag::Open(_) => return Err(FastErr::Fallback),
            }
        }
    }

    sc.skip_ws();
    if sc.pos != sc.bytes.len() {
        return Err(FastErr::Fallback);
    }
    if !seen_mundos {
        return Err(FastErr::invalid("missing mundos"));
    }
    let Some((world_name, mut w)) = world else {
        return Err(FastErr::invalid("missing mundo"));
    };
    if !seen_programas {
        return Err(FastErr::invalid("missing programas"));
    }
    let Some(p) = program else {
        return Err(FastErr::invalid("missing programa"));
    };
    if p.world_ref.is_some_and(|v| v != world_name) {
        return Err(FastErr::invalid("unknown world"));
    }
    w.set_karel(p.pos, p.dir).map_err(|e| e.to_string())?;
    w.set_bag(p.bag);

    let world_name = std::str::from_utf8(world_name)
        .map_err(|_| FastErr::Fallback)?
        .to_owned();
    let program_name = std::str::from_utf8(p.name)
        .map_err(|_| FastErr::Fallback)?
        .to_owned();

    Ok(Case {
        world: w,
        budget: budget.unwrap_or_default(),
        world_name,
        program_name,
        version: String::from(version),
        dumps: dumps_from_mask(dump_mask),
        cells,
    })
}

fn read_dom(s: &str, strict: bool) -> Result<Case> {
    let tree = doc(s)?;
    if tree
        .descendants()
        .flat_map(|n| n.attributes())
        .any(|a| a.namespace().is_some())
    {
        return Err("qualified input attributes are unsupported".into());
    }
    let root = tree.root_element();
    if !root.has_tag_name("ejecucion") {
        return Err("expected ejecucion".into());
    }
    let version = root.attribute("version").unwrap_or("1.0");
    if !matches!(version, "1.0" | "1.1") {
        return Err("unsupported XML version".into());
    }
    let m = only(only(root, "mundos")?, "mundo")?;
    let p = only(only(root, "programas")?, "programa")?;
    let world_name = m.attribute("nombre").unwrap_or("mundo_0");
    if opt_attr(p, "mundoDeEjecucion").is_some_and(|v| v != world_name) {
        return Err("unknown world".into());
    }
    let direction = parse_direction(attr(p, "direccionKarel")?.as_bytes())?;
    let mut w = World::new_with_bounds(
        num(m, "ancho")?,
        num(m, "alto")?,
        Coord::new(num(p, "xKarel")?, num(p, "yKarel")?),
        direction,
        count(attr(p, "mochilaKarel")?.as_bytes())?,
        WORLD_BOUNDS,
    )
    .map_err(|e| e.to_string())?;
    let mut cells = BTreeSet::new();
    let mut dump_mask = 0u16;
    let mut edges_left = MAX_WALL_EDGE_INSERTIONS;
    for n in m.children().filter(Node::is_element) {
        match n.tag_name().name() {
            "monton" | "posicionDump" => {
                let c = Coord::new(num(n, "x")?, num(n, "y")?);
                if !w.contains(c) {
                    if strict {
                        return Err(format!("outside world: {c}"));
                    }
                    continue;
                }
                if n.has_tag_name("monton") {
                    w.set_beepers(c, count(attr(n, "zumbadores")?.as_bytes())?)
                        .map_err(|e| e.to_string())?
                } else {
                    cells.insert(c);
                }
            }
            "pared" => wall(&mut w, &mut edges_left, n)?,
            name => return Err(format!("unsupported world element {name}")),
        }
    }
    for d in p.children().filter(Node::is_element) {
        if !d.has_tag_name("despliega") {
            return Err("expected despliega".into());
        }
        dump_mask |= dump_bit(attr(d, "tipo")?.as_bytes())?;
    }
    let mut cond = root.children().filter(|n| n.has_tag_name("condiciones"));
    let budget = match (cond.next(), cond.next()) {
        (None, _) => Budget::default(),
        (Some(c), None) => limits(c)?,
        (Some(_), Some(_)) => return Err("multiple condiciones not supported".into()),
    };
    Ok(Case {
        world: w,
        budget,
        world_name: world_name.into(),
        program_name: p.attribute("nombre").unwrap_or("p1").into(),
        version: version.into(),
        dumps: dumps_from_mask(dump_mask),
        cells,
    })
}

/// ReKarel ignores stale piles and dump selectors after a resize.
pub fn input(s: &str) -> Result<Case> {
    read(s, false)
}

/// Read at most one byte beyond the XML size limit to detect oversized files.
pub fn input_from_reader(reader: impl Read) -> Result<Case> {
    read_bounded(reader, false)
}

/// The judge must never silently discard a misplaced pile or selector.
pub fn input_strict_from_reader(reader: impl Read) -> Result<Case> {
    read_bounded(reader, true)
}
fn read_bounded(reader: impl Read, strict: bool) -> Result<Case> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_XML_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_XML_BYTES {
        return Err("XML too large".into());
    }
    read(
        std::str::from_utf8(&bytes).map_err(|e| e.to_string())?,
        strict,
    )
}

/// For authoring: report out-of-bounds coordinates instead of clipping them.
pub fn input_strict(s: &str) -> Result<Case> {
    read(s, true)
}
fn read(s: &str, strict: bool) -> Result<Case> {
    if s.len() > MAX_XML_BYTES {
        return Err("XML too large".into());
    }
    match read_fast(s, strict) {
        Ok(case) => Ok(case),
        Err(FastErr::Invalid(e)) => Err(e),
        Err(FastErr::Fallback) => read_dom(s, strict),
    }
}

fn fill_beeper_entries(
    w: &World,
    cells: &BTreeSet<Coord>,
    all: bool,
    mut push: impl FnMut((u32, u32, BeeperCount)),
) -> Result<()> {
    if all {
        for (c, &n) in w.all_beepers() {
            push((c.y, c.x, n));
        }
    } else {
        for &c in cells {
            push((c.y, c.x, w.beepers_at(c).map_err(|e| e.to_string())?));
        }
    }
    Ok(())
}

fn write_beeper_lines(
    s: &mut String,
    entries: &mut [(u32, u32, BeeperCount)],
    all: bool,
    v10: bool,
) {
    if entries.is_empty() {
        return;
    }
    if entries.len() > 1 {
        entries.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    }
    let mut i = 0;
    while i < entries.len() {
        let y = entries[i].0;
        let start = i;
        while i < entries.len() && entries[i].0 == y {
            i += 1;
        }
        let row = &entries[start..i];
        if !row.iter().any(|(_, _, n)| !n.is_zero()) {
            continue;
        }
        s.push_str(r#"<linea fila=""#);
        push_u32(s, y);
        s.push_str(r#"" compresionDeCeros="true">"#);
        let mut prev = None;
        for &(_, x, n) in row {
            if n.is_zero() {
                prev = None;
                continue;
            }
            if prev.is_none() || (all && prev != Some(x - 1)) {
                s.push('(');
                push_u32(s, x);
                s.push_str(") ");
            }
            let mut val = n.as_finite().unwrap_or(65535);
            if v10 {
                val &= 65535;
            }
            push_u32(s, val);
            s.push(' ');
            prev = Some(x);
        }
        s.push_str("</linea>");
    }
}

fn write_wall_runs(s: &mut String, edges: impl Iterator<Item = (u32, u32)>, side: WallSide) {
    let mut edges = edges.peekable();
    while let Some((fixed, first)) = edges.next() {
        let mut last = first;
        while let Some(next) = last.checked_add(1)
            && edges.next_if_eq(&(fixed, next)).is_some()
        {
            last = next;
        }
        let (x, y, end) = match side {
            WallSide::East => (fixed, first - 1, r#"" y2=""#),
            WallSide::North => (first - 1, fixed, r#"" x2=""#),
        };
        s.push_str(r#"<pared x1=""#);
        push_u32(s, x);
        s.push_str(r#"" y1=""#);
        push_u32(s, y);
        s.push_str(end);
        push_u32(s, last);
        s.push_str(r#""/>"#);
    }
}

impl Case {
    pub fn to_xml(&self) -> String {
        let w = &self.world;
        let b = &self.budget;
        let cap = 420
            + w.all_beepers().len() * 44
            + w.all_walls().len().min(4096) * 36
            + self.cells.len() * 34
            + self.dumps.len() * 32;
        let mut s = String::with_capacity(cap);
        s.push_str(r#"<ejecucion version=""#);
        push_escaped(&mut s, &self.version);
        s.push_str(r#""><condiciones instruccionesMaximasAEjecutar=""#);
        push_u64(&mut s, b.instructions);
        s.push_str(r#"" longitudStack=""#);
        push_u32(&mut s, b.depth);
        s.push_str(r#"" memoriaStack=""#);
        push_u32(&mut s, b.memory);
        s.push_str(r#"" llamadaMaxima=""#);
        push_u32(&mut s, b.arguments);
        s.push_str(r#"">"#);
        for (name, n) in ACTIONS.iter().zip([b.moves, b.turns, b.picks, b.puts]) {
            if n != u64::MAX {
                s.push_str(r#"<comando nombre=""#);
                s.push_str(name);
                s.push_str(r#"" maximoNumeroDeEjecuciones=""#);
                push_u64(&mut s, n);
                s.push_str(r#""/>"#);
            }
        }
        s.push_str(r#"</condiciones><mundos><mundo nombre=""#);
        push_escaped(&mut s, &self.world_name);
        s.push_str(r#"" ancho=""#);
        push_u32(&mut s, w.width());
        s.push_str(r#"" alto=""#);
        push_u32(&mut s, w.height());
        s.push_str(r#"">"#);
        for (c, n) in w.all_beepers() {
            s.push_str(r#"<monton x=""#);
            push_u32(&mut s, c.x);
            s.push_str(r#"" y=""#);
            push_u32(&mut s, c.y);
            s.push_str(r#"" zumbadores=""#);
            push_amount(&mut s, *n);
            s.push_str(r#""/>"#);
        }
        let east = w.all_walls().iter().filter_map(|edge| {
            (edge.side == WallSide::East).then_some((edge.coord.x, edge.coord.y))
        });
        write_wall_runs(&mut s, east, WallSide::East);
        // Walls are stored in column order. Sort the horizontal edges by row
        // so a long segment stays compact when the document is saved again.
        let mut north: Vec<_> = w
            .all_walls()
            .iter()
            .filter_map(|edge| {
                (edge.side == WallSide::North).then_some((edge.coord.y, edge.coord.x))
            })
            .collect();
        north.sort_unstable();
        write_wall_runs(&mut s, north.into_iter(), WallSide::North);
        for c in &self.cells {
            s.push_str(r#"<posicionDump x=""#);
            push_u32(&mut s, c.x);
            s.push_str(r#"" y=""#);
            push_u32(&mut s, c.y);
            s.push_str(r#""/>"#);
        }
        s.push_str(r#"</mundo></mundos><programas tipoEjecucion="CONTINUA" intruccionesCambioContexto="1" milisegundosParaPasoAutomatico="0"><programa nombre=""#);
        push_escaped(&mut s, &self.program_name);
        s.push_str(r#"" ruta="{$2$}" mundoDeEjecucion=""#);
        push_escaped(&mut s, &self.world_name);
        s.push_str(r#"" xKarel=""#);
        push_u32(&mut s, w.karel_pos().x);
        s.push_str(r#"" yKarel=""#);
        push_u32(&mut s, w.karel_pos().y);
        s.push_str(r#"" direccionKarel=""#);
        s.push_str(dir(w.karel_dir()));
        s.push_str(r#"" mochilaKarel=""#);
        push_amount(&mut s, w.karel_bag());
        s.push_str(r#"">"#);
        for t in &self.dumps {
            s.push_str(r#"<despliega tipo=""#);
            push_escaped(&mut s, t);
            s.push_str(r#""/>"#);
        }
        s.push_str("</programa></programas></ejecucion>");
        s
    }

    pub fn output(&self, r: &Report) -> Result<String> {
        let flags = dump_flags(&self.dumps);
        let mut s = String::with_capacity(512);
        s.push_str("<resultados>");
        let w = &r.world;
        if flags & (DUMP_MUNDO | DUMP_UNIVERSO) != 0 {
            let all = flags & DUMP_UNIVERSO != 0;
            let v10 = self.version == "1.0";
            s.push_str(r#"<mundos><mundo nombre=""#);
            push_escaped(&mut s, &self.world_name);
            s.push_str(r#"">"#);
            let count = if all {
                w.all_beepers().len()
            } else {
                self.cells.len()
            };
            const STACK_CAP: usize = 32;
            if count <= STACK_CAP {
                let mut stack = [(0u32, 0u32, BeeperCount::Finite(0)); STACK_CAP];
                let mut len = 0;
                fill_beeper_entries(w, &self.cells, all, |entry| {
                    stack[len] = entry;
                    len += 1;
                })?;
                write_beeper_lines(&mut s, &mut stack[..len], all, v10);
            } else {
                let mut entries = Vec::with_capacity(count);
                fill_beeper_entries(w, &self.cells, all, |entry| entries.push(entry))?;
                write_beeper_lines(&mut s, &mut entries, all, v10);
            }
            s.push_str("</mundo></mundos>");
        }
        s.push_str(r#"<programas><programa nombre=""#);
        push_escaped(&mut s, &self.program_name);
        s.push_str(r#"" resultadoEjecucion=""#);
        s.push_str(status(r.status)?);
        s.push_str(r#"">"#);
        Self::fields(
            flags,
            &mut s,
            &Capture {
                position: w.karel_pos(),
                direction: w.karel_dir(),
                bag: w.karel_bag(),
                counters: r.counters,
            },
        );
        if !r.captures.is_empty() {
            s.push_str("<snapshots>");
            for (i, c) in r.captures.iter().enumerate() {
                s.push_str(r#"<snapshot id=""#);
                push_u64(&mut s, i as u64);
                s.push_str(r#"">"#);
                Self::fields(flags, &mut s, c);
                s.push_str("</snapshot>");
            }
            s.push_str("</snapshots>");
        }
        s.push_str("</programa></programas></resultados>");
        Ok(s)
    }

    fn fields(flags: u16, s: &mut String, f: &Capture) {
        if flags & (DUMP_POSICION | DUMP_ORIENTACION | DUMP_MOCHILA) != 0 {
            s.push_str("<karel");
            if flags & DUMP_POSICION != 0 {
                s.push_str(r#" x=""#);
                push_u32(s, f.position.x);
                s.push_str(r#"" y=""#);
                push_u32(s, f.position.y);
                s.push('"');
            }
            if flags & DUMP_ORIENTACION != 0 {
                s.push_str(r#" direccion=""#);
                s.push_str(dir(f.direction));
                s.push('"');
            }
            if flags & DUMP_MOCHILA != 0 {
                s.push_str(r#" mochila=""#);
                push_amount(s, f.bag);
                s.push('"');
            }
            s.push_str("/>");
        }
        if flags & (DUMP_AVANZA | DUMP_GIRA | DUMP_COGE | DUMP_DEJA) != 0 {
            let c = &f.counters;
            s.push_str("<instrucciones");
            for (bit, name, n) in [
                (DUMP_AVANZA, r#" avanza=""#, c.moves),
                (DUMP_GIRA, r#" gira_izquierda=""#, c.turns),
                (DUMP_COGE, r#" coge_zumbador=""#, c.picks),
                (DUMP_DEJA, r#" deja_zumbador=""#, c.puts),
            ] {
                if flags & bit != 0 {
                    s.push_str(name);
                    push_u64(s, n);
                    s.push('"');
                }
            }
            s.push_str("/>");
        }
    }

    pub fn matches(&self, r: &Report, expected: &str) -> Result<bool> {
        Ok(parse_output(&self.output(r)?)? == parse_output(expected)?)
    }
}

fn status(st: Status) -> Result<&'static str> {
    use Fault::*;
    use RuntimeErrorKind::*;
    Ok(match st {
        Status::Running => return Err("unfinished execution".into()),
        Status::Finished => "FIN PROGRAMA",
        Status::Failed(f) => match f {
            Action(BlockedByBorder | BlockedByWall | InvalidCoordinate) => "MOVIMIENTO INVALIDO",
            Action(EmptyBeeperCell) => "ZUMBADOR INVALIDO MUNDO",
            Action(EmptyBeeperBag) => "ZUMBADOR INVALIDO MOCHILA",
            Action(BeeperOverflow) => "DEMASIADOS ZUMBADORES (MUNDO)",
            Action(BagOverflow) => "DEMASIADOS ZUMBADORES (MOCHILA)",
            Overflow => "INTEGER OVERFLOW",
            Underflow => "INTEGER UNDERFLOW",
            Stack => "STACK OVERFLOW",
            Memory => "LIMITE DE MEMORIA DEL STACK",
            Arguments => "LIMITE DE LONGITUD DE LLAMADA",
            Instructions => "LIMITE DE INSTRUCCIONES GENERAL",
            Moves => "LIMITE DE INSTRUCCIONES AVANZA",
            Turns => "LIMITE DE INSTRUCCIONES IZQUIERDA",
            Picks => "LIMITE DE INSTRUCCIONES COGE_ZUMBADOR",
            Puts => "LIMITE DE INSTRUCCIONES DEJA_ZUMBADOR",
            Operations | Values | Snapshots => {
                return Err(format!("local resource budget exhausted: {f:?}"));
            }
        },
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct Output {
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<Output>,
}

fn cmp_output(a: &Output, b: &Output) -> Ordering {
    a.name
        .cmp(&b.name)
        .then_with(|| a.attrs.cmp(&b.attrs))
        .then_with(|| a.text.cmp(&b.text))
        .then_with(|| {
            for (x, y) in a.children.iter().zip(&b.children) {
                let o = cmp_output(x, y);
                if o != Ordering::Equal {
                    return o;
                }
            }
            a.children.len().cmp(&b.children.len())
        })
}

fn normalize_ws(raw: &str) -> String {
    let mut text = String::new();
    for word in raw.split_whitespace() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}

pub fn parse_output(s: &str) -> Result<Output> {
    fn element(n: Node<'_, '_>, d: u8) -> Result<Output> {
        // Output keys are local names. Never collapse two distinct XML
        // names into the same key when comparing a grading result.
        if n.tag_name().namespace().is_some() || n.attributes().any(|a| a.namespace().is_some()) {
            return Err("qualified output names are unsupported".into());
        }
        if d > 8 {
            return Err("invalid output nesting".into());
        }
        let mut children: Vec<_> = n
            .children()
            .filter(Node::is_element)
            .map(|c| element(c, d + 1))
            .collect::<Result<_>>()?;
        children.sort_by(cmp_output);
        let mut text_nodes = n
            .children()
            .filter_map(|c| c.is_text().then(|| c.text()).flatten());
        let text = match (text_nodes.next(), text_nodes.next()) {
            (None, _) => String::new(),
            (Some(first), None) => normalize_ws(first),
            (Some(first), Some(second)) => {
                let mut joined = String::with_capacity(first.len() + second.len());
                joined.push_str(first);
                joined.push_str(second);
                for more in text_nodes {
                    joined.push_str(more);
                }
                normalize_ws(&joined)
            }
        };
        Ok(Output {
            name: n.tag_name().name().into(),
            attrs: n
                .attributes()
                .map(|a| (a.name().into(), a.value().into()))
                .collect(),
            text,
            children,
        })
    }
    let tree = doc(s)?;
    let root = tree.root_element();
    if !root.has_tag_name("resultados") {
        return Err("expected resultados".into());
    }
    let p = only(only(root, "programas")?, "programa")?;
    attr(p, "resultadoEjecucion")?;
    element(root, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = include_str!("../../../../fixtures/competition/recursion.in");

    #[test]
    fn large_sparse_worlds_keep_full_coordinates_and_bilateral_walls() {
        let xml = r#"<ejecucion version="1.1"><mundos>
            <mundo ancho="66015" alto="66016">
                <pared x1="66014" y1="66016" y2="66015"/>
                <pared x1="66015" y1="66015" x2="0"/>
                <monton x="66015" y="66015" zumbadores="1"/>
                <posicionDump x="66015" y="66015"/>
            </mundo></mundos><programas>
                <programa xKarel="66014" yKarel="66015" direccionKarel="ESTE" mochilaKarel="0">
                    <despliega tipo="UNIVERSO"/>
                </programa>
            </programas></ejecucion>"#;
        let Ok(case) = read_fast(xml, true) else {
            panic!("large map was not accepted by the XML scanner");
        };
        assert_eq!(case, read_dom(xml, true).unwrap());
        assert_eq!(case, input_from_reader(xml.as_bytes()).unwrap());
        let rendered = case.to_xml();
        assert_eq!(rendered.matches("<pared ").count(), 2);
        assert_eq!(case, input_strict(&rendered).unwrap());
        assert!(
            case.world
                .is_blocked(Coord::new(66014, 66016), Direction::East)
        );
        assert!(
            case.world
                .is_blocked(Coord::new(66015, 66016), Direction::West)
        );
        assert!(
            case.world
                .is_blocked(Coord::new(66015, 66015), Direction::North)
        );
        assert!(
            case.world
                .is_blocked(Coord::new(66015, 66016), Direction::South)
        );
        let code = compile(
            "class program{program(){move();pickbeeper();putbeeper();turnoff();}}",
            Dialect::Java,
        )
        .unwrap();
        let report = code.run(case.world.clone(), case.budget);
        assert_eq!(report.status, Status::Finished);
        assert_eq!(report.world.karel_pos(), Coord::new(66015, 66015));
        let output = case.output(&report).unwrap();
        assert!(output.contains("(66015) 1 "));
        assert!(case.matches(&report, &output).unwrap());

        let oversized = xml.replace("66016", "100001");
        assert!(read_fast(&oversized, true).is_err());
        assert!(read_dom(&oversized, true).is_err());
    }

    #[test]
    fn xml_wall_budget_counts_overlapping_segments_and_ignores_perimeter() {
        let mut world = World::new_with_bounds(
            WORLD_BOUNDS.max_width,
            2,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
            WORLD_BOUNDS,
        )
        .unwrap();
        let mut remaining = 4;
        let segment_end = Some(b"4".as_slice());
        add_wall_segment(
            &mut world,
            &mut remaining,
            Some(b"0"),
            Some(b"0"),
            segment_end,
            None,
        )
        .unwrap();
        assert_eq!(remaining, 4);
        add_wall_segment(
            &mut world,
            &mut remaining,
            Some(b"0"),
            Some(b"1"),
            segment_end,
            None,
        )
        .unwrap();
        assert_eq!(remaining, 0);
        assert_eq!(world.all_walls().len(), 4);
        assert_eq!(
            add_wall_segment(
                &mut world,
                &mut remaining,
                Some(b"0"),
                Some(b"1"),
                segment_end,
                None
            ),
            Err("too many expanded wall edges".into()),
        );
        assert_eq!(world.all_walls().len(), 4);
    }

    #[test]
    fn xml_reader_does_not_read_past_the_size_limit() {
        struct Spaces(usize);
        impl Read for Spaces {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                self.0 += out.len();
                assert!(self.0 <= MAX_XML_BYTES + 1);
                out.fill(b' ');
                Ok(out.len())
            }
        }
        let mut spaces = Spaces(0);
        assert_eq!(input_from_reader(&mut spaces), Err("XML too large".into()));
        assert_eq!(spaces.0, MAX_XML_BYTES + 1);
    }

    fn assert_fast_matches_dom(xml: &str, expect_fast_hit: bool) {
        for strict in [false, true] {
            let fast = read_fast(xml, strict);
            let dom = read_dom(xml, strict);
            match (fast, dom) {
                (Ok(a), Ok(b)) => {
                    assert!(expect_fast_hit, "expected fallback for {xml:?}");
                    assert_eq!(a, b);
                }
                (Err(FastErr::Invalid(_)), Err(_)) => {}
                (Err(FastErr::Fallback), _) => {
                    assert!(!expect_fast_hit, "unexpected fallback for {xml:?}");
                }
                (Ok(_), Err(e)) => panic!("fast accepted invalid XML (dom err: {e}): {xml:?}"),
                (Err(FastErr::Invalid(e)), Ok(_)) => {
                    panic!("fast rejected valid XML (fast err: {e}): {xml:?}")
                }
            }
        }
    }

    #[test]
    fn fast_path_hits_and_matches_dom() {
        assert_fast_matches_dom(BASE, true);
        let roundtrip = input(BASE).unwrap().to_xml();
        assert_fast_matches_dom(&roundtrip, true);

        let reordered = r#"
        <ejecucion version = '1.0'>
          <programas tipoEjecucion="CONTINUA">
            <programa xkarel="2" yKarel="3" direccionKarel="SUR" mochilaKarel="INFINITO" mundodeejecucion="m1">
              <despliega tipo="mundo"></despliega>
              <despliega tipo="POSICION" > </despliega>
            </programa>
          </programas>
          <mundos>
            <mundo nombre="m1" ancho="5" alto="5">
              <monton x="1" y="1" zumbadores="4"></monton>
              <pared x1="1" y1="0" Y2="2"></pared>
              <posicionDump x="1" y="1"></posicionDump>
              <posicionDump x="99" y="99"/>
            </mundo>
          </mundos>
          <condiciones instruccionesMaximasAEjecutar="500" longitudStack="10">
            <comando nombre="AVANZA" maximoNumeroDeEjecuciones="7"></comando>
            <comando nombre="GIRA_IZQUIERDA" maximoNumeroDeEjecuciones="-1"/>
          </condiciones>
        </ejecucion>
        "#;
        assert_fast_matches_dom(reordered, true);

        // Distinct mixed-case attributes (XML-legal; first attribute wins).
        let mixed_dup = BASE.replace(r#"y2="1""#, r#"y2="1" Y2="2""#);
        assert_fast_matches_dom(&mixed_dup, true);
    }

    #[test]
    fn fallback_cases_match_dom() {
        let prolog = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{BASE}");
        assert_fast_matches_dom(&prolog, false);

        let bom = format!("\u{FEFF}{BASE}");
        assert_fast_matches_dom(&bom, false);

        let comment = BASE.replace("<mundos>", "<!-- world section --><mundos>");
        assert_fast_matches_dom(&comment, false);

        let entity = BASE.replace("pasillo", "a&amp;b");
        assert_fast_matches_dom(&entity, false);

        let unicode = BASE.replace("pasillo", "espa\u{00f1}a");
        assert_fast_matches_dom(&unicode, false);

        // Many legacy lowercase attributes on <programa> spill past fast extra slots to DOM.
        let all_lower = BASE
            .replace("xKarel", "xkarel")
            .replace("yKarel", "ykarel")
            .replace("direccionKarel", "direccionkarel")
            .replace("mochilaKarel", "mochilakarel")
            .replace("mundoDeEjecucion", "mundodeejecucion");
        assert_fast_matches_dom(&all_lower, false);
        assert_eq!(input(&all_lower).unwrap(), input(BASE).unwrap());

        // Default xmlns is stripped from Node::attributes() by roxmltree, so fallback accepts it.
        let ns_cond = BASE.replace(
            "<condiciones ",
            "<condiciones xmlns=\"http://example.com\" ",
        );
        assert_fast_matches_dom(&ns_cond, false);
        assert_eq!(input(&ns_cond).unwrap(), input(BASE).unwrap());

        let ns_cond_bad = BASE.replace(
            "<condiciones ",
            "<condiciones xmlns=\"http://example.com\" unknown=\"bad\" ",
        );
        assert_fast_matches_dom(&ns_cond_bad, false);
        assert!(input(&ns_cond_bad).is_err());

        let ns_root = BASE.replace("<ejecucion ", "<ejecucion xmlns=\"http://example.com\" ");
        assert_fast_matches_dom(&ns_root, false);
        assert_eq!(input(&ns_root).unwrap(), input(BASE).unwrap());

        let dtd = format!("<!DOCTYPE ejecucion>\n{BASE}");
        assert_fast_matches_dom(&dtd, false);
        assert!(input(&dtd).is_err());

        let extra_sibling = BASE.replace("<mundos>", "<nota/><mundos>");
        assert_fast_matches_dom(&extra_sibling, false);
        assert!(input(&extra_sibling).is_ok());
    }

    #[test]
    fn malformed_and_duplicate_attrs_rejected() {
        for bad in [
            BASE.replace(r#"x="2""#, r#"x="2" x="3""#),
            BASE.replace(r#"y2="1""#, r#"Y2="1" Y2="2""#),
            BASE.replace(r#"x="2" y="1""#, r#"x="2"y="1""#),
            BASE.replace(r#"version="1.1""#, r#"version="1.1" version="1.1""#),
            BASE.replace(r#"tipo="UNIVERSO""#, r#"tipo="UNIVERSO" tipo="MUNDO""#),
            BASE.replace(
                r#"longitudStack="65000""#,
                r#"longitudStack="1" longitudStack="2""#,
            ),
            BASE.replace("</ejecucion>", "</ejecucion>trailing"),
            BASE.replace(
                r#"<monton x="2" y="1" zumbadores="2"/>"#,
                r#"<monton x="2" y="1" zumbadores="2"></pared>"#,
            ),
            BASE.replace("pasillo", "bad<name"),
            BASE.replace(
                r#"mundoDeEjecucion="pasillo""#,
                r#"mundodeejecucion="otro""#,
            ),
            format!("{BASE}<extra/>"),
        ] {
            assert!(
                input(&bad).is_err(),
                "expected error for malformed XML: {bad}"
            );
            assert!(read_dom(&bad, false).is_err());
        }
    }

    #[test]
    fn nodes_limit_matches_roxmltree_exact_boundary() {
        // 1 (Root) + 1 (ejecucion) + 1 (mundos) + 1 (mundo) + N (posicionDump)
        // + 1 (programas) + 1 (programa) = 6 + N nodes (no interior whitespace).
        let make = |n: usize| {
            let mut s = String::with_capacity(200 + n * 29);
            s.push_str(r#"<ejecucion><mundos><mundo ancho="5" alto="5">"#);
            for _ in 0..n {
                s.push_str(r#"<posicionDump x="1" y="1"/>"#);
            }
            s.push_str(
                r#"</mundo></mundos><programas><programa xKarel="1" yKarel="1" direccionKarel="ESTE" mochilaKarel="0"/></programas></ejecucion>"#,
            );
            s
        };
        let at_limit = make((NODES_LIMIT - 6) as usize);
        assert!(read_fast(&at_limit, false).is_ok());
        assert!(read_dom(&at_limit, false).is_ok());

        let over_limit = make((NODES_LIMIT - 5) as usize);
        assert!(matches!(
            read_fast(&over_limit, false),
            Err(FastErr::Invalid(_))
        ));
        assert!(read_dom(&over_limit, false).is_err());
    }
}

#[cfg(test)]
#[path = "../../tests/internal/xml.rs"]
mod acceptance;
