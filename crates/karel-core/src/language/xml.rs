//! Single-world, single-program OMI input and selected-output evaluation.
use super::*;
use crate::{BeeperCount, Coord, Direction, RuntimeErrorKind, WallSide, World, WorldBounds};
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};
type Result<T> = std::result::Result<T, String>;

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
    if s.len() > 16 * 1024 * 1024 {
        return Err("XML too large".into());
    }
    Document::parse_with_options(
        s,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 300_000,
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
fn attr<'a>(n: Node<'a, '_>, s: &str) -> Result<&'a str> {
    n.attributes()
        .find(|a| a.name().eq_ignore_ascii_case(s))
        .map(|a| a.value())
        .ok_or_else(|| format!("missing {s}"))
}
fn num(n: Node<'_, '_>, s: &str) -> Result<u32> {
    attr(n, s)?.parse().map_err(|_| format!("invalid {s}"))
}
fn count(s: &str) -> Result<BeeperCount> {
    if s == "INFINITO" {
        return Ok(BeeperCount::Infinite);
    }
    s.parse::<u32>()
        .ok()
        .filter(|&n| n <= MAX as u32)
        .map(BeeperCount::Finite)
        .ok_or_else(|| "invalid beeper count".into())
}
struct Amount(BeeperCount);
impl std::fmt::Display for Amount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            BeeperCount::Finite(n) => write!(f, "{n}"),
            BeeperCount::Infinite => f.write_str("INFINITO"),
        }
    }
}
fn dir(d: Direction) -> &'static str {
    match d {
        Direction::North => "NORTE",
        Direction::South => "SUR",
        Direction::West => "OESTE",
        Direction::East => "ESTE",
    }
}
fn escape(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains(['&', '"', '<', '>']) {
        return s.into();
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out.into()
}
const ACTIONS: [&str; 4] = ["AVANZA", "GIRA_IZQUIERDA", "COGE_ZUMBADOR", "DEJA_ZUMBADOR"];
fn limits(n: Node<'_, '_>) -> Result<Budget> {
    let mut b = Budget::default();
    for a in n.attributes() {
        let val = || {
            a.value()
                .parse()
                .map_err(|_| format!("bad limit {}", a.name()))
        };
        match a.name() {
            "instruccionesMaximasAEjecutar" => {
                b.instructions = a.value().parse().map_err(|_| "bad instruction limit")?
            }
            "longitudStack" => b.depth = val()?,
            "memoriaStack" => b.memory = val()?,
            "llamadaMaxima" => b.arguments = val()?,
            _ => return Err(format!("unknown limit {}", a.name())),
        }
    }
    for c in n.children().filter(Node::is_element) {
        if !c.has_tag_name("comando") {
            return Err("expected comando".into());
        }
        let name = attr(c, "nombre")?;
        let i = ACTIONS
            .iter()
            .position(|x| *x == name)
            .ok_or("unknown command")?;
        let val = attr(c, "maximoNumeroDeEjecuciones")?;
        let val = if val == "-1" {
            u64::MAX
        } else {
            val.parse().map_err(|_| "bad command limit")?
        };
        *[&mut b.moves, &mut b.turns, &mut b.picks, &mut b.puts][i] = val;
    }
    Ok(b)
}
fn wall(w: &mut World, n: Node<'_, '_>) -> Result<()> {
    let x = num(n, "x1")?;
    let y = num(n, "y1")?;
    let endpoint = |key: &str| {
        n.attributes()
            .find(|a| a.name().eq_ignore_ascii_case(key))
            .map(|a| {
                a.value()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid {key}"))
            })
            .transpose()
    };
    let (x2, y2) = match (endpoint("x2")?, endpoint("y2")?) {
        (None, None) => return Err("missing wall end".into()),
        (a, b) => (a.unwrap_or(x), b.unwrap_or(y)),
    };
    if x.max(x2) > w.width() || y.max(y2) > w.height() || (x == x2) == (y == y2) {
        return Err("invalid wall".into());
    }
    if x == x2 {
        if x == 0 || x == w.width() {
            return Ok(());
        }
        for row in y.min(y2) + 1..=y.max(y2) {
            w.add_wall(Coord::new(x, row), Direction::East)
                .map_err(|e| e.to_string())?
        }
    } else {
        if y == 0 || y == w.height() {
            return Ok(());
        }
        for col in x.min(x2) + 1..=x.max(x2) {
            w.add_wall(Coord::new(col, y), Direction::North)
                .map_err(|e| e.to_string())?
        }
    }
    Ok(())
}
/// ReKarel ignores stale piles and dump selectors after a resize.
pub fn input(s: &str) -> Result<Case> {
    read(s, false)
}
/// For authoring: report out-of-bounds coordinates instead of clipping them.
pub fn input_strict(s: &str) -> Result<Case> {
    read(s, true)
}
fn read(s: &str, strict: bool) -> Result<Case> {
    let tree = doc(s)?;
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
    if p.attribute("mundoDeEjecucion")
        .is_some_and(|v| v != world_name)
    {
        return Err("unknown world".into());
    }
    let direction = match attr(p, "direccionKarel")? {
        "NORTE" => Direction::North,
        "SUR" => Direction::South,
        "ESTE" => Direction::East,
        "OESTE" => Direction::West,
        _ => return Err("invalid direction".into()),
    };
    let mut w = World::new_with_bounds(
        num(m, "ancho")?,
        num(m, "alto")?,
        Coord::new(num(p, "xKarel")?, num(p, "yKarel")?),
        direction,
        count(attr(p, "mochilaKarel")?)?,
        WorldBounds {
            max_width: 1000,
            max_height: 1000,
        },
    )
    .map_err(|e| e.to_string())?;
    let mut cells = BTreeSet::new();
    let mut dumps = BTreeSet::new();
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
                    w.set_beepers(c, count(attr(n, "zumbadores")?)?)
                        .map_err(|e| e.to_string())?
                } else {
                    cells.insert(c);
                }
            }
            "pared" => wall(&mut w, n)?,
            name => return Err(format!("unsupported world element {name}")),
        }
    }
    for d in p.children().filter(Node::is_element) {
        if !d.has_tag_name("despliega") {
            return Err("expected despliega".into());
        }
        let tag = attr(d, "tipo")?.to_ascii_uppercase();
        if !ACTIONS.contains(&tag.as_str())
            && !matches!(
                tag.as_str(),
                "MUNDO" | "UNIVERSO" | "POSICION" | "ORIENTACION" | "MOCHILA" | "INSTRUCCIONES"
            )
        {
            return Err(format!("unknown dump {tag}"));
        }
        dumps.insert(tag);
    }
    let budget = if root.children().any(|n| n.has_tag_name("condiciones")) {
        limits(only(root, "condiciones")?)?
    } else {
        Budget::default()
    };
    Ok(Case {
        world: w,
        budget,
        world_name: world_name.into(),
        program_name: p.attribute("nombre").unwrap_or("p1").into(),
        version: version.into(),
        dumps,
        cells,
    })
}
impl Case {
    pub fn to_xml(&self) -> String {
        let w = &self.world;
        let b = &self.budget;
        let mut s = format!(
            r#"<ejecucion version="{}"><condiciones instruccionesMaximasAEjecutar="{}" longitudStack="{}" memoriaStack="{}" llamadaMaxima="{}">"#,
            escape(&self.version),
            b.instructions,
            b.depth,
            b.memory,
            b.arguments
        );
        for (name, n) in ACTIONS.iter().zip([b.moves, b.turns, b.picks, b.puts]) {
            if n != u64::MAX {
                let _ = write!(
                    s,
                    r#"<comando nombre="{name}" maximoNumeroDeEjecuciones="{n}"/>"#
                );
            }
        }
        let _ = write!(
            s,
            r#"</condiciones><mundos><mundo nombre="{}" ancho="{}" alto="{}">"#,
            escape(&self.world_name),
            w.width(),
            w.height()
        );
        for (c, n) in w.all_beepers() {
            let _ = write!(
                s,
                r#"<monton x="{}" y="{}" zumbadores="{}"/>"#,
                c.x,
                c.y,
                Amount(*n)
            );
        }
        for edge in w.all_walls() {
            let Coord { x, y } = edge.coord;
            match edge.side {
                WallSide::East => {
                    let _ = write!(s, r#"<pared x1="{x}" y1="{}" y2="{y}"/>"#, y - 1);
                }
                WallSide::North => {
                    let _ = write!(s, r#"<pared x1="{}" y1="{y}" x2="{x}"/>"#, x - 1);
                }
            }
        }
        for c in &self.cells {
            let _ = write!(s, r#"<posicionDump x="{}" y="{}"/>"#, c.x, c.y);
        }
        let _ = write!(
            s,
            r#"</mundo></mundos><programas tipoEjecucion="CONTINUA" intruccionesCambioContexto="1" milisegundosParaPasoAutomatico="0"><programa nombre="{}" ruta="{{$2$}}" mundoDeEjecucion="{}" xKarel="{}" yKarel="{}" direccionKarel="{}" mochilaKarel="{}">"#,
            escape(&self.program_name),
            escape(&self.world_name),
            w.karel_pos().x,
            w.karel_pos().y,
            dir(w.karel_dir()),
            Amount(w.karel_bag())
        );
        for t in &self.dumps {
            let _ = write!(s, r#"<despliega tipo="{}"/>"#, escape(t));
        }
        s.push_str("</programa></programas></ejecucion>");
        s
    }
    pub fn output(&self, r: &Report) -> Result<String> {
        let mut s = String::with_capacity(512);
        s.push_str("<resultados>");
        let w = &r.world;
        if self.dumps.contains("MUNDO") || self.dumps.contains("UNIVERSO") {
            let all = self.dumps.contains("UNIVERSO");
            let _ = write!(
                s,
                r#"<mundos><mundo nombre="{}">"#,
                escape(&self.world_name)
            );
            // Iterate only selected cells or occupied cells, then sort by row.
            let mut rows = BTreeMap::<u32, Vec<(u32, BeeperCount)>>::new();
            if all {
                for (c, n) in w.all_beepers() {
                    rows.entry(c.y).or_default().push((c.x, *n))
                }
            } else {
                for c in &self.cells {
                    rows.entry(c.y)
                        .or_default()
                        .push((c.x, w.beepers_at(*c).map_err(|e| e.to_string())?))
                }
            }
            for (y, row) in rows.iter().rev() {
                let mut prev = None;
                let mut text = String::new();
                for &(x, n) in row {
                    if n.is_zero() {
                        prev = None;
                        continue;
                    }
                    if prev.is_none() || all && prev != Some(x - 1) {
                        let _ = write!(text, "({x}) ");
                    }
                    let mut val = n.as_finite().unwrap_or(65535);
                    if self.version == "1.0" {
                        val &= 65535
                    }
                    let _ = write!(text, "{val} ");
                    prev = Some(x);
                }
                if !text.is_empty() {
                    let _ = write!(
                        s,
                        r#"<linea fila="{y}" compresionDeCeros="true">{text}</linea>"#
                    );
                }
            }
            s.push_str("</mundo></mundos>");
        }
        let _ = write!(
            s,
            r#"<programas><programa nombre="{}" resultadoEjecucion="{}">"#,
            escape(&self.program_name),
            status(r.status)?
        );
        self.fields(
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
                let _ = write!(s, r#"<snapshot id="{i}">"#);
                self.fields(&mut s, c);
                s.push_str("</snapshot>");
            }
            s.push_str("</snapshots>");
        }
        s.push_str("</programa></programas></resultados>");
        Ok(s)
    }
    fn fields(&self, s: &mut String, f: &Capture) {
        let d = &self.dumps;
        let pos = d.contains("POSICION");
        let dir_on = d.contains("ORIENTACION");
        let bag = d.contains("MOCHILA");
        if pos || dir_on || bag {
            s.push_str("<karel");
            if pos {
                let _ = write!(s, r#" x="{}" y="{}""#, f.position.x, f.position.y);
            }
            if dir_on {
                let _ = write!(s, r#" direccion="{}""#, dir(f.direction));
            }
            if bag {
                let _ = write!(s, r#" mochila="{}""#, Amount(f.bag));
            }
            s.push_str("/>");
        }
        let c = &f.counters;
        let mut opened = false;
        for (key, (attr, n)) in ACTIONS.iter().zip([
            ("avanza", c.moves),
            ("gira_izquierda", c.turns),
            ("coge_zumbador", c.picks),
            ("deja_zumbador", c.puts),
        ]) {
            if d.contains(*key) {
                if !opened {
                    s.push_str("<instrucciones");
                    opened = true
                }
                let _ = write!(s, r#" {attr}="{n}""#);
            }
        }
        if opened {
            s.push_str("/>")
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
pub fn parse_output(s: &str) -> Result<Output> {
    fn element(n: Node<'_, '_>, d: u8) -> Result<Output> {
        if d > 8 {
            return Err("invalid output nesting".into());
        }
        let mut children: Vec<_> = n
            .children()
            .filter(Node::is_element)
            .map(|c| element(c, d + 1))
            .collect::<Result<_>>()?;
        children.sort_by(|a, b| (&a.name, &a.attrs).cmp(&(&b.name, &b.attrs)));
        Ok(Output {
            name: n.tag_name().name().into(),
            attrs: n
                .attributes()
                .map(|a| (a.name().into(), a.value().into()))
                .collect(),
            text: n
                .text()
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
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
