use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRepo {
    pub path: PathBuf,
    pub workspace: PathBuf,
    pub relative_path: String,
    pub name: String,
}

/// Finds git repositories under the given workspaces.
/// Skips `tmp`, `node_modules` and hidden dirs, never follows symlinks and
/// never descends into a repository.
pub fn discover(workspaces: &[String]) -> Vec<FoundRepo> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut result = Vec::new();
    for ws in workspaces {
        let root = PathBuf::from(ws);
        let mut found = Vec::new();
        walk(&root, &root, 0, &mut found);
        found.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
        for repo in found {
            if seen.insert(repo.path.clone()) {
                result.push(repo);
            }
        }
    }
    result
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<FoundRepo>) {
    // The workspace root may be a symlink to a directory; children are never followed.
    let meta = if depth == 0 {
        fs::metadata(dir)
    } else {
        fs::symlink_metadata(dir)
    };
    let Ok(meta) = meta else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    if dir.join(".git").exists() {
        out.push(make_repo(root, dir));
        return;
    }
    if depth >= MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "tmp" || name == "node_modules" || name.starts_with('.') {
            continue;
        }
        walk(root, &entry.path(), depth + 1, out);
    }
}

fn make_repo(root: &Path, dir: &Path) -> FoundRepo {
    let relative_path = match dir.strip_prefix(root) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
        _ => ".".to_string(),
    };
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.to_string_lossy().into_owned());
    FoundRepo {
        path: dir.to_path_buf(),
        workspace: root.to_path_buf(),
        relative_path,
        name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn mkdir(root: &Path, rel: &str) {
        fs::create_dir_all(root.join(rel)).unwrap();
    }

    fn ws(dir: &TempDir) -> Vec<String> {
        vec![dir.path().to_string_lossy().into_owned()]
    }

    #[test]
    fn finds_nested_repos() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "a/.git");
        mkdir(t.path(), "b/c/.git");
        mkdir(t.path(), "d");
        fs::write(t.path().join("d/.git"), "gitdir: ../x").unwrap();
        let repos = discover(&ws(&t));
        let rel: Vec<_> = repos.iter().map(|r| r.relative_path.as_str()).collect();
        assert_eq!(rel, vec!["a", "b/c", "d"]);
        assert_eq!(repos[1].name, "c");
    }

    #[test]
    fn skips_tmp_node_modules_and_hidden() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "tmp/x/.git");
        mkdir(t.path(), "node_modules/y/.git");
        mkdir(t.path(), ".cache/z/.git");
        assert!(discover(&ws(&t)).is_empty());
    }

    #[test]
    fn does_not_descend_into_repo() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "a/.git");
        mkdir(t.path(), "a/sub/.git");
        let repos = discover(&ws(&t));
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].relative_path, "a");
    }

    #[test]
    fn workspace_itself_is_repo() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), ".git");
        let repos = discover(&ws(&t));
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].relative_path, ".");
        assert_eq!(repos[0].path, t.path());
    }

    #[test]
    fn missing_workspace_is_skipped() {
        let repos = discover(&["/nonexistent/path/for/git-events-monitor".to_string()]);
        assert!(repos.is_empty());
    }

    #[test]
    fn respects_max_depth_6() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "1/2/3/4/5/6/.git");
        mkdir(t.path(), "1/2/3/4/5/6/7/.git");
        mkdir(t.path(), "x/1/2/3/4/5/6/7/.git");
        let repos = discover(&ws(&t));
        let rel: Vec<_> = repos.iter().map(|r| r.relative_path.as_str()).collect();
        assert_eq!(rel, vec!["1/2/3/4/5/6"]);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_workspace_root_is_walked() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "real/a/.git");
        mkdir(t.path(), "real/link_target/b/.git");
        let link = t.path().join("ws");
        std::os::unix::fs::symlink(t.path().join("real"), &link).unwrap();
        std::os::unix::fs::symlink(
            t.path().join("real/link_target"),
            t.path().join("real/child_link"),
        )
        .unwrap();
        let repos = discover(&[link.to_string_lossy().into_owned()]);
        let rel: Vec<_> = repos.iter().map(|r| r.relative_path.as_str()).collect();
        assert_eq!(rel, vec!["a", "link_target/b"]);
    }

    #[test]
    fn deduplicates_by_path() {
        let t = TempDir::new().unwrap();
        mkdir(t.path(), "a/.git");
        let w = ws(&t);
        let repos = discover(&[w[0].clone(), w[0].clone()]);
        assert_eq!(repos.len(), 1);
    }
}
