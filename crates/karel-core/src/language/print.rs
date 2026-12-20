use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};
// Pascal folds case and reserves names such as y or regresa. Allocate
// consistent spellings for declarations, calls and parameter references.
fn aliases(m: &Module) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    let mut used = BTreeSet::new();
    for id in m
        .functions
        .iter()
        .flat_map(|f| std::iter::once(&f.name).chain(f.params.iter()))
    {
        if names.contains_key(id) {
            continue;
        }
        let folded = id.to_lowercase();
        let word = parse::pascal(id);
        let reserved = word != folded
            || compile::check_name(&folded, 0).is_err()
            || matches!(
                word.as_ref(),
                "inicio"
                    | "fin"
                    | "iniciar-programa"
                    | "inicia-ejecucion"
                    | "termina-ejecucion"
                    | "finalizar-programa"
                    | "define"
                    | "define-nueva-instruccion"
                    | "define-condicion"
                    | "define-calculo"
                    | "define-prototipo-instruccion"
                    | "define-prototipo-condicion"
                    | "define-prototipo-calculo"
                    | "int"
                    | "bool"
                    | "void"
                    | "import"
                    | "class"
                    | "program"
                    | "como"
                    | "usa"
                    | "si-no"
                    | "entonces"
                    | "hacer"
                    | "veces"
            );
        let alias = if reserved || !used.insert(folded) {
            let mut n = names.len();
            loop {
                let fresh = format!("karel_id_{n}");
                if used.insert(fresh.clone()) {
                    break fresh;
                }
                n += 1;
            }
        } else {
            id.clone()
        };
        names.insert(id.clone(), alias);
    }
    names
}
struct Printer<'a> {
    s: String,
    java: bool,
    aliases: BTreeMap<String, String>,
    functions: BTreeMap<&'a str, usize>,
    params: &'a [String],
    param_aliases: BTreeMap<&'a str, String>,
}
impl<'a> Printer<'a> {
    fn parameter(&self, name: &str) -> String {
        self.param_aliases
            .get(name)
            .cloned()
            .unwrap_or_else(|| self.name(name))
    }
    fn name(&self, x: &str) -> String {
        if self.java {
            return x.to_owned();
        }
        if let Some(alias) = self.aliases.get(x) {
            return alias.clone();
        }
        to_pascal(x).unwrap_or(x).to_owned()
    }
    fn expr(&self, e: &Expr) -> String {
        self.expression(e, false)
    }
    fn expression(&self, e: &Expr, group_binary: bool) -> String {
        match e {
            Expr::Number(n) => n.to_string(),
            Expr::Name(name) => {
                if self.params.contains(name) {
                    return self.parameter(name);
                }
                let mut s = self.name(name);
                if self.java && self.functions.get(name.as_str()) == Some(&0) {
                    s.push_str("()");
                }
                s
            }
            Expr::Apply(name, args) => {
                let op = self.name(name);
                // Only operators need to group binary operands. Parentheses around
                // a whole expression would consume an extra parser depth level.
                let group = matches!(name.as_str(), "!" | "==" | "&&" | "||" | "<" | "<=");
                let values = args
                    .iter()
                    .map(|e| self.expression(e, group))
                    .collect::<Vec<_>>();
                match (name.as_str(), values.as_slice()) {
                    ("!", [a]) => format!("{op} {a}"),
                    ("==" | "&&" | "||" | "<" | "<=", [a, b]) => {
                        if group_binary {
                            format!("({a} {op} {b})")
                        } else {
                            format!("{a} {op} {b}")
                        }
                    }
                    (_, [])
                        if !self.java
                            || keyword_id(name).is_some_and(|i| (18..=23).contains(&i)) =>
                    {
                        op
                    }
                    _ => format!("{}({})", op, values.join(", ")),
                }
            }
        }
    }
    fn line(&mut self, level: usize, text: &str) {
        let _ = writeln!(self.s, "{:width$}{text}", "", width = 4 * level);
    }
    fn block(&mut self, body: &[Statement], d: usize) {
        for st in body {
            match &st.kind {
                Kind::If(e, yes, _)
                | Kind::IfEmptyElse(e, yes)
                | Kind::While(e, yes)
                | Kind::Repeat(e, yes) => {
                    let (name, link) = match st.kind {
                        Kind::If(..) | Kind::IfEmptyElse(..) => ("if", "entonces"),
                        Kind::While(..) => ("while", "hacer"),
                        _ => ("iterate", "veces"),
                    };
                    let test = self.expr(e);
                    let kw = self.name(name);
                    let header = if self.java {
                        format!("{kw} ({test}) {{")
                    } else {
                        format!("{kw} {test} {link} inicio")
                    };
                    self.line(d, &header);
                    self.block(yes, d + 1);
                    if let Some(other) = st.kind.else_body() {
                        self.line(
                            d,
                            if self.java {
                                "} else {"
                            } else {
                                "fin sino inicio"
                            },
                        );
                        self.block(other, d + 1);
                    }
                    self.line(d, if self.java { "}" } else { "fin;" });
                }
                kind => {
                    let cmd = match kind {
                        Kind::Invoke(e) => {
                            let mut s = self.expr(e);
                            if self.java && matches!(e, Expr::Name(_)) && !s.ends_with("()") {
                                s.push_str("()")
                            }
                            s
                        }
                        Kind::Return(v) => {
                            self.name("return")
                                + &v.as_ref()
                                    .map_or(String::new(), |e| format!(" {}", self.expr(e)))
                        }
                        Kind::Break => self.name("break"),
                        Kind::Continue => self.name("continue"),
                        _ => unreachable!(),
                    };
                    self.line(d, &format!("{cmd};"));
                }
            }
        }
    }
}
pub fn format_source(m: &Module, dialect: Dialect) -> Result<String, Diagnostic> {
    m.compile()?;
    checked_text(m, dialect)
}
/// A validated source and its linked code, kept together for repeated rendering.
pub struct CheckedModule {
    module: Module,
    code: Code,
}
impl CheckedModule {
    pub fn new(module: Module) -> Result<Self, Diagnostic> {
        let code = match module.compile() {
            Ok(value) => value,
            Err(error) => {
                crate::discard::rejected_module(module);
                return Err(error);
            }
        };
        Ok(Self { module, code })
    }
    pub fn module(&self) -> &Module {
        &self.module
    }
    pub fn code(&self) -> &Code {
        &self.code
    }
    /// Use try_render for file export. This method also allows previews
    /// of modules whose textual representation exceeds parser limits.
    pub fn render(&self, dialect: Dialect) -> String {
        render(&self.module, dialect)
    }
    /// Export only if the target dialect can compile this representation.
    pub fn try_render(&self, dialect: Dialect) -> Result<String, Diagnostic> {
        checked_text(&self.module, dialect)
    }
}
fn checked_text(m: &Module, dialect: Dialect) -> Result<String, Diagnostic> {
    let text = render(m, dialect);
    // Pascal calls can gain parentheses in Java, consuming two extra
    // tokens each. Apply the destination's actual limits and type checks.
    compile(&text, dialect)?;
    Ok(text)
}
fn render(m: &Module, dialect: Dialect) -> String {
    let java = dialect == Dialect::Java;
    let mut p = Printer {
        s: String::new(),
        java,
        aliases: if java { BTreeMap::new() } else { aliases(m) },
        functions: m
            .functions
            .iter()
            .map(|f| (f.name.as_str(), f.params.len()))
            .collect(),
        params: &[],
        param_aliases: BTreeMap::new(),
    };
    // ReKarel disallows a parameter with the name of a function. In
    // Pascal, f() also renders as f, which could silently bind to a local.
    // Reserve every rendered name before choosing a fresh parameter alias.
    let mut conflicts = m
        .functions
        .iter()
        .flat_map(|f| &f.params)
        .filter(|name| p.functions.contains_key(name.as_str()))
        .peekable();
    if conflicts.peek().is_some() {
        let mut used: BTreeSet<_> = m
            .functions
            .iter()
            .flat_map(|f| std::iter::once(&f.name).chain(&f.params))
            .map(|id| p.name(id).to_lowercase())
            .collect();
        let mut next = 0;
        for id in conflicts {
            if !p.param_aliases.contains_key(id.as_str()) {
                loop {
                    let alias = format!("karel_arg_{next}");
                    next += 1;
                    if used.insert(alias.clone()) {
                        p.param_aliases.insert(id, alias);
                        break;
                    }
                }
            }
        }
    }
    if m.globals {
        p.line(
            0,
            if java {
                "import rekarel.globals;"
            } else {
                "usa rekarel.globales;"
            },
        )
    }
    if m.debug {
        p.line(
            0,
            if java {
                "import rekarel.debug;"
            } else {
                "usa rekarel.depurar;"
            },
        )
    }
    p.line(
        0,
        if java {
            "class program {"
        } else {
            "iniciar-programa"
        },
    );
    for f in &m.functions {
        let keyword = match (java, f.result) {
            (true, Type::Void) => "void",
            (true, Type::Int) => "int",
            (true, Type::Bool) => "bool",
            (false, Type::Void) => "define-nueva-instruccion",
            (false, Type::Int) => "define-calculo",
            (false, Type::Bool) => "define-condicion",
        };
        let args = if java || !f.params.is_empty() {
            format!(
                "({})",
                f.params
                    .iter()
                    .map(|id| p.parameter(id))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            String::new()
        };
        p.line(
            1,
            &format!(
                "{keyword} {}{args} {}",
                p.name(&f.name),
                if java { "{" } else { "como inicio" }
            ),
        );
        p.params = &f.params;
        p.block(&f.body, 2);
        p.line(1, if java { "}" } else { "fin;" });
    }
    p.params = &[];
    p.line(
        1,
        if java {
            "program() {"
        } else {
            "inicia-ejecucion"
        },
    );
    p.block(&m.main, 2);
    p.line(1, if java { "}" } else { "termina-ejecucion" });
    p.line(0, if java { "}" } else { "finalizar-programa" });
    // Indentation is optional. Keep line boundaries for the debugger.
    if p.s.len() > parse::MAX_SOURCE_BYTES {
        let mut compact = String::new();
        for line in p.s.lines() {
            compact.push_str(line.trim_start());
            compact.push('\n');
        }
        return compact;
    }
    p.s
}
