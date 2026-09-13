use crate::{InitDiagnosticCode, InitFailure};

const KEYWORDS: &[&str] = &[
    "as",
    "break",
    "const",
    "continue",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "self",
    "Self",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    "async",
    "await",
    "dyn",
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "macro",
    "override",
    "priv",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    "try",
    "macro_rules",
    "union",
];
const CARGO_RESERVED: &[&str] = &["build", "deps", "examples", "incremental", "test"];

pub(crate) fn validate_crate_name(name: &str) -> Result<(), InitFailure> {
    let valid_shape = name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        });
    let lower = name.to_ascii_lowercase();
    let device = matches!(lower.as_str(), "con" | "prn" | "aux" | "nul" | "clock$")
        || (lower.len() == 4
            && (lower.starts_with("com") || lower.starts_with("lpt"))
            && matches!(lower.as_bytes()[3], b'1'..=b'9'));
    if !valid_shape || KEYWORDS.contains(&name) || CARGO_RESERVED.contains(&name) || device {
        return Err(InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            None,
            format!("Invalid Rust crate name {name:?}."),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn accepts_conservative_names_and_rejects_every_reserved_class() {
        for name in ["a", "a0", "a-b", "a_b"] {
            assert!(super::validate_crate_name(name).is_ok(), "rejected {name}");
        }
        for name in [
            "", "A", "0a", "a.b", "a/b", "fn", "async", "abstract", "union", "build", "deps",
            "con", "com1", "lpt9", "clock$",
        ] {
            assert!(super::validate_crate_name(name).is_err(), "accepted {name}");
        }
    }
}
