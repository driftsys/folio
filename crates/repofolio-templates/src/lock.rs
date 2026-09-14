use std::collections::HashMap;

use sha2::{Digest, Sha256};
use toml_edit::{value, DocumentMut, Item, Table};

use crate::{
    bundle::{CORE_REVISION, RUST_REVISION},
    InitDiagnosticCode, InitFailure,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seed {
    pub(crate) name: String,
    pub(crate) kind: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EcosystemRecord {
    pub(crate) source: String,
    pub(crate) revision: i64,
    pub(crate) seed: Option<Seed>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileRecord {
    pub(crate) ecosystem: String,
    pub(crate) generated_sha256: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SectionRecord {
    pub(crate) ecosystem: String,
    pub(crate) generated_sha256: String,
    pub(crate) newline: String,
}

pub(crate) struct LockFile {
    document: DocumentMut,
    ecosystems: HashMap<String, EcosystemRecord>,
    files: HashMap<String, FileRecord>,
    sections: HashMap<(String, String), SectionRecord>,
    changed: bool,
}

impl LockFile {
    pub(crate) fn parse(bytes: Option<&[u8]>) -> Result<Self, InitFailure> {
        let original = match bytes {
            Some(bytes) => Some(
                std::str::from_utf8(bytes)
                    .map_err(|_| invalid(".folio.lock must be UTF-8."))?
                    .to_owned(),
            ),
            None => None,
        };
        let mut document = match &original {
            Some(text) => text
                .parse::<DocumentMut>()
                .map_err(|e| invalid(e.to_string()))?,
            None => DocumentMut::new(),
        };
        if original.is_none() {
            document["schema_version"] = value(1);
        }
        if document.get("schema_version").and_then(Item::as_integer) != Some(1) {
            return Err(invalid(
                "Unsupported or malformed .folio.lock schema_version.",
            ));
        }
        let ecosystems = parse_ecosystems(document.get("ecosystems"))?;
        let files = parse_files(document.get("files"))?;
        let sections = parse_sections(document.get("sections"))?;
        Ok(Self {
            document,
            ecosystems,
            files,
            sections,
            changed: false,
        })
    }

    pub(crate) fn ecosystem(&self, name: &str) -> Option<&EcosystemRecord> {
        self.ecosystems.get(name)
    }
    pub(crate) fn file(&self, path: &str) -> Option<&FileRecord> {
        self.files.get(path)
    }
    pub(crate) fn section(&self, path: &str, id: &str) -> Option<&SectionRecord> {
        self.sections.get(&(path.into(), id.into()))
    }

    pub(crate) fn register(&mut self, name: &str, seed: Option<&Seed>) -> Result<(), InitFailure> {
        let revision = if name == "repofolio" {
            CORE_REVISION
        } else if name == "rust" {
            RUST_REVISION
        } else {
            return Err(invalid("Unknown built-in ecosystem."));
        };
        if let Some(existing) = self.ecosystems.get(name) {
            if existing.source != "builtin" || existing.revision != revision {
                return Err(conflict(format!(
                    "Ecosystem {name} is locked to an unsupported source or revision."
                )));
            }
            if let Some(requested) = seed {
                if existing.seed.as_ref() != Some(requested) {
                    return Err(conflict(
                        "Requested Rust seed does not match the locked seed.",
                    ));
                }
            }
            return Ok(());
        }
        ensure_table(&mut self.document, "ecosystems");
        let mut table = Table::new();
        table["source"] = value("builtin");
        table["revision"] = value(revision);
        if let Some(seed) = seed {
            let mut inline = toml_edit::InlineTable::new();
            inline.insert("name", seed.name.clone().into());
            inline.insert("kind", seed.kind.clone().into());
            table["seed"] = Item::Value(inline.into());
        }
        self.document["ecosystems"][name] = Item::Table(table);
        self.ecosystems.insert(
            name.into(),
            EcosystemRecord {
                source: "builtin".into(),
                revision,
                seed: seed.cloned(),
            },
        );
        self.changed = true;
        Ok(())
    }

    pub(crate) fn record_file(
        &mut self,
        path: &str,
        ecosystem: &str,
        content: &[u8],
    ) -> Result<(), InitFailure> {
        validate_record_path(path)?;
        if path == ".folio.lock" {
            return Err(invalid(".folio.lock cannot own itself."));
        }
        let hash = hash(content);
        let record = FileRecord {
            ecosystem: ecosystem.into(),
            generated_sha256: hash.clone(),
        };
        let existing = self.files.get(path).cloned();
        if existing.as_ref() == Some(&record) {
            return Ok(());
        }
        ensure_table(&mut self.document, "files");
        if let Some(existing) = existing {
            let table = self.document["files"][path]
                .as_table_mut()
                .expect("parsed file record remains a table");
            if existing.ecosystem != ecosystem {
                set_string_preserving_decor(table, "ecosystem", ecosystem);
            }
            if existing.generated_sha256 != hash {
                set_string_preserving_decor(table, "generated_sha256", &hash);
            }
        } else {
            let mut table = Table::new();
            table["ecosystem"] = value(ecosystem);
            table["generated_sha256"] = value(&hash);
            self.document["files"][path] = Item::Table(table);
        }
        self.files.insert(path.into(), record);
        self.changed = true;
        Ok(())
    }

    pub(crate) fn record_section(
        &mut self,
        path: &str,
        id: &str,
        ecosystem: &str,
        content: &[u8],
        newline: &str,
    ) -> Result<(), InitFailure> {
        validate_record_path(path)?;
        if !matches!(newline, "lf" | "crlf") {
            return Err(invalid("Invalid section newline convention."));
        }
        let hash = hash(content);
        let record = SectionRecord {
            ecosystem: ecosystem.into(),
            generated_sha256: hash.clone(),
            newline: newline.into(),
        };
        let key = (path.into(), id.into());
        let existing = self.sections.get(&key).cloned();
        if existing.as_ref() == Some(&record) {
            return Ok(());
        }
        ensure_table(&mut self.document, "sections");
        if !self.document["sections"]
            .as_table()
            .is_some_and(|t| t.contains_key(path))
        {
            self.document["sections"][path] = Item::Table(Table::new());
        }
        if let Some(existing) = existing {
            let table = self.document["sections"][path][id]
                .as_table_mut()
                .expect("parsed section record remains a table");
            if existing.ecosystem != ecosystem {
                set_string_preserving_decor(table, "ecosystem", ecosystem);
            }
            if existing.generated_sha256 != hash {
                set_string_preserving_decor(table, "generated_sha256", &hash);
            }
            if existing.newline != newline {
                set_string_preserving_decor(table, "newline", newline);
            }
        } else {
            let mut table = Table::new();
            table["ecosystem"] = value(ecosystem);
            table["generated_sha256"] = value(&hash);
            table["newline"] = value(newline);
            self.document["sections"][path][id] = Item::Table(table);
        }
        self.sections.insert(key, record);
        self.changed = true;
        Ok(())
    }

    pub(crate) fn finish(self) -> Option<String> {
        self.changed.then(|| self.document.to_string())
    }
    pub(crate) fn changed(&self) -> bool {
        self.changed
    }
}

fn ensure_table(document: &mut DocumentMut, key: &str) {
    if !document.get(key).is_some_and(Item::is_table) {
        document[key] = Item::Table(Table::new());
    }
}

fn set_string_preserving_decor(table: &mut Table, key: &str, new_value: &str) {
    let item = table
        .get_mut(key)
        .expect("parsed known record retains required field");
    let current = item
        .as_value_mut()
        .expect("parsed known record field remains a value");
    let decor = current.decor().clone();
    *current = toml_edit::Value::from(new_value);
    *current.decor_mut() = decor;
}

fn parse_ecosystems(item: Option<&Item>) -> Result<HashMap<String, EcosystemRecord>, InitFailure> {
    let Some(item) = item else {
        return Ok(HashMap::new());
    };
    let table = item
        .as_table()
        .ok_or_else(|| invalid("ecosystems must be a table."))?;
    let mut out = HashMap::new();
    for (name, item) in table {
        let record = item
            .as_table()
            .ok_or_else(|| invalid("ecosystem record must be a table."))?;
        let source = string(record, "source")?;
        let revision = integer(record, "revision")?;
        let seed = match record.get("seed") {
            None => None,
            Some(item) => {
                let table = item
                    .as_inline_table()
                    .ok_or_else(|| invalid("seed must be an inline table."))?;
                let seed = Seed {
                    name: table
                        .get("name")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| invalid("seed name must be a string."))?
                        .into(),
                    kind: table
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| invalid("seed kind must be a string."))?
                        .into(),
                };
                if name == "rust" {
                    crate::rust_name::validate_crate_name(&seed.name)
                        .map_err(|_| invalid("seed name must be a valid Rust crate name."))?;
                    if !matches!(seed.kind.as_str(), "bin" | "lib") {
                        return Err(invalid("seed kind must be bin or lib."));
                    }
                }
                Some(seed)
            }
        };
        out.insert(
            name.into(),
            EcosystemRecord {
                source,
                revision,
                seed,
            },
        );
    }
    Ok(out)
}
fn parse_files(item: Option<&Item>) -> Result<HashMap<String, FileRecord>, InitFailure> {
    let Some(item) = item else {
        return Ok(HashMap::new());
    };
    let table = item
        .as_table()
        .ok_or_else(|| invalid("files must be a table."))?;
    let mut out = HashMap::new();
    for (path, item) in table {
        validate_record_path(path)?;
        if path == ".folio.lock" {
            return Err(invalid(".folio.lock cannot own itself."));
        }
        let record = item
            .as_table()
            .ok_or_else(|| invalid("file record must be a table."))?;
        let generated_sha256 = string(record, "generated_sha256")?;
        validate_hash(&generated_sha256)?;
        out.insert(
            path.into(),
            FileRecord {
                ecosystem: string(record, "ecosystem")?,
                generated_sha256,
            },
        );
    }
    Ok(out)
}
fn parse_sections(
    item: Option<&Item>,
) -> Result<HashMap<(String, String), SectionRecord>, InitFailure> {
    let Some(item) = item else {
        return Ok(HashMap::new());
    };
    let files = item
        .as_table()
        .ok_or_else(|| invalid("sections must be a table."))?;
    let mut out = HashMap::new();
    for (path, item) in files {
        validate_record_path(path)?;
        let records = item
            .as_table()
            .ok_or_else(|| invalid("section path must be a table."))?;
        for (id, item) in records {
            let record = item
                .as_table()
                .ok_or_else(|| invalid("section record must be a table."))?;
            let generated_sha256 = string(record, "generated_sha256")?;
            validate_hash(&generated_sha256)?;
            let newline = string(record, "newline")?;
            if !matches!(newline.as_str(), "lf" | "crlf") {
                return Err(invalid("Invalid section newline convention."));
            }
            out.insert(
                (path.into(), id.into()),
                SectionRecord {
                    ecosystem: string(record, "ecosystem")?,
                    generated_sha256,
                    newline,
                },
            );
        }
    }
    Ok(out)
}
fn string(table: &Table, key: &str) -> Result<String, InitFailure> {
    table
        .get(key)
        .and_then(Item::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("{key} must be a string.")))
}
fn integer(table: &Table, key: &str) -> Result<i64, InitFailure> {
    table
        .get(key)
        .and_then(Item::as_integer)
        .ok_or_else(|| invalid(format!("{key} must be an integer.")))
}
fn validate_hash(value: &str) -> Result<(), InitFailure> {
    if value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        Ok(())
    } else {
        Err(invalid("Invalid lowercase SHA-256 value."))
    }
}
fn validate_record_path(path: &str) -> Result<(), InitFailure> {
    if path == "." {
        return Err(invalid(
            "Lock record paths cannot name the repository root.",
        ));
    }
    crate::path::relative_path(std::path::Path::new(path)).map(|_| ())
}
pub(crate) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn invalid(message: impl Into<String>) -> InitFailure {
    InitFailure::new(
        InitDiagnosticCode::InvalidInput,
        Some(".folio.lock".into()),
        message,
    )
}
fn conflict(message: impl Into<String>) -> InitFailure {
    InitFailure::new(
        InitDiagnosticCode::Conflict,
        Some(".folio.lock".into()),
        message,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additive_merge_preserves_unknown_material_and_noop_bytes() {
        let input = b"schema_version = 1\n# keep me\n[custom]\nvalue = 7\n[ecosystems.future]\nsource = 'plugin'\nrevision = 9\nseed = { name = 'UPPER', kind = 'plugin' }\n";
        let lock = LockFile::parse(Some(input)).unwrap();
        assert!(lock.finish().is_none());
        let mut lock = LockFile::parse(Some(input)).unwrap();
        lock.register("repofolio", None).unwrap();
        let output = lock.finish().unwrap();
        assert!(output.contains("# keep me"));
        assert!(output.contains("[custom]"));
        assert!(output.contains("seed = { name = 'UPPER', kind = 'plugin' }"));
        assert!(output.contains("[ecosystems.repofolio]"));
    }

    #[test]
    fn updating_known_file_and_section_fields_preserves_record_extensions_and_decor() {
        let old_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        let input = format!(
            "schema_version = 1\n\
[files.'.gitignore']\n\
ecosystem = 'repofolio' # ecosystem decor\n\
generated_sha256 = '{old_hash}' # hash decor\n\
# custom field comment\n\
custom = 'keep'\n\
[files.'.gitignore'.extension]\n\
# nested file comment\n\
answer = 42\n\
[sections.'.gitignore'.'folio:rust']\n\
ecosystem = 'rust' # section ecosystem decor\n\
generated_sha256 = '{old_hash}' # section hash decor\n\
newline = 'lf' # newline decor\n\
custom = 'section-keep'\n\
[sections.'.gitignore'.'folio:rust'.extension]\n\
# nested section comment\n\
enabled = true\n"
        );
        let mut lock = LockFile::parse(Some(input.as_bytes())).unwrap();

        lock.record_file(".gitignore", "repofolio", b"new whole file")
            .unwrap();
        lock.record_section(".gitignore", "folio:rust", "rust", b"new section", "crlf")
            .unwrap();
        let output = lock.finish().unwrap();

        for retained in [
            "ecosystem = 'repofolio' # ecosystem decor",
            "# ecosystem decor",
            "# hash decor",
            "# custom field comment",
            "custom = 'keep'",
            "[files.'.gitignore'.extension]",
            "# nested file comment",
            "answer = 42",
            "ecosystem = 'rust' # section ecosystem decor",
            "# section ecosystem decor",
            "# section hash decor",
            "# newline decor",
            "custom = 'section-keep'",
            "[sections.'.gitignore'.'folio:rust'.extension]",
            "# nested section comment",
            "enabled = true",
        ] {
            assert!(
                output.contains(retained),
                "lost lock extension: {retained}\nrendered lock:\n{output}"
            );
        }
        assert!(output.contains("generated_sha256 = \"91ecd0faf56efe7c6b5b9a51c0d8f5e656d5b938b4f0838ae66fd902df67f151\" # hash decor"), "rendered lock:\n{output}");
        assert!(output.contains("generated_sha256 = \"f5eacff124c72b6161a3105fb7b7bd34dc639a702f01511b90d887d9bb1ed5da\" # section hash decor"), "rendered lock:\n{output}");
        assert!(
            output.contains("newline = \"crlf\" # newline decor"),
            "rendered lock:\n{output}"
        );
    }
    #[test]
    fn rejects_schema_hash_newline_and_self_hash() {
        assert!(LockFile::parse(Some(b"schema_version = 2\n")).is_err());
        assert!(LockFile::parse(Some(
            b"schema_version = 1\n[files.x]\necosystem='x'\ngenerated_sha256='bad'\n"
        ))
        .is_err());
        let mut lock = LockFile::parse(None).unwrap();
        assert!(lock.record_file(".folio.lock", "repofolio", b"x").is_err());
        assert!(lock
            .record_section(".gitignore", "folio:rust", "rust", b"x", "native")
            .is_err());
    }

    #[test]
    fn round_trip_pins_ecosystem_seed_file_and_section_fields() {
        let mut lock = LockFile::parse(None).unwrap();
        lock.register("repofolio", None).unwrap();
        lock.register(
            "rust",
            Some(&Seed {
                name: "demo".into(),
                kind: "bin".into(),
            }),
        )
        .unwrap();
        lock.record_file("README.md", "repofolio", b"# demo\n")
            .unwrap();
        lock.record_section(
            ".gitignore",
            "folio:rust",
            "rust",
            b"# BEGIN folio:rust\n/target/\n# END folio:rust\n",
            "lf",
        )
        .unwrap();
        let bytes = lock.finish().unwrap();
        let reparsed = LockFile::parse(Some(bytes.as_bytes())).unwrap();
        assert_eq!(reparsed.ecosystem("rust").unwrap().revision, 1);
        assert_eq!(
            reparsed
                .ecosystem("rust")
                .unwrap()
                .seed
                .as_ref()
                .unwrap()
                .name,
            "demo"
        );
        assert_eq!(
            reparsed.file("README.md").unwrap().generated_sha256,
            "bc70e26f40b8816eb177813dda1f5f529a27a4641d45aa19cae2348a8c6a5fe9"
        );
        assert_eq!(
            reparsed
                .section(".gitignore", "folio:rust")
                .unwrap()
                .newline,
            "lf"
        );
    }

    #[test]
    fn rejects_every_malformed_known_lock_field_and_duplicate_record() {
        let invalid = [
            "schema_version = '1'\n",
            "schema_version = 1\necosystems = []\n",
            "schema_version = 1\n[ecosystems.rust]\nsource=1\nrevision=1\n",
            "schema_version = 1\n[ecosystems.rust]\nsource='builtin'\nrevision='1'\n",
            "schema_version = 1\n[ecosystems.rust]\nsource='builtin'\nrevision=1\n[ecosystems.rust.seed]\nname='demo'\nkind='bin'\n",
            "schema_version = 1\n[ecosystems.rust]\nsource='builtin'\nrevision=1\nseed={name='Bad',kind='bin'}\n",
            "schema_version = 1\n[ecosystems.rust]\nsource='builtin'\nrevision=1\nseed={name='demo',kind='other'}\n",
            "schema_version = 1\n[files.'.']\necosystem='rust'\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\n",
            "schema_version = 1\n[files.'../x']\necosystem='rust'\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\n",
            "schema_version = 1\n[files.x]\necosystem=1\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\n",
            "schema_version = 1\n[sections.'.gitignore'.'folio:rust']\necosystem='rust'\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\nnewline='native'\n",
            "schema_version = 1\n[files.x]\necosystem='rust'\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\n[files.x]\necosystem='rust'\ngenerated_sha256='0000000000000000000000000000000000000000000000000000000000000000'\n",
        ];
        for text in invalid {
            assert!(
                LockFile::parse(Some(text.as_bytes())).is_err(),
                "accepted malformed lock:\n{text}"
            );
        }
    }

    #[test]
    fn requested_builtin_rejects_changed_source_or_revision() {
        for field in [
            "source='remote'\nrevision=1",
            "source='builtin'\nrevision=2",
        ] {
            let text = format!("schema_version = 1\n[ecosystems.rust]\n{field}\n");
            let mut lock = LockFile::parse(Some(text.as_bytes())).unwrap();
            let failure = lock.register("rust", None).unwrap_err();
            assert_eq!(failure.exit_code, 1);
            assert_eq!(failure.diagnostics[0].code, InitDiagnosticCode::Conflict);
        }
    }
}
