//! Git status / diff / actions for a bot's working folder (uses the user's `git`).

use serde::Serialize;
use std::process::Command;

fn git(cwd: &str, path_env: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").args(args).current_dir(cwd).env("PATH", path_env).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[derive(Serialize, Default)]
pub struct FileChange {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub added: u32,
    pub removed: u32,
}

#[derive(Serialize, Default)]
pub struct Status {
    pub is_repo: bool,
    pub root: String,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileChange>,
    pub added: u32,
    pub removed: u32,
}

pub fn status(cwd: &str, p: &str) -> Status {
    let Ok(root) = git(cwd, p, &["rev-parse", "--show-toplevel"]) else { return Status::default() };
    let root = root.trim().to_string();
    let mut st = Status { is_repo: true, root: root.clone(), ..Default::default() };
    if let Ok(out) = git(&root, p, &["status", "--porcelain=v1", "-b", "-uall"]) {
        for line in out.lines() {
            if let Some(b) = line.strip_prefix("## ") {
                st.branch = b.split("...").next().unwrap_or(b).to_string();
                if let Some(i) = b.find("[ahead ") {
                    st.ahead = b[i + 7..].split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()).unwrap_or(0);
                }
                if let Some(i) = b.find("behind ") {
                    st.behind = b[i + 7..].split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()).unwrap_or(0);
                }
                continue;
            }
            if line.len() < 4 {
                continue;
            }
            let (x, y) = (&line[0..1], &line[1..2]);
            let mut path = line[3..].to_string();
            if let Some((_, to)) = path.split_once(" -> ") {
                path = to.to_string();
            }
            let status = if x == "?" { "untracked" } else if x == "A" || y == "A" { "added" } else if x == "D" || y == "D" { "deleted" } else if x == "R" { "renamed" } else { "modified" };
            st.files.push(FileChange { path: path.trim_matches('"').to_string(), status: status.into(), staged: x != " " && x != "?", ..Default::default() });
        }
    }
    let numstat = git(&root, p, &["diff", "HEAD", "--numstat"]).or_else(|_| git(&root, p, &["diff", "--numstat"])).unwrap_or_default();
    for line in numstat.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() == 3 {
            if let Some(f) = st.files.iter_mut().find(|f| f.path == parts[2]) {
                f.added = parts[0].parse().unwrap_or(0);
                f.removed = parts[1].parse().unwrap_or(0);
            }
        }
    }
    for f in st.files.iter_mut().filter(|f| f.status == "untracked") {
        f.added = std::fs::read_to_string(std::path::Path::new(&root).join(&f.path)).map(|s| s.lines().count() as u32).unwrap_or(0);
    }
    st.added = st.files.iter().map(|f| f.added).sum();
    st.removed = st.files.iter().map(|f| f.removed).sum();
    st
}

pub fn diff(root: &str, p: &str, file: &str, untracked: bool) -> Result<String, String> {
    if untracked {
        let out = Command::new("git").args(["diff", "--no-index", "--", "/dev/null", file]).current_dir(root).env("PATH", p).output().map_err(|e| e.to_string())?;
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    git(root, p, &["diff", "HEAD", "--", file]).or_else(|_| git(root, p, &["diff", "--", file]))
}

pub fn action(root: &str, p: &str, action: &str, file: Option<&str>, message: Option<&str>) -> Result<String, String> {
    match (action, file) {
        ("stage", Some(f)) => git(root, p, &["add", "--", f]),
        ("unstage", Some(f)) => git(root, p, &["restore", "--staged", "--", f]),
        ("discard", Some(f)) => {
            // untracked files are removed with clean; tracked ones restored from HEAD
            let tracked = git(root, p, &["ls-files", "--error-unmatch", "--", f]).is_ok();
            if tracked {
                git(root, p, &["restore", "--staged", "--worktree", "--source=HEAD", "--", f])
            } else {
                git(root, p, &["clean", "-f", "--", f])
            }
        }
        ("stage_all", _) => git(root, p, &["add", "-A"]),
        ("commit", _) => {
            let m = message.filter(|m| !m.trim().is_empty()).ok_or("Commit message is required")?;
            git(root, p, &["commit", "-m", m])
        }
        _ => Err(format!("Unknown git action {action}")),
    }
}

/// When each file was last committed (ms since epoch; 0 if never), for working out who changed it since.
pub fn last_commit_ms(root: &str, p: &str, files: &[String]) -> Vec<i64> {
    files
        .iter()
        .map(|f| git(root, p, &["log", "-1", "--format=%ct", "--", f]).ok().and_then(|s| s.trim().parse::<i64>().ok()).map(|s| s * 1000).unwrap_or(0))
        .collect()
}
