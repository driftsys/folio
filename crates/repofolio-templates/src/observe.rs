use crate::{
    model::{FileState, InputObservation},
    path::{CanonicalRoot, RelativePath},
    InitDiagnosticCode, InitFailure,
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read};

pub(crate) fn observe(
    root: &CanonicalRoot,
    path: &RelativePath,
) -> Result<InputObservation, InitFailure> {
    let full = if path.0 == "." {
        root.path.clone()
    } else {
        root.path.join(&path.0)
    };
    if path.0 != "." {
        let mut current = root.path.clone();
        let components: Vec<_> = path.0.split('/').collect();
        for (index, component) in components.iter().enumerate() {
            current.push(component);
            match std::fs::symlink_metadata(&current) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(conflict(
                        &path.0,
                        "Symlinks are not allowed in consulted paths.",
                    ))
                }
                Ok(meta) if index + 1 < components.len() && !meta.is_dir() => {
                    return Err(conflict(
                        &path.0,
                        "A consulted path has a non-directory intermediate component.",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(error) => return Err(io_failure(&path.0, error)),
            }
        }
    }
    let metadata = match std::fs::symlink_metadata(&full) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(InputObservation {
                path: path.0.clone(),
                kind: "missing".into(),
                sha256: None,
                bytes: None,
                unix_mode: None,
                readonly: None,
            })
        }
        Err(error) => return Err(io_failure(&path.0, error)),
    };
    if metadata.file_type().is_symlink() {
        return Err(conflict(&path.0, "Symlinks are not allowed."));
    }
    let (unix_mode, readonly) = permission_fields(&metadata);
    if metadata.is_dir() {
        return Ok(InputObservation {
            path: path.0.clone(),
            kind: "directory".into(),
            sha256: None,
            bytes: None,
            unix_mode,
            readonly: Some(readonly),
        });
    }
    if !metadata.is_file() {
        return Err(conflict(&path.0, "Expected a regular file or directory."));
    }
    let mut file = File::open(&full).map_err(|e| io_failure(&path.0, e))?;
    let mut hasher = Sha256::new();
    let mut bytes = 0u64;
    let mut buffer = [0u8; 8192];
    loop {
        let count = file.read(&mut buffer).map_err(|e| io_failure(&path.0, e))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        bytes += count as u64;
    }
    Ok(InputObservation {
        path: path.0.clone(),
        kind: "file".into(),
        sha256: Some(format!("{:x}", hasher.finalize())),
        bytes: Some(bytes),
        unix_mode,
        readonly: Some(readonly),
    })
}

pub(crate) fn observe_result(
    root: &CanonicalRoot,
    path: &RelativePath,
) -> Result<FileState, InitFailure> {
    match observe(root, path) {
        Ok(observation) => Ok(observation.state()),
        Err(failure) => {
            let mut current = root.path.clone();
            if path.0 != "." {
                for component in path.0.split('/') {
                    current.push(component);
                    match std::fs::symlink_metadata(&current) {
                        Ok(metadata) if metadata.file_type().is_symlink() => {
                            return Ok(non_regular_state("symlink", &metadata));
                        }
                        Ok(_) => {}
                        Err(_) => return Err(failure),
                    }
                }
            }
            match std::fs::symlink_metadata(&current) {
                Ok(metadata) if !metadata.is_file() && !metadata.is_dir() => {
                    Ok(non_regular_state("other", &metadata))
                }
                _ => Err(failure),
            }
        }
    }
}

fn non_regular_state(kind: &str, metadata: &std::fs::Metadata) -> FileState {
    let (unix_mode, readonly) = permission_fields(metadata);
    FileState {
        kind: kind.into(),
        sha256: None,
        bytes: None,
        unix_mode,
        readonly: Some(readonly),
    }
}

#[cfg(unix)]
fn permission_fields(metadata: &std::fs::Metadata) -> (Option<u32>, bool) {
    use std::os::unix::fs::PermissionsExt;
    (
        Some(metadata.permissions().mode() & 0o7777),
        metadata.permissions().readonly(),
    )
}
#[cfg(windows)]
fn permission_fields(metadata: &std::fs::Metadata) -> (Option<u32>, bool) {
    (None, metadata.permissions().readonly())
}
fn conflict(path: &str, message: &str) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::Conflict, Some(path.into()), message)
}
fn io_failure(path: &str, error: std::io::Error) -> InitFailure {
    InitFailure::new(
        InitDiagnosticCode::OperationFailed,
        Some(path.into()),
        error.to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::{canonical_destination, relative_path};
    use std::path::Path;
    fn observe_for_test(root: &Path, path: &str) -> Result<InputObservation, InitFailure> {
        observe(
            &canonical_destination(root)?,
            &relative_path(Path::new(path))?,
        )
    }
    #[test]
    fn reports_missing_directory_and_file_digest() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            observe_for_test(temp.path(), "missing").unwrap().kind(),
            "missing"
        );
        let missing = observe_for_test(temp.path(), "missing").unwrap();
        assert_eq!(missing.sha256(), None);
        assert_eq!(missing.bytes(), None);
        assert_eq!(missing.unix_mode(), None);
        assert_eq!(missing.readonly(), None);
        let directory = observe_for_test(temp.path(), ".").unwrap();
        assert_eq!(directory.kind(), "directory");
        assert_eq!(directory.sha256(), None);
        assert_eq!(directory.bytes(), None);
        std::fs::write(temp.path().join("README.md"), b"# demo\n").unwrap();
        let observed = observe_for_test(temp.path(), "README.md").unwrap();
        assert_eq!(
            observed.sha256(),
            Some("bc70e26f40b8816eb177813dda1f5f529a27a4641d45aa19cae2348a8c6a5fe9")
        );
        assert_eq!(observed.bytes(), Some(7));
    }

    #[cfg(unix)]
    #[test]
    fn reports_exact_unix_mode_and_read_only_state() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mode.txt");
        std::fs::write(&path, "x").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o440)).unwrap();
        let observed = observe_for_test(temp.path(), "mode.txt").unwrap();
        assert_eq!(observed.unix_mode(), Some(0o440));
        assert_eq!(observed.readonly(), Some(true));
    }
    #[cfg(unix)]
    #[test]
    fn rejects_intermediate_and_final_symlinks() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("real")).unwrap();
        symlink("real", temp.path().join("link")).unwrap();
        assert!(observe_for_test(temp.path(), "link/file").is_err());
        assert!(observe_for_test(temp.path(), "link").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_special_files() {
        use std::os::unix::net::UnixListener;
        let temp = tempfile::tempdir().unwrap();
        let _listener = UnixListener::bind(temp.path().join("socket")).unwrap();
        assert!(observe_for_test(temp.path(), "socket").is_err());
    }
}
