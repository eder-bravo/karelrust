//! Source nesting and JSON container depth are different quantities.
//! A statement can add four containers and an expression another three.
use super::{DEPTH, Module};
use serde::Deserialize;

impl Module {
    /// Decode an editable v1 module. Linking still checks the language limits.
    pub fn from_json(source: &str) -> Result<Self, String> {
        let mut depth = 0usize;
        let mut deepest = 0;
        let mut quoted = false;
        let mut escaped = false;
        for byte in source.bytes() {
            if escaped {
                escaped = false;
            } else if quoted && byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = !quoted;
            } else if !quoted {
                match byte {
                    b'[' | b'{' => {
                        depth += 1;
                        if depth > 7 * DEPTH + 16 {
                            return Err("module JSON nesting limit exceeded".into());
                        }
                        deepest = deepest.max(depth);
                    }
                    b']' | b'}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        if deepest <= 64 {
            return serde_json::from_str(source).map_err(|e| e.to_string());
        }
        // Do not depend on the caller's (possibly mobile) thread stack.
        // Only relax serde's default 128 after bounding physical nesting.
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, || {
                    let mut de = serde_json::Deserializer::from_str(source);
                    de.disable_recursion_limit();
                    let module = Module::deserialize(&mut de).map_err(|e| e.to_string())?;
                    de.end().map_err(|e| e.to_string())?;
                    Ok(module)
                })
                .map_err(|e| e.to_string())?
                .join()
                .map_err(|_| "module decoding failed".to_owned())?
        })
    }
}
