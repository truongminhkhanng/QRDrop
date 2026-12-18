//! Immutable receiver approval input, validated before opening any files.

use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct FileOffer {
    pub path: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, PartialEq, Eq)]
pub enum ManifestError {
    FileCount,
    FileSize,
    TotalSize,
    UnsafePath,
    ConflictingPath,
}

pub struct ManifestLimits {
    pub files: usize,
    pub bytes_per_file: u64,
    pub bytes_per_transfer: u64,
    pub path_bytes: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    files: Vec<FileOffer>,
    total_bytes: u64,
}

impl Manifest {
    pub fn validate(files: Vec<FileOffer>, limits: ManifestLimits) -> Result<Self, ManifestError> {
        if files.is_empty() || files.len() > limits.files {
            return Err(ManifestError::FileCount);
        }

        let mut total_bytes = 0_u64;
        let mut file_paths = BTreeSet::new();
        for file in &files {
            if file.bytes > limits.bytes_per_file {
                return Err(ManifestError::FileSize);
            }

            total_bytes = total_bytes
                .checked_add(file.bytes)
                .filter(|total| *total <= limits.bytes_per_transfer)
                .ok_or(ManifestError::TotalSize)?;

            if file.path.len() > limits.path_bytes
                || file
                    .path
                    .split('/')
                    .any(|segment| !is_portable_segment(segment))
            {
                return Err(ManifestError::UnsafePath);
            }

            if !file_paths.insert(file.path.to_lowercase()) {
                return Err(ManifestError::ConflictingPath);
            }
        }

        for path in &file_paths {
            for (parent, _) in path.rmatch_indices('/') {
                if file_paths.contains(&path[..parent]) {
                    return Err(ManifestError::ConflictingPath);
                }
            }
        }

        Ok(Self { files, total_bytes })
    }

    pub fn files(&self) -> &[FileOffer] {
        &self.files
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

fn is_portable_segment(segment: &str) -> bool {
    if segment.is_empty()
        || segment.ends_with([' ', '.'])
        || segment.chars().any(|ch| {
            ch.is_control() || matches!(ch, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
    {
        return false;
    }

    let stem = segment.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }

    !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(path: &str, bytes: u64) -> FileOffer {
        FileOffer {
            path: path.into(),
            bytes,
            sha256: [0; 32],
        }
    }

    fn limits() -> ManifestLimits {
        ManifestLimits {
            files: 4,
            bytes_per_file: u64::MAX,
            bytes_per_transfer: u64::MAX,
            path_bytes: 1024,
        }
    }

    #[test]
    fn protects_portable_paths() {
        for path in [
            "a/../b",
            "/root",
            "a//b",
            "C:/x",
            "file:stream",
            "a\\b",
            "NUL.txt",
            "LPT².png",
            "a.",
        ] {
            assert_eq!(
                Manifest::validate(vec![offer(path, 1)], limits()),
                Err(ManifestError::UnsafePath),
                "{path}"
            );
        }
    }

    #[test]
    fn rejects_duplicates_and_file_directory_conflicts_in_both_orders() {
        for (first, second) in [("a", "A"), ("a", "a/b"), ("A/b", "a")] {
            assert_eq!(
                Manifest::validate(vec![offer(first, 1), offer(second, 1)], limits()),
                Err(ManifestError::ConflictingPath)
            );
        }
    }

    #[test]
    fn rejects_overflow_and_retains_original_names() {
        assert_eq!(
            Manifest::validate(vec![offer("a", u64::MAX), offer("b", 1)], limits()),
            Err(ManifestError::TotalSize)
        );
        let manifest = Manifest::validate(vec![offer("Ảnh/IMG.DNG", 5)], limits()).unwrap();
        assert_eq!(manifest.files()[0].path, "Ảnh/IMG.DNG");
        assert_eq!(manifest.total_bytes(), 5);
    }
}
