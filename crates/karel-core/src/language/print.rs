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
            || keyword_id(&word).is_some()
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
    zero_arg_fns: BTreeSet<&'a str>,
    params: &'a [String],
}
impl<'a> Printer<'a> {
    fn is_zero_arg_call(&self, name: &str) -> bool {
        self.java && !self.params.iter().any(|p| p == name) && self.zero_arg_fns.contains(name)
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
        match e {
            Expr::Number(n) => n.to_string(),
            Expr::Name(name) => {
                let mut s = self.name(name);
                if self.is_zero_arg_call(name) {
                    s.push_str("()");
                }
                s
            }
            Expr::Apply(name, args) => {
                let op = self.name(name);
                let values = args.iter().map(|e| self.expr(e)).collect::<Vec<_>>();
                match (name.as_str(), values.as_slice()) {
                    ("!", [a]) => format!("{op} ({a})"),
                    ("==" | "&&" | "||" | "<" | "<=", [a, b]) => format!("({a} {op} {b})"),
                    (_, []) if !self.java => op,
                    _ => format!("{}({})", op, values.join(", ")),
                }
            }
        }
    }
    fn line(&mut self, level: usize, text: &str) {
        let _ = writeln!(self.s, "{:width$}{text}", "", width = 4 * level);
    }
    fn block(&mut self, body: &Block, d: usize) {
        for st in body {
            match &st.kind {
                Kind::If(e, yes, _) | Kind::While(e, yes) | Kind::Repeat(e, yes) => {
                    let (name, link) = match st.kind {
                        Kind::If(..) => ("if", "entonces"),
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
                    if let Kind::If(_, _, other) = &st.kind
                        && !other.is_empty()
                    {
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
    Ok(render(m, dialect))
}
/// A validated source and its linked code, kept together for repeated rendering.
pub struct CheckedModule {
    module: Module,
    code: Code,
}
impl CheckedModule {
    pub fn new(module: Module) -> Result<Self, Diagnostic> {
        let code = module.compile()?;
        Ok(Self { module, code })
    }
    pub fn module(&self) -> &Module {
        &self.module
    }
    pub fn code(&self) -> &Code {
        &self.code
    }
    pub fn render(&self, dialect: Dialect) -> String {
        render(&self.module, dialect)
    }
}
fn render(m: &Module, dialect: Dialect) -> String {
    let java = dialect == Dialect::Java;
    let mut p = Printer {
        s: String::new(),
        java,
        aliases: if java { BTreeMap::new() } else { aliases(m) },
        zero_arg_fns: if java {
            m.functions
                .iter()
                .filter(|f| f.params.is_empty())
                .map(|f| f.name.as_str())
                .collect()
        } else {
            BTreeSet::new()
        },
        params: &[],
    };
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
                    .map(|id| p.name(id))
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
    p.s
}
