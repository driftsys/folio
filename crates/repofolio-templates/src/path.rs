use std::path::{Component, Path, PathBuf};

use crate::{InitDiagnosticCode, InitFailure};

#[derive(Debug, Clone)]
pub(crate) struct CanonicalRoot {
    pub(crate) path: PathBuf,
    pub(crate) display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RelativePath(pub(crate) String);

pub(crate) fn canonical_destination(path: &Path) -> Result<CanonicalRoot, InitFailure> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| io_failure(None, e))?
            .join(path)
    };
    let destination_entry = absolute
        .file_name()
        .and_then(|leaf| absolute.parent().map(|parent| parent.join(leaf)))
        .unwrap_or_else(|| absolute.clone());
    match std::fs::symlink_metadata(&destination_entry) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(InitFailure::new(
                    InitDiagnosticCode::Conflict,
                    None,
                    "Destination must not be a symlink.",
                ));
            }
            if !metadata.is_dir() {
                return Err(InitFailure::new(
                    InitDiagnosticCode::Conflict,
                    None,
                    "Destination must be a directory or absent.",
                ));
            }
            let result =
                std::fs::canonicalize(&destination_entry).map_err(|e| io_failure(None, e))?;
            let display = result
                .to_str()
                .ok_or_else(|| {
                    InitFailure::new(
                        InitDiagnosticCode::InvalidInput,
                        None,
                        "Destination path must be UTF-8.",
                    )
                })?
                .to_owned();
            return Ok(CanonicalRoot {
                path: result,
                display,
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_failure(None, error)),
    }
    let leaf = destination_entry.file_name().ok_or_else(|| {
        InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            None,
            "Destination must name a path.",
        )
    })?;
    let parent = destination_entry.parent().ok_or_else(|| {
        InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            None,
            "Destination parent is missing.",
        )
    })?;
    let parent_metadata = match std::fs::metadata(parent) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(InitFailure::new(
                InitDiagnosticCode::InvalidInput,
                None,
                "Destination parent must already exist and be a directory.",
            ));
        }
        Err(error) => return Err(io_failure(None, error)),
    };
    if !parent_metadata.is_dir() {
        return Err(InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            None,
            "Destination parent must be a directory.",
        ));
    }
    let result = std::fs::canonicalize(parent)
        .map_err(|e| io_failure(None, e))?
        .join(leaf);
    let display = result
        .to_str()
        .ok_or_else(|| {
            InitFailure::new(
                InitDiagnosticCode::InvalidInput,
                None,
                "Destination path must be UTF-8.",
            )
        })?
        .to_owned();
    Ok(CanonicalRoot {
        path: result,
        display,
    })
}

pub(crate) fn relative_path(value: &Path) -> Result<RelativePath, InitFailure> {
    let text = value.to_str().ok_or_else(|| {
        InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            None,
            "Path must be UTF-8.",
        )
    })?;
    if text == "." {
        return Ok(RelativePath(".".into()));
    }
    if text.is_empty()
        || value.is_absolute()
        || text.contains('\\')
        || text
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || value
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(InitFailure::new(
            InitDiagnosticCode::InvalidInput,
            Some(text.into()),
            "Path must be normalized and repository-relative.",
        ));
    }
    Ok(RelativePath(text.into()))
}

fn io_failure(path: Option<String>, error: std::io::Error) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::OperationFailed, path, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsafe_relative_paths() {
        for value in ["", "/tmp/x", "a//b", "a/./b", "a/../b", "a\\b"] {
            assert!(
                relative_path(Path::new(value)).is_err(),
                "accepted {value:?}"
            );
        }
    }

    #[test]
    fn existing_destination_is_canonicalized_without_duplicating_its_leaf() {
        let temp = tempfile::tempdir().unwrap();
        let root = canonical_destination(temp.path()).unwrap();
        assert_eq!(root.path, std::fs::canonicalize(temp.path()).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_utf8_and_destination_symlink() {
        use std::os::unix::{ffi::OsStrExt, fs::symlink};
        let invalid = std::ffi::OsStr::from_bytes(b"bad\xffname");
        assert!(relative_path(Path::new(invalid)).is_err());
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = temp.path().join("link");
        symlink(&real, &link).unwrap();
        assert!(canonical_destination(&link).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_destination_symlink_with_trailing_separator_but_allows_ancestor_symlink() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = temp.path().join("link");
        symlink(&real, &link).unwrap();

        let absolute_with_separator = PathBuf::from(format!("{}/", link.display()));
        assert!(canonical_destination(&absolute_with_separator).is_err());

        let ancestor_target = temp.path().join("ancestor-target");
        let nested = ancestor_target.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let ancestor_link = temp.path().join("ancestor-link");
        symlink(&ancestor_target, &ancestor_link).unwrap();
        let through_ancestor = ancestor_link.join("nested");
        assert_eq!(
            canonical_destination(&through_ancestor).unwrap().path,
            std::fs::canonicalize(nested).unwrap()
        );
    }
}
