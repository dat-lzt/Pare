use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use super::error::{ErrorCode, PareError};

pub fn sibling_output(dir: &Path) -> PathBuf {
    let mut next = dir.file_name().unwrap_or_default().to_os_string();
    next.push("-pare");
    dir.parent().unwrap_or(dir).join(next)
}

pub fn zip_output(zip_path: &Path) -> PathBuf {
    let mut next = zip_path.file_stem().unwrap_or_default().to_os_string();
    next.push("-pare");
    zip_path.parent().unwrap_or(zip_path).join(next)
}

pub fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn output_nested_in_input(output: &Path, roots: &[String]) -> bool {
    let output = normalize_lexical(output);
    roots.iter().any(|root| {
        let root = normalize_lexical(Path::new(root));
        output == root || output.starts_with(&root)
    })
}

pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, PareError> {
    let mut out = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return Err(PareError::new(ErrorCode::InvalidPath)),
        }
    }
    if !out.starts_with(root) {
        return Err(PareError::new(ErrorCode::OutputPathEscape));
    }
    Ok(out)
}

pub fn unique_candidate_path(path: PathBuf, exists: impl Fn(&Path) -> bool) -> PathBuf {
    if !exists(&path) {
        return path;
    }
    let parent = path.parent().unwrap_or(Path::new("")).to_path_buf();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    for n in 2..10_000 {
        let name = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let candidate = parent.join(name);
        if !exists(&candidate) {
            return candidate;
        }
    }
    path
}

pub fn unique_zip_name(used: &mut HashSet<String>, name: &str) -> String {
    let normalized = name.trim().replace('\\', "/");
    let trimmed = normalized.trim_start_matches('/');
    let trimmed = if trimmed.is_empty() { "image" } else { trimmed };
    if used.insert(trimmed.to_string()) {
        return trimmed.to_string();
    }
    let path = Path::new(trimmed);
    let stem = path.file_stem().and_then(|item| item.to_str()).unwrap_or("image");
    let ext = path.extension().and_then(|item| item.to_str()).unwrap_or("");
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    for index in 2..10_000 {
        let file = if ext.is_empty() {
            format!("{stem}-{index}")
        } else {
            format!("{stem}-{index}.{ext}")
        };
        let next = match parent {
            Some(dir) => format!("{}/{file}", dir.to_string_lossy().replace('\\', "/")),
            None => file,
        };
        if used.insert(next.clone()) {
            return next;
        }
    }
    trimmed.to_string()
}

pub fn delta_ratio(input_bytes: u64, output_bytes: u64) -> Option<f64> {
    if input_bytes == 0 {
        return Some(0.0);
    }
    Some((output_bytes as f64 - input_bytes as f64) / input_bytes as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_segments() {
        assert!(safe_join(Path::new("/tmp/out"), "../secret.webp").is_err());
        assert!(safe_join(Path::new("/tmp/out"), "/etc/passwd").is_err());
        assert_eq!(
            safe_join(Path::new("/tmp/out"), "a/b.webp").unwrap(),
            PathBuf::from("/tmp/out/a/b.webp")
        );
    }

    #[test]
    fn rejects_nested_output() {
        assert!(output_nested_in_input(
            Path::new("/tmp/in/sub"),
            &["/tmp/in".into()]
        ));
        assert!(!output_nested_in_input(
            Path::new("/tmp/in-pare"),
            &["/tmp/in".into()]
        ));
    }

    #[test]
    fn increments_duplicate_names() {
        let next = unique_candidate_path(PathBuf::from("/out/cover.webp"), |p| {
            p == Path::new("/out/cover.webp") || p == Path::new("/out/cover-2.webp")
        });
        assert_eq!(next, PathBuf::from("/out/cover-3.webp"));
    }

    #[test]
    fn deduplicates_zip_names_preserving_parent() {
        let mut used = HashSet::new();
        assert_eq!(unique_zip_name(&mut used, "a/b.png"), "a/b.png");
        assert_eq!(unique_zip_name(&mut used, "a/b.png"), "a/b-2.png");
    }
}
