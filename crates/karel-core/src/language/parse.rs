use super::*;
type Result<T> = std::result::Result<T, Diagnostic>;

use std::borrow::Cow;
pub(super) fn pascal(s: &str) -> Cow<'_, str> {
    if !s.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
        return Cow::Borrowed(s);
    }
    let lower = if s.is_ascii() && !s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.to_lowercase())
    };
    let normalized;
    let word = if lower.is_ascii() {
        lower.as_ref()
    } else {
        normalized = lower
            .chars()
            .map(|c| match c {
                'á' => 'a',
                'é' => 'e',
                'í' => 'i',
                'ó' => 'o',
                'ú' => 'u',
                c => c,
            })
            .collect::<String>();
        normalized.as_str()
    };
    let name = match word {
        "sal-de-instruccion" => "return",
        "si-es-cero" => "iszero",
        "si-no" => "else",
        "u" => "||",
        "e" => "&&",
        "inicia-ejecucion" => "inicia-ejecucion",
        "termina-ejecucion" => "termina-ejecucion",
        "define-nueva-instruccion" => "define-nueva-instruccion",
        "define-calculo" => "define-calculo",
        "define-condicion" => "define-condicion",
        "define-prototipo-instruccion" => "define-prototipo-instruccion",
        "define-prototipo-calculo" => "define-prototipo-calculo",
        "define-prototipo-condicion" => "define-prototipo-condicion",
        _ => match from_pascal(word) {
            Some(name) => name,
            None => return lower,
        },
    };
    Cow::Borrowed(name)
}
#[derive(Clone)]
struct Parser<'a> {
    tail: &'a str,
    current: Cow<'a, str>,
    row: u32,
    remaining: usize,
    java: bool,
}
impl<'a> Parser<'a> {
    fn advance(&mut self) -> Result<Cow<'a, str>> {
        let mut s = self.tail;
        let mut line = self.row;
        let java = self.java;
        while !s.is_empty() {
            let c = s.chars().next().unwrap();
            if c.is_whitespace() || c == '\u{feff}' {
                line += u32::from(c == '\n');
                s = &s[c.len_utf8()..];
                continue;
            }
            if java && s.starts_with("//") {
                s = &s[s.find('\n').unwrap_or(s.len())..];
                continue;
            }
            let comment = if java && s.starts_with("/*") {
                Some((2, "*/"))
            } else if !java && c == '{' {
                Some((1, "}"))
            } else if !java && s.starts_with("(*") {
                Some((2, "*)"))
            } else {
                None
            };
            if let Some((skip, end)) = comment {
                let Some(n) = s[skip..].find(end) else {
                    return err(line, "unterminated comment");
                };
                let n = n + skip + end.len();
                line += s[..n].bytes().filter(|b| *b == b'\n').count() as u32;
                s = &s[n..];
                continue;
            }
            if self.remaining == 0 {
                return err(line, "too many tokens");
            }
            let n = if c.is_alphabetic() || c == '_' {
                s.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                    .unwrap_or(s.len())
            } else if c.is_ascii_digit() {
                s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len())
            } else if ["&&", "||", "==", "<="].iter().any(|p| s.starts_with(p)) {
                2
            } else if "();.,*<".contains(c) || java && "{}!&".contains(c) {
                1
            } else {
                return err(line, format!("invalid symbol {c}"));
            };
            if n > 256 {
                return err(line, "token too long");
            }
            let token = &s[..n];
            let word = if !java {
                pascal(token)
            } else if token == "&" {
                Cow::Borrowed("&&")
            } else {
                Cow::Borrowed(token)
            };
            self.remaining -= 1;
            self.tail = &s[n..];
            self.row = line;
            return Ok(std::mem::replace(&mut self.current, word));
        }
        self.tail = s;
        self.row = line;
        Ok(std::mem::take(&mut self.current))
    }
    fn word(&self) -> &str {
        &self.current
    }
    fn line(&self) -> u32 {
        self.row
    }
    fn take(&mut self, x: &str) -> Result<bool> {
        if self.word() != x {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }
    fn need(&mut self, x: &str) -> Result<()> {
        if self.take(x)? {
            Ok(())
        } else {
            err(self.line(), format!("expected {x}, got {}", self.word()))
        }
    }
    fn take_legacy_void_return(&mut self) -> Result<bool> {
        if !self.java || self.word() != "(" {
            return Ok(false);
        }
        // A parenthesized return expression still belongs to the ordinary
        // expression parser, including any operators after the closing paren.
        let mut after_open = self.clone();
        after_open.advance()?;
        if !after_open.take(")")? {
            return Ok(false);
        }
        *self = after_open;
        Ok(true)
    }
    fn id(&mut self) -> Result<String> {
        if !self
            .word()
            .starts_with(|c: char| c.is_alphabetic() || c == '_')
        {
            return err(self.line(), "expected identifier");
        }
        Ok(self.advance()?.into_owned())
    }
    fn term(&mut self, depth: usize, min: u8) -> Result<Expr> {
        if depth > DEPTH {
            return err(self.line(), "expression too deep");
        }
        let mut left = if self.take("(")? {
            let e = self.term(depth + 1, 0)?;
            self.need(")")?;
            e
        } else if self.take("!")? {
            Expr::Apply("!".into(), vec![self.term(depth + 1, 5)?])
        } else if self.word().starts_with(|c: char| c.is_ascii_digit()) {
            let Ok(n) = self.word().parse() else {
                return err(self.line(), "integer out of range");
            };
            self.advance()?;
            Expr::Number(n)
        } else {
            let name = self.id()?;
            if self.take("(")? {
                let mut args = vec![];
                if !self.take(")")? {
                    loop {
                        args.push(self.term(depth + 1, 0)?);
                        if self.take(")")? {
                            break;
                        }
                        self.need(",")?;
                    }
                }
                Expr::Apply(name, args)
            } else {
                Expr::Name(name)
            }
        };
        let mut chain = depth;
        loop {
            let prec = match self.word() {
                "||" => 1,
                "&&" => 2,
                "==" => 3,
                "<" | "<=" => 4,
                _ => break,
            };
            if prec < min {
                break;
            }
            chain += 1;
            if chain > DEPTH {
                return err(self.line(), "expression too deep");
            }
            let op = self.advance()?.into_owned();
            left = Expr::Apply(op, vec![left, self.term(chain, prec + 1)?]);
        }
        Ok(left)
    }
    fn block(&mut self, end: &str, d: usize) -> Result<Block> {
        let mut out = vec![];
        while !self.take(end)? {
            if self.word().is_empty() {
                return err(self.line(), format!("expected {end}"));
            }
            if self.take(";")? {
                continue;
            }
            self.statement(d, &mut out)?;
        }
        Ok(out)
    }
    fn braced_body(&mut self, d: usize) -> Result<Option<Block>> {
        if self.take(if self.java { "{" } else { "inicio" })? {
            let body = self.block(if self.java { "}" } else { "fin" }, d)?;
            if !self.java {
                self.take(";")?;
            }
            return Ok(Some(body));
        }
        Ok(None)
    }
    fn one(&mut self, d: usize) -> Result<Block> {
        // A braced body already consumes a nesting level at the caller.
        // Formatting a one-statement body with braces must not double it.
        if let Some(body) = self.braced_body(d)? {
            return Ok(body);
        }
        let mut v = Vec::new();
        self.statement(d, &mut v)?;
        Ok(v)
    }
    fn statement(&mut self, d: usize, out: &mut Block) -> Result<()> {
        if d > DEPTH {
            return err(self.line(), "statement too deep");
        }
        let line = self.line();
        if let Some(body) = self.braced_body(d + 1)? {
            out.extend(body);
            return Ok(());
        }
        let kind = if matches!(self.word(), "if" | "while" | "iterate") {
            let kw = self.advance()?;
            if self.java {
                self.need("(")?
            }
            let test = self.term(0, 0)?;
            self.need(if self.java {
                ")"
            } else if kw == "if" {
                "entonces"
            } else if kw == "iterate" {
                "veces"
            } else {
                "hacer"
            })?;
            let body = self.one(d + 1)?;
            match kw.as_ref() {
                "while" => Kind::While(test, body),
                "iterate" => Kind::Repeat(test, body),
                _ if self.take("else")? => {
                    let other = self.one(d + 1)?;
                    if other.is_empty() {
                        Kind::IfEmptyElse(test, body)
                    } else {
                        Kind::If(test, body, other)
                    }
                }
                _ => Kind::If(test, body, vec![]),
            }
        } else {
            let simple = if self.take("break")? {
                Kind::Break
            } else if self.take("continue")? {
                Kind::Continue
            } else if self.take("return")? {
                Kind::Return(
                    if self.word() == ";"
                        || (!self.java
                            && matches!(self.word(), "fin" | "else" | "termina-ejecucion"))
                        || self.take_legacy_void_return()?
                    {
                        None
                    } else {
                        Some(self.term(0, 0)?)
                    },
                )
            } else {
                let call = self.term(0, 0)?;
                if self.java && !matches!(call, Expr::Apply(..)) {
                    return err(line, "expected call with parentheses");
                }
                Kind::Invoke(call)
            };
            if self.java || !matches!(self.word(), "fin" | "else" | "termina-ejecucion") {
                self.need(";")?
            }
            simple
        };
        out.push(Statement { line, kind });
        Ok(())
    }
    fn parameters(&mut self) -> Result<Vec<String>> {
        let mut names = vec![];
        if !self.java && self.word() != "(" {
            return Ok(names);
        }
        self.need("(")?;
        if !self.take(")")? {
            loop {
                names.push(self.id()?);
                if self.take(")")? {
                    break;
                }
                self.need(",")?;
            }
        }
        Ok(names)
    }
}
pub(super) const MAX_SOURCE_BYTES: usize = 2_000_000;
pub fn parse(source: &str, language: Dialect) -> Result<Module> {
    let java = language == Dialect::Java;
    if source.len() > MAX_SOURCE_BYTES {
        return err(1, "source too large");
    }
    let mut p = Parser {
        tail: source,
        current: Cow::Borrowed(""),
        row: 1,
        remaining: NODES * 3,
        java,
    };
    p.advance()?;
    let mut module = Module {
        version: 1,
        globals: false,
        debug: false,
        functions: vec![],
        main: vec![],
    };
    while p.take(if java { "import" } else { "usa" })? {
        p.need("rekarel")?;
        p.need(".")?;
        if p.take("*")? {
            module.globals = true;
            module.debug = true
        } else if p.take(if java { "globals" } else { "globales" })? {
            module.globals = true
        } else if p.take(if java { "debug" } else { "depurar" })? {
            module.debug = true
        } else {
            return err(p.line(), "unknown import");
        }
        p.need(";")?;
    }
    if java {
        p.need("class")?;
        p.need("program")?;
        p.need("{")?
    } else {
        p.need("iniciar-programa")?
    }
    let mut prototypes = std::collections::BTreeMap::new();
    while !p.take(if java { "program" } else { "inicia-ejecucion" })? {
        let line = p.line();
        let tag = p.advance()?;
        let proto = !java && tag.starts_with("define-prototipo-");
        let result = match (java, tag.as_ref()) {
            (_, "define")
            | (true, "void")
            | (false, "define-nueva-instruccion" | "define-prototipo-instruccion") => Type::Void,
            (true, "int") | (false, "define-calculo" | "define-prototipo-calculo") => Type::Int,
            (true, "bool") | (false, "define-condicion" | "define-prototipo-condicion") => {
                Type::Bool
            }
            _ => return err(line, "expected function or main block"),
        };
        let name = p.id()?;
        let params = p.parameters()?;
        if proto {
            p.need(";")?;
            if prototypes
                .insert(name, (params.len(), result, line))
                .is_some()
            {
                return err(line, "duplicate prototype");
            }
            continue;
        }
        if !java {
            p.need("como")?
        } else if p.word() != "{" {
            return err(line, "expected function body");
        }
        let body = p.one(0)?;
        module.functions.push(Function {
            name,
            params,
            result,
            body,
            line,
        });
    }
    if java {
        p.need("(")?;
        p.need(")")?;
        p.need("{")?;
        module.main = p.block("}", 0)?;
        p.need("}")?;
    } else {
        module.main = p.block("termina-ejecucion", 0)?;
        p.need("finalizar-programa")?;
        p.take(";")?;
    }
    if !p.word().is_empty() {
        return err(p.line(), "trailing source");
    }
    if !prototypes.is_empty() {
        for f in &module.functions {
            if let Some(&(arity, result, line)) = prototypes.get(&f.name)
                && (arity != f.params.len() || result != f.result)
            {
                return err(line, format!("prototype signature mismatch: {}", f.name));
            }
        }
    }
    // A prototype may be left unused. Only definitions are linked, so calls
    // to a declaration without a body are still rejected at compile time.
    Ok(module)
}
