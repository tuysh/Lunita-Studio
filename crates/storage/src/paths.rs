//! The native and sandboxed editions share only Lunita's two XDG subdirectories.
use super::{LocalLibrary, disk};
use lunita_application::{Failure, Result};
use std::{
    env, io,
    path::{Path, PathBuf},
};

fn sandboxed() -> bool {
    env::var_os("FLATPAK_ID").is_some_and(|id| id == "me.lunita.Studio")
}

fn app_dir(private: PathBuf, host: Option<PathBuf>) -> PathBuf {
    // If the user revoked a grant, keep using the sandbox's private XDG path.
    host.filter(|p| p.is_absolute())
        .map(|p| p.join("lunita-studio"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| private.join("lunita-studio"))
}

pub(super) fn discover() -> LocalLibrary {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let flatpak = sandboxed();
    let dir = |var: &str, fallback: &str| {
        let base = || home.join(fallback);
        let private = env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(base);
        let host = flatpak.then(|| {
            env::var_os(format!("HOST_{var}"))
                .map(PathBuf::from)
                .unwrap_or_else(base)
        });
        app_dir(private, host)
    };
    let config = dir("XDG_CONFIG_HOME", ".config");
    let data = dir("XDG_DATA_HOME", ".local/share");
    let documents = dirs::document_dir()
        .into_iter()
        .chain([home.join("Documentos"), home.join("Documents")])
        .find(|p| p.is_absolute() && p != &home && p.is_dir())
        .unwrap_or_else(|| if flatpak { data.clone() } else { home });
    LocalLibrary::new(config, data, documents)
}

fn single_document(path: &Path, runtime: &Path) -> bool {
    // The documents portal exposes /doc/<id>/file for a single grant and
    // /doc/<id>/folder/file when the enclosing folder was granted.
    path.strip_prefix(runtime.join("doc"))
        .is_ok_and(|suffix| suffix.components().count() == 2)
}

fn describe_access(error: io::Error, flatpak: bool) -> Failure {
    use io::ErrorKind::{NotFound, PermissionDenied, ReadOnlyFilesystem};
    match error.kind() {
        // A native recent may be absent from the sandbox even if it still exists.
        NotFound if flatpak => Failure::Message(
            "No se ve el archivo o la carpeta. Revisa la ruta y el acceso de Flatpak a esa carpeta."
                .into(),
        ),
        PermissionDenied | ReadOnlyFilesystem if flatpak => Failure::Message(
            "Lunita necesita escribir en la carpeta. Usa Documentos o concede acceso de escritura en Flatpak.".into(),
        ),
        _ => disk(error),
    }
}

pub(super) fn access_error(error: io::Error) -> Failure {
    describe_access(error, sandboxed())
}

pub(super) fn require_folder_grant(path: &Path) -> Result<()> {
    // DELETE journals must live beside the project. A portal grant for the
    // file alone also prevents atomic creation of projects and exports.
    if sandboxed() && dirs::runtime_dir().is_some_and(|dir| single_document(path, &dir)) {
        return Err(Failure::Message(
            "Lunita necesita acceso a la carpeta completa. Usa Documentos o concede acceso a la carpeta en Flatpak.".into(),
        ));
    }
    Ok(())
}

pub(super) fn check_project_folder(path: &Path) -> Result<()> {
    require_folder_grant(path)?;
    if sandboxed() {
        let folder = path.parent().ok_or(Failure::Foreign)?;
        tempfile::NamedTempFile::new_in(folder).map_err(access_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_only_the_granted_lunita_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let private = tmp.path().join("private");
        let host = tmp.path().join("host");
        let select = || app_dir(private.clone(), Some(host.clone()));
        assert_eq!(select(), private.join("lunita-studio"));
        std::fs::create_dir_all(host.join("lunita-studio")).unwrap();
        assert_eq!(select(), host.join("lunita-studio"));
        assert_eq!(
            app_dir(private.clone(), None),
            private.join("lunita-studio")
        );
    }

    #[test]
    fn distinguish_a_portal_file_from_a_folder_grant() {
        let dir = Path::new("/run/user/1000");
        assert!(single_document(&dir.join("doc/abcd/La isla.lun"), dir));
        assert!(!single_document(
            &dir.join("doc/abcd/Libros/La isla.lun"),
            dir
        ));
        assert!(!single_document(
            Path::new("/home/ana/doc/abcd/La isla.lun"),
            dir
        ));
    }

    #[test]
    fn explain_hidden_recents_without_masking_unrelated_io_errors() {
        use io::ErrorKind::{NotFound, PermissionDenied, ReadOnlyFilesystem, StorageFull};
        for kind in [NotFound, PermissionDenied, ReadOnlyFilesystem] {
            assert!(
                describe_access(kind.into(), true)
                    .to_string()
                    .contains("Flatpak")
            );
            assert!(
                !describe_access(kind.into(), false)
                    .to_string()
                    .contains("Flatpak")
            );
        }
        let full = io::Error::new(StorageFull, "Disco lleno");
        assert!(
            describe_access(full, true)
                .to_string()
                .contains("Disco lleno")
        );
    }
}
