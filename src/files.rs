use std::fs;
use std::path::{Component, Path, PathBuf};

/// A text file held for the next turn only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub label: String,
    pub body: String,
}

pub const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    NotFound,
    Directory,
    Escapes,
    TooBig,
    Binary,
    NotFile,
    Io(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotFound => write!(f, "I can't find that file on the timeline"),
            ReadError::Directory => {
                write!(f, "that's a whole department, sugar — point me at one file")
            }
            ReadError::Escapes => write!(
                f,
                "that path steps outside this directory, and I only read what's in front of me"
            ),
            ReadError::TooBig => write!(
                f,
                "that file is over 64KB, and this desk only holds so much paper"
            ),
            ReadError::Binary => write!(f, "that's not text I can read"),
            ReadError::NotFile => write!(f, "that's not a regular file"),
            ReadError::Io(message) => write!(f, "{message}"),
        }
    }
}

pub fn read_attachment(cwd: &Path, user_path: &str) -> Result<Attachment, ReadError> {
    let user_path = user_path.trim();
    if user_path.is_empty() {
        return Err(ReadError::NotFound);
    }
    let cwd = fs::canonicalize(cwd).map_err(|err| ReadError::Io(err.to_string()))?;
    let requested = Path::new(user_path);
    let joined = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        cwd.join(requested)
    };
    let lexical = lexical_normalize(&joined);
    if !lexical.starts_with(&cwd) {
        return Err(ReadError::Escapes);
    }

    let canonical = fs::canonicalize(&joined).map_err(|_| ReadError::NotFound)?;
    if !canonical.starts_with(&cwd) {
        return Err(ReadError::Escapes);
    }

    let meta = fs::metadata(&canonical).map_err(|err| ReadError::Io(err.to_string()))?;
    if meta.is_dir() {
        return Err(ReadError::Directory);
    }
    if !meta.is_file() {
        return Err(ReadError::NotFile);
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(ReadError::TooBig);
    }

    let bytes = fs::read(&canonical).map_err(|err| ReadError::Io(err.to_string()))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(ReadError::TooBig);
    }
    let body = String::from_utf8(bytes).map_err(|_| ReadError::Binary)?;
    if body.contains('\0') {
        return Err(ReadError::Binary);
    }

    let label = user_path.replace(['\n', '\r'], " ");
    Ok(Attachment { label, body })
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "miss-minutes-files-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_a_file_inside_the_working_directory() {
        let root = scratch("inside");
        let cwd = root.join("work");
        fs::create_dir(&cwd).unwrap();
        fs::write(cwd.join("note.txt"), "hello, sugar").unwrap();

        let attached = read_attachment(&cwd, "note.txt").unwrap();
        assert_eq!(attached.body, "hello, sugar");
        assert_eq!(attached.label, "note.txt");

        let absolute = cwd.join("note.txt");
        let attached = read_attachment(&cwd, absolute.to_str().unwrap()).unwrap();
        assert_eq!(attached.body, "hello, sugar");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_parent_paths_even_when_the_target_is_missing() {
        let root = scratch("parents");
        let cwd = root.join("work");
        fs::create_dir(&cwd).unwrap();
        fs::write(root.join("secret.txt"), "nope").unwrap();

        let err = read_attachment(&cwd, "../secret.txt").unwrap_err();
        assert_eq!(err, ReadError::Escapes);
        let err = read_attachment(&cwd, "../missing.txt").unwrap_err();
        assert_eq!(err, ReadError::Escapes);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_absolute_paths_outside_the_working_directory() {
        let root = scratch("absolute");
        let cwd = root.join("work");
        fs::create_dir(&cwd).unwrap();
        let outside = root.join("secret.txt");
        fs::write(&outside, "nope").unwrap();

        let err = read_attachment(&cwd, outside.to_str().unwrap()).unwrap_err();
        assert_eq!(err, ReadError::Escapes);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_oversized_and_binary_files() {
        let root = scratch("bytes");
        let cwd = root.join("work");
        fs::create_dir(&cwd).unwrap();
        fs::write(
            cwd.join("big.txt"),
            vec![b'a'; (MAX_FILE_BYTES as usize) + 1],
        )
        .unwrap();
        fs::write(cwd.join("bin.dat"), [0xff, 0xfe, 0xfd]).unwrap();

        assert_eq!(
            read_attachment(&cwd, "big.txt").unwrap_err(),
            ReadError::TooBig
        );
        assert_eq!(
            read_attachment(&cwd, "bin.dat").unwrap_err(),
            ReadError::Binary
        );
        assert_eq!(
            read_attachment(&cwd, ".").unwrap_err(),
            ReadError::Directory
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_that_leave_the_working_directory() {
        let root = scratch("symlink");
        let cwd = root.join("work");
        fs::create_dir(&cwd).unwrap();
        let outside = root.join("secret.txt");
        fs::write(&outside, "nope").unwrap();
        let inside = cwd.join("note.txt");
        fs::write(&inside, "fine").unwrap();
        std::os::unix::fs::symlink(&outside, cwd.join("escape.txt")).unwrap();
        std::os::unix::fs::symlink(&inside, cwd.join("alias.txt")).unwrap();

        assert_eq!(
            read_attachment(&cwd, "escape.txt").unwrap_err(),
            ReadError::Escapes
        );
        let alias = read_attachment(&cwd, "alias.txt").unwrap();
        assert_eq!(alias.body, "fine");
        let _ = fs::remove_dir_all(&root);
    }
}
