use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use stackkey_core::Task;
use thiserror::Error;

/// Larger than each task that the core accepts.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum InputError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("the task is too large")]
    TooLarge,
    #[error("the task is not UTF-8 or UTF-16 text")]
    Encoding,
    #[error("the task is not correct JSON: {0}. `stackkey-cli guide` shows the format")]
    Json(#[from] serde_json::Error),
}

/// Reads a task from a file, or from `stdin` if the path is `-`.
pub fn read_task(path: &Path, stdin: &mut impl Read) -> Result<Task, InputError> {
    let bytes = if path == Path::new("-") {
        read(stdin)
    } else {
        fs::File::open(path).and_then(|mut file| read(&mut file))
    }
    .map_err(|source| InputError::Read {
        path: path.to_owned(),
        source,
    })?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(InputError::TooLarge);
    }
    Ok(serde_json::from_str(&decode(&bytes)?)?)
}

fn read(source: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Windows PowerShell writes files as UTF-16, or as UTF-8 with a byte order
/// mark. JSON permits neither of them.
fn decode(bytes: &[u8]) -> Result<String, InputError> {
    let text = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (pairs, []) = rest.as_chunks::<2>() else {
            return Err(InputError::Encoding);
        };
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        String::from_utf16(&units).ok()
    } else {
        let rest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        String::from_utf8(rest.to_vec()).ok()
    };
    text.ok_or(InputError::Encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"name":"Şarkı","steps":[]}"#;

    fn parse(bytes: &[u8]) -> Result<Task, InputError> {
        read_task(Path::new("-"), &mut &*bytes)
    }

    #[test]
    fn files_from_windows_powershell_are_readable() {
        let utf8 = [&[0xEF, 0xBB, 0xBF], JSON.as_bytes()].concat();
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(JSON.encode_utf16().flat_map(u16::to_le_bytes));
        for bytes in [JSON.as_bytes(), &utf8, &utf16] {
            assert_eq!(parse(bytes).unwrap().name, "Şarkı");
        }
        utf16.push(0);
        assert!(matches!(parse(&utf16), Err(InputError::Encoding)));
    }

    #[test]
    fn a_task_comes_from_a_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("task.json");
        assert!(matches!(
            read_task(&path, &mut io::empty()),
            Err(InputError::Read { .. })
        ));
        fs::write(&path, JSON).unwrap();
        assert!(read_task(&path, &mut io::empty()).is_ok());
    }

    #[test]
    fn incorrect_input_is_refused() {
        assert!(matches!(parse(b"{"), Err(InputError::Json(_))));
        assert!(matches!(
            parse(br#"{"name":"x","steps":[],"run":true}"#),
            Err(InputError::Json(_))
        ));
        let large = vec![b' '; usize::try_from(MAX_BYTES).unwrap() + 1];
        assert!(matches!(parse(&large), Err(InputError::TooLarge)));
    }
}
