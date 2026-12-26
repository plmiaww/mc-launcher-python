//! Small shared helpers: offline UUIDs, username validation, hashing,
//! maven coordinate parsing and path utilities.

use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};

use crate::error::{AppError, Result};

/// Deterministic offline-mode UUID for a username.
///
/// Mirrors the vanilla/offline-mode algorithm: MD5 of `OfflinePlayer:<name>`
/// with the UUID version (3) and variant bits applied.
pub fn offline_uuid(username: &str) -> String {
    let digest = md5::compute(format!("OfflinePlayer:{username}"));
    let mut bytes = digest.0;
    bytes[6] = (bytes[6] & 0x0F) | 0x30; // version 3
    bytes[8] = (bytes[8] & 0x3F) | 0x80; // RFC 4122 variant
    format!(
        "{}-{}-{}-{}-{}",
        hex(&bytes[0..4]),
        hex(&bytes[4..6]),
        hex(&bytes[6..8]),
        hex(&bytes[8..10]),
        hex(&bytes[10..16])
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Validates a Minecraft username. Returns `Ok(())` or a human-readable error.
pub fn validate_username(username: &str) -> std::result::Result<(), String> {
    if username.is_empty() {
        return Err("Nazwa gracza nie może być pusta.".to_string());
    }
    if username.chars().any(char::is_whitespace) {
        return Err("Nazwa gracza nie może zawierać spacji.".to_string());
    }
    if !username.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err("Nazwa gracza może zawierać tylko litery, cyfry i podkreślenia (_).".to_string());
    }
    let len = username.chars().count();
    if !(3..=16).contains(&len) {
        return Err("Nazwa gracza musi mieć od 3 do 16 znaków.".to_string());
    }
    Ok(())
}

/// SHA-1 of a byte slice, hex encoded (lowercase).
pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex(hasher.finalize().as_slice())
}

/// SHA-1 of a file, hex encoded. Streams the file in chunks.
pub fn sha1_hex_of_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)
        .map_err(|e| AppError::Io(std::io::Error::new(e.kind(), format!("{}: {e}", path.display()))))?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(hasher.finalize().as_slice()))
}

/// Converts a maven coordinate (`group:artifact:version[:classifier][@ext]`)
/// into a path relative to the `libraries` directory.
///
/// Example: `org.ow2.asm:asm:9.10.1` ->
/// `org/ow2/asm/asm/9.10.1/asm-9.10.1.jar`
pub fn maven_relative_path(name: &str) -> Result<PathBuf> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return Err(AppError::Other(format!(
            "invalid maven coordinate '{name}' (expected group:artifact:version)"
        )));
    }
    let group = parts[0];
    let artifact = parts[1];
    let (version, ext) = match parts[2].split_once('@') {
        Some((v, e)) => (v, e),
        None => (parts[2], "jar"),
    };
    let extras = &parts[3..];

    let mut filename = format!("{artifact}-{version}");
    for extra in extras {
        filename.push('-');
        filename.push_str(extra);
    }
    filename.push('.');
    filename.push_str(ext);

    let mut path = PathBuf::new();
    for part in group.split('.') {
        path.push(part);
    }
    path.push(artifact);
    path.push(version);
    path.push(filename);
    Ok(path)
}

/// Removes characters that are unsafe in file names.
pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed
    }
}

/// `;` on Windows, `:` elsewhere — used to join classpath entries.
pub fn classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

/// Mojang rule OS name for the current platform.
pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn is_64bit() -> bool {
    cfg!(target_pointer_width = "64")
}

/// Best-effort OS version string used by rule `os.version` matching
/// (Windows: `major.minor`, like Java's `os.version`; Unix: `uname -r`).
pub fn system_os_version() -> String {
    use std::sync::OnceLock;
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION
        .get_or_init(|| {
            if cfg!(windows) {
                if let Ok(output) = std::process::Command::new("cmd").args(["/C", "ver"]).output() {
                    let text = String::from_utf8_lossy(&output.stdout);
                    if let Some((_, rest)) = text.split_once('[') {
                        let mut parts = rest.split('.').take(2).filter_map(|p| {
                            p.chars()
                                .take_while(char::is_ascii_digit)
                                .collect::<String>()
                                .parse::<u32>()
                                .ok()
                        });
                        if let (Some(major), Some(minor)) = (parts.next(), parts.next()) {
                            return format!("{major}.{minor}");
                        }
                    }
                }
                "10.0".to_string()
            } else {
                std::process::Command::new("uname")
                    .arg("-r")
                    .output()
                    .ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            }
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_matches_reference_vectors() {
        // Vectors produced by the reference (Python) implementation.
        assert_eq!(offline_uuid("Player"), "a01e3843-e521-3998-958a-f459800e4d11");
        assert_eq!(offline_uuid("Test"), "444cf323-978c-3e83-9288-612345bfec67");
        assert_eq!(offline_uuid("Steve"), "5627dd98-e6be-3c21-b8a8-e92344183641");
    }

    #[test]
    fn offline_uuid_is_stable_and_distinct() {
        assert_eq!(offline_uuid("Steve"), offline_uuid("Steve"));
        assert_ne!(offline_uuid("Steve"), offline_uuid("Alex"));
    }

    #[test]
    fn username_validation() {
        assert!(validate_username("Steve").is_ok());
        assert!(validate_username("Nick_Name").is_ok());
        assert!(validate_username("ab").is_err()); // too short
        assert!(validate_username(&"a".repeat(17)).is_err()); // too long
        assert!(validate_username("").is_err());
        assert!(validate_username("has space").is_err());
        assert!(validate_username("za!bada").is_err());
    }

    #[test]
    fn sha1_known_vector() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn maven_path_conversion() {
        assert_eq!(
            maven_relative_path("org.ow2.asm:asm:9.10.1").unwrap(),
            Path::new("org/ow2/asm/asm/9.10.1/asm-9.10.1.jar")
        );
        assert_eq!(
            maven_relative_path("org.lwjgl:lwjgl:3.3.1:natives-windows").unwrap(),
            Path::new("org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar")
        );
        assert_eq!(
            maven_relative_path("com.example:lib:1.0@zip").unwrap(),
            Path::new("com/example/lib/1.0/lib-1.0.zip")
        );
        assert!(maven_relative_path("bogus").is_err());
    }

    #[test]
    fn sanitize_filename_works() {
        assert_eq!(sanitize_filename("sodium-fabric.jar"), "sodium-fabric.jar");
        assert_eq!(sanitize_filename("a/b\\c:d"), "a_b_c_d");
        assert_eq!(sanitize_filename("..."), "download");
    }
}
