use handlebars::{handlebars_helper, Handlebars};
use serde_json::json;

pub(crate) const CORE_REVISION: i64 = 1;
pub(crate) const RUST_REVISION: i64 = 1;
pub(crate) const RUST_GITIGNORE_SECTION: &str =
    include_str!("../data/rust/sections/gitignore-rust.hbs");

const PROJECT: &str = include_str!("../data/repofolio/templates/project.toml.hbs");
const README: &str = include_str!("../data/repofolio/templates/README.md.hbs");
const GITIGNORE: &str = include_str!("../data/repofolio/templates/gitignore.hbs");
const GITATTRIBUTES: &str = include_str!("../data/repofolio/templates/gitattributes.hbs");
const EDITORCONFIG: &str = include_str!("../data/repofolio/templates/editorconfig.hbs");
const ROOT_CARGO: &str = include_str!("../data/rust/templates/Cargo.toml.hbs");
const MEMBER_CARGO: &str = include_str!("../data/rust/templates/member-Cargo.toml.hbs");
const CARGO_LOCK: &str = include_str!("../data/rust/templates/Cargo.lock.hbs");
const MAIN_RS: &str = include_str!("../data/rust/templates/main.rs.hbs");
const LIB_RS: &str = include_str!("../data/rust/templates/lib.rs.hbs");
const RUSTFMT: &str = include_str!("../data/rust/templates/rustfmt.toml.hbs");

fn registry() -> Handlebars<'static> {
    handlebars_helper!(toml: |value: str| toml_edit::Value::from(value).to_string());
    let mut registry = Handlebars::new();
    registry.set_strict_mode(true);
    registry.register_escape_fn(handlebars::no_escape);
    registry.register_helper("toml", Box::new(toml));
    registry
}

fn render(template: &str, context: &serde_json::Value) -> Result<String, String> {
    registry()
        .render_template(template, context)
        .map_err(|error| error.to_string())
}

pub(crate) fn render_core_project(name: &str, version: &str) -> Result<String, String> {
    render(PROJECT, &json!({"name": name, "project_version": version}))
}
pub(crate) fn render_readme(name: &str, rust: bool) -> Result<String, String> {
    render(README, &json!({"name": name, "rust": rust}))
}
pub(crate) fn rust_seed(
    crate_name: &str,
    version: &str,
    is_bin: bool,
) -> Result<Vec<(String, String)>, String> {
    let context = json!({"crate_name": crate_name, "project_version": version, "member_path": format!("crates/{crate_name}")});
    let source_path = if is_bin {
        format!("crates/{crate_name}/src/main.rs")
    } else {
        format!("crates/{crate_name}/src/lib.rs")
    };
    let source = if is_bin {
        render(MAIN_RS, &context)?
    } else {
        render(LIB_RS, &context)?
    };
    Ok(vec![
        ("Cargo.toml".into(), render(ROOT_CARGO, &context)?),
        ("Cargo.lock".into(), render(CARGO_LOCK, &context)?),
        (
            format!("crates/{crate_name}/Cargo.toml"),
            render(MEMBER_CARGO, &context)?,
        ),
        (source_path, source),
    ])
}

pub(crate) fn rustfmt() -> &'static str {
    RUSTFMT
}
pub(crate) fn gitignore() -> &'static str {
    GITIGNORE
}
pub(crate) fn gitattributes() -> &'static str {
    GITATTRIBUTES
}
pub(crate) fn editorconfig() -> &'static str {
    EDITORCONFIG
}

#[cfg(test)]
mod tests {
    #[test]
    fn project_template_quotes_toml_and_does_not_html_escape() {
        let rendered = super::render_core_project("io.example.\"a&b", "0.1.0").unwrap();
        let parsed: toml_edit::DocumentMut = rendered.parse().unwrap();
        assert_eq!(parsed["name"].as_str(), Some("io.example.\"a&b"));
        assert!(!rendered.contains("&amp;"));
    }

    #[test]
    fn exact_core_and_rust_rendering() {
        assert_eq!(super::render_readme("demo", false).unwrap(), "# demo\n");
        let files = super::rust_seed("demo", "1.2.3", true).unwrap();
        assert!(files.iter().any(|(path, content)| path == "Cargo.toml"
            && content.contains("members = [\"crates/demo\"]")));
        assert!(files.iter().any(|(path, content)| path.ends_with("main.rs")
            && content == "fn main() {\n    println!(\"Hello, world!\");\n}\n"));
    }
}
