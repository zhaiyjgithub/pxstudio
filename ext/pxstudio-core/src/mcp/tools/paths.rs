//! The path rules of the tools that write or read files (decision 3,
//! design §7): an absolute path; for a file to write, its parent folder
//! exists and the file does not unless the caller passes `overwrite: true`.
//! Only the form of the path is checked, not where it points. Every path a
//! call writes is noted in the log in full.
use std::path::{Path, PathBuf};
use crate::error::PxError;
use crate::mcp::audit::{self, Level};
fn absolute(path: &str, what: &str) -> Result<PathBuf, PxError> {
    if path.is_empty() {
        return Err(PxError::invalid(format!("{what} is empty")));
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(PxError::invalid(format!("{what} must be an absolute path: {path}")));
    }
    Ok(p.to_path_buf())
}
fn parent_exists(p: &Path) -> Result<(), PxError> {
    match p.parent() {
        Some(parent) if parent.is_dir() => Ok(()),
        _ => Err(PxError::invalid(format!("the parent folder does not exist: {}", p.display()))),
    }
}
/// A file to write (a save, a CSV): absolute, parent folder exists, and the
/// file does not exist unless `overwrite`.
pub fn output_file(path: &str, overwrite: bool) -> Result<PathBuf, PxError> {
    let p = absolute(path, "the path")?;
    if p.file_name().is_none() {
        return Err(PxError::invalid(format!("the path has no file name: {path}")));
    }
    parent_exists(&p)?;
    check_free(&p, overwrite)?;
    Ok(p)
}
/// `file exists` unless `overwrite`; a folder in the way is never replaced.
pub fn check_free(p: &Path, overwrite: bool) -> Result<(), PxError> {
    if p.is_dir() {
        return Err(PxError::invalid(format!("the path is a folder: {}", p.display())));
    }
    if p.exists() && !overwrite {
        return Err(PxError::invalid(format!("file exists: {} (pass overwrite: true to replace it)", p.display())));
    }
    Ok(())
}
/// A folder to write files into: absolute; it is made (one level) when its
/// parent exists.
pub fn output_dir(path: &str) -> Result<PathBuf, PxError> {
    let p = absolute(path, "the directory")?;
    if p.exists() {
        if !p.is_dir() {
            return Err(PxError::invalid(format!("not a folder: {path}")));
        }
        return Ok(p);
    }
    parent_exists(&p)?;
    Ok(p)
}
/// Makes the folder [`output_dir`] returned, when it is not there yet.
pub fn make_dir(p: &Path) -> Result<(), PxError> {
    if !p.exists() {
        std::fs::create_dir(p).map_err(|e| PxError::invalid(format!("cannot create {}: {e}", p.display())))?;
    }
    Ok(())
}
/// A file to read: absolute and present.
pub fn input_file(path: &str) -> Result<PathBuf, PxError> {
    let p = absolute(path, "the path")?;
    if !p.is_file() {
        return Err(PxError::invalid(format!("no such file: {path}")));
    }
    Ok(p)
}
/// Notes in the log that this call writes `p`.
pub fn note_write(tool: &str, p: &Path) {
    audit::note(Level::Info, &format!("mcp {tool} writes {}", p.display()));
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::PxErrorCode;
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pxstudio-mcp-paths-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }
    fn invalid(r: Result<PathBuf, PxError>) -> String {
        let e = r.unwrap_err();
        assert_eq!(e.code, PxErrorCode::InvalidRequest, "{e:?}");
        e.message
    }
    #[test]
    fn relative_and_empty_paths_are_refused() {
        assert!(invalid(output_file("out.csv", false)).contains("absolute"));
        assert!(invalid(output_file("./out.csv", false)).contains("absolute"));
        assert!(invalid(output_file("", false)).contains("empty"));
        assert!(invalid(output_dir("relative/dir")).contains("absolute"));
        assert!(invalid(input_file("a.dsl")).contains("absolute"));
    }
    #[test]
    fn the_parent_folder_must_exist() {
        let p = scratch("no-such-dir").join("x").join("out.csv");
        assert!(invalid(output_file(p.to_str().unwrap(), false)).contains("parent"));
        let d = scratch("no-such-dir").join("x");
        assert!(invalid(output_dir(d.to_str().unwrap())).contains("parent"));
    }
    #[test]
    fn an_existing_file_needs_overwrite() {
        let p = scratch("exists.csv");
        std::fs::write(&p, "x").unwrap();
        assert!(invalid(output_file(p.to_str().unwrap(), false)).contains("file exists"));
        assert_eq!(output_file(p.to_str().unwrap(), true).unwrap(), p);
        let fresh = scratch("fresh-never-written.csv");
        let _ = std::fs::remove_file(&fresh);
        assert_eq!(output_file(fresh.to_str().unwrap(), false).unwrap(), fresh);
        // A folder is never replaced.
        let dir = scratch("a-folder");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(invalid(output_file(dir.to_str().unwrap(), true)).contains("folder"));
        let _ = std::fs::remove_file(&p);
    }
    #[test]
    fn directories_and_inputs() {
        let dir = scratch("out-dir");
        let _ = std::fs::remove_dir_all(&dir);
        // Not there yet, parent present: allowed, made on request.
        let p = output_dir(dir.to_str().unwrap()).unwrap();
        make_dir(&p).unwrap();
        assert!(dir.is_dir());
        assert_eq!(output_dir(dir.to_str().unwrap()).unwrap(), dir);
        let file = scratch("in.dsl");
        std::fs::write(&file, "x").unwrap();
        assert!(invalid(output_dir(file.to_str().unwrap())).contains("not a folder"));
        assert_eq!(input_file(file.to_str().unwrap()).unwrap(), file);
        assert!(invalid(input_file(scratch("missing.dsl").to_str().unwrap())).contains("no such file"));
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
