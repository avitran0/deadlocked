use std::path::{Path, PathBuf};

use crate::error::{self, AppError};

pub fn load<T: Default>(
    kind: &str,
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, String>,
) -> T {
    if !path.exists() || path.is_dir() {
        return T::default();
    }

    let read_id = format!("read:{}", path.display());
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            error::report(
                AppError::new(
                    read_id,
                    format!("Could not read {kind}"),
                    format!("Could not read {kind}. Defaults are in use."),
                )
                .details(format!("{}: {err}", path.display()))
                .fix("Check the file permissions with `ls -l`.")
                .fix(
                    "If the file was created while running as root, change its owner with `chown`.",
                )
                .fix("Make sure the file is valid UTF-8 text."),
            );
            return T::default();
        }
    };
    error::resolve(&read_id);

    let invalid_id = format!("invalid:{}", path.display());
    match parse(&text) {
        Ok(value) => {
            error::resolve(&invalid_id);
            value
        }
        Err(reason) => {
            report_invalid(kind, path, &reason, invalid_id);
            T::default()
        }
    }
}

fn report_invalid(kind: &str, path: &Path, reason: &str, id: String) {
    let outcome = match backup_invalid(path) {
        Ok(backup) => format!(
            "The invalid file was moved to {} and defaults are in use instead.",
            backup.display()
        ),
        Err(err) => format!(
            "A backup could not be made ({err}), so the file may be overwritten.\nDefaults are in use instead."
        ),
    };
    error::report(
        AppError::new(
            id,
            format!("Invalid {kind}"),
            format!("Could not parse {kind}. Defaults are in use."),
        )
        .details(format!("{}:\n{reason}\n\n{outcome}", path.display())),
    );
}

fn backup_invalid(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // never replace an earlier backup when invalid files recur
    let mut backup = path.with_file_name(format!("{name}.bak"));
    let mut index = 1;
    while backup.exists() {
        backup = path.with_file_name(format!("{name}.bak.{index}"));
        index += 1;
    }
    std::fs::rename(path, &backup)?;
    Ok(backup)
}

pub fn store(kind: &str, path: &Path, contents: Result<String, String>) {
    let serialize_id = format!("serialize:{kind}");
    let contents = match contents {
        Ok(contents) => contents,
        Err(reason) => {
            error::report(
                AppError::new(
                    serialize_id,
                    format!("Could not save {kind}"),
                    format!("Could not serialize {kind}."),
                )
                .details(reason)
                .fix("This is a bug in deadlocked. Please report it, including deadlocked.log."),
            );
            return;
        }
    };
    error::resolve(&serialize_id);

    let write_id = format!("write:{}", path.display());
    match std::fs::write(path, contents) {
        Ok(()) => error::resolve(&write_id),
        Err(err) => {
            let folder = path.parent().unwrap_or(path).display();
            error::report(
                AppError::new(
                    write_id,
                    format!("Could not save {kind}"),
                    format!("Could not save {kind}. Changes may be lost on restart."),
                )
                .details(format!("{}: {err}", path.display()))
                .fix(format!("Check that you can write to {folder}."))
                .fix("Check that the disk has free space with `df -h`.")
                .fix("If the folder was created while running as root, change its owner with `chown`."),
            );
        }
    }
}
