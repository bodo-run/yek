use git2;
use path_slash::PathBufExt;
use regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
};
use tracing::debug;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PriorityRule {
    pub pattern: String,
    pub score: i32,
}

/// Determine final priority of a file by scanning the priority list
/// in descending order of score.
pub fn get_file_priority(path: &str, rules: &[PriorityRule]) -> i32 {
    let mut priority = 0;
    for rule in rules {
        if let Ok(re) = regex::Regex::new(&rule.pattern) {
            if re.is_match(path) {
                priority += rule.score;
            }
        }
    }
    priority
}

/// Calculate file priority including category-based offset
pub fn get_file_priority_with_category(
    path: &str,
    rules: &[PriorityRule],
    category_weights: &crate::category::CategoryWeights,
) -> (i32, crate::category::FileCategory) {
    let category = crate::category::categorize_file(path);
    let rule_priority = get_file_priority(path, rules);
    let category_offset = category_weights.get_offset(category);
    let total_priority = rule_priority + category_offset;

    debug!(
        "File: {} | Category: {} | Rule priority: {} | Category offset: {} | Total: {}",
        path,
        category.name(),
        rule_priority,
        category_offset,
        total_priority
    );

    (total_priority, category)
}

/// Rank-based approach to compute how "recent" each file is (0=oldest, 1=newest).
/// Then scale it to a user-defined or default max boost.
pub fn compute_recentness_boost(
    commit_times: &HashMap<String, u64>,
    max_boost: i32,
) -> HashMap<String, i32> {
    if commit_times.is_empty() {
        return HashMap::new();
    }

    // Sort by ascending commit time => first is oldest
    let mut sorted: Vec<(&String, &u64)> = commit_times.iter().collect();
    sorted.sort_by_key(|(_, t)| **t);

    // If there's only one file, or zero, no boosts make sense
    if sorted.len() <= 1 {
        let mut single = HashMap::new();
        for file in commit_times.keys() {
            single.insert(file.clone(), 0);
        }
        return single;
    }

    let mut result = HashMap::new();
    let oldest_time = *sorted.first().unwrap().1;
    let newest_time = *sorted.last().unwrap().1;
    let time_range = newest_time.saturating_sub(oldest_time) as f64;

    // If all files have the same timestamp, they should all get the same boost
    if time_range == 0.0 {
        for (path, _) in sorted {
            result.insert(path.clone(), 0);
        }
        return result;
    }

    // Calculate boost based on time difference from oldest file
    for (path, time) in sorted {
        let time_diff = (*time - oldest_time) as f64;
        let rank = time_diff / time_range; // 0.0..1.0 (older files get lower rank)
        let boost = (rank * max_boost as f64).round() as i32; // Newer files get higher boost
        result.insert(path.clone(), boost);
    }
    result
}

/// Resolve a path to a normalized absolute path without touching the filesystem.
pub(crate) fn absolute_path(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };

    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
        }
    }

    if normalized.as_os_str().is_empty() {
        absolute
    } else {
        normalized
    }
}

#[cfg(windows)]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(not(windows))]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// Build a stable string key for a file path used by the recency boost map.
/// Existing paths resolve symlinks and normalize the same way the file walker
/// does, so symlinked input directories still match their Git history keys.
pub(crate) fn path_key(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| absolute_path(path));
    strip_verbatim_prefix(&resolved)
        .to_string_lossy()
        .into_owned()
}

fn find_repo_root(repo_path: &Path) -> Option<PathBuf> {
    let mut current = std::fs::canonicalize(repo_path)
        .map(|path| strip_verbatim_prefix(&path))
        .unwrap_or_else(|_| absolute_path(repo_path));
    loop {
        if current.join(".git").exists() {
            return Some(current);
        }
        if !current.pop() {
            return None;
        }
    }
}

fn git_path_string(path: &Path) -> String {
    path.to_path_buf()
        .to_slash()
        .map(|value| value.into_owned())
        .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"))
}

fn record_git_change(
    path: &Path,
    seen: &mut HashSet<String>,
    commit_times: &mut HashMap<String, u64>,
    time: u64,
) {
    let key = git_path_string(path);
    if seen.insert(key.clone()) {
        commit_times.insert(key, time);
    }
}

fn tombstone_git_path(path: &Path, seen: &mut HashSet<String>) {
    seen.insert(git_path_string(path));
}

/// libgit2 presents a shallow boundary commit as having no parents. Check the
/// raw commit header so we do not mistake it for a root commit.
fn commit_has_recorded_parent(repo: &git2::Repository, oid: git2::Oid) -> bool {
    let Ok(odb) = repo.odb() else {
        return false;
    };
    let Ok(object) = odb.read(oid) else {
        return false;
    };
    object
        .data()
        .split(|&byte| byte == b'\n')
        .take_while(|line| !line.is_empty())
        .any(|line| line.starts_with(b"parent "))
}

/// Get the commit time of the most recent change to each file using git2,
/// together with the repository root the paths are relative to.
pub(crate) fn get_recent_commit_times_git2_with_root(
    repo_path: &Path,
    max_commits: usize,
) -> Option<(PathBuf, HashMap<String, u64>)> {
    let repo_root = find_repo_root(repo_path)?;
    let repo = match git2::Repository::open(&repo_root) {
        Ok(repo) => repo,
        Err(_) => {
            debug!("Not a Git repository or unable to open: {:?}", repo_root);
            return None;
        }
    };

    let mut revwalk = match repo.revwalk() {
        Ok(revwalk) => revwalk,
        Err(_) => {
            debug!("Unable to get revwalk for: {:?}", repo_root);
            return None;
        }
    };

    if let Err(e) = revwalk.push_head() {
        debug!("Unable to push HEAD to revwalk: {:?} in {:?}", e, repo_root);
        return None;
    }
    revwalk.set_sorting(git2::Sort::TIME).ok()?;
    if let Err(e) = revwalk.simplify_first_parent() {
        debug!(
            "Unable to simplify revwalk to first-parent history in {:?}: {:?}",
            repo_root, e
        );
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut commit_times = HashMap::new();

    for oid_result in revwalk.take(max_commits) {
        let oid = match oid_result {
            Ok(oid) => oid,
            Err(e) => {
                debug!("Error during revwalk iteration: {:?}", e);
                continue;
            }
        };

        let commit = match repo.find_commit(oid) {
            Ok(commit) => commit,
            Err(e) => {
                debug!("Failed to find commit for OID {:?}: {:?}", oid, e);
                continue;
            }
        };
        let tree = match commit.tree() {
            Ok(tree) => tree,
            Err(e) => {
                debug!("Failed to get tree for commit {:?}: {:?}", oid, e);
                continue;
            }
        };

        let parent_tree = if commit.parent_count() == 0 {
            if commit_has_recorded_parent(&repo, oid) {
                debug!(
                    "Skipping shallow boundary commit {:?} with unavailable parent",
                    oid
                );
                continue;
            }
            None
        } else {
            match commit.parent(0).and_then(|parent| parent.tree()) {
                Ok(tree) => Some(tree),
                Err(e) => {
                    // The parent may be missing in a shallow clone. Do not treat
                    // the boundary commit as if every file was added there.
                    debug!(
                        "Skipping commit {:?} with unavailable parent tree: {:?}",
                        oid, e
                    );
                    continue;
                }
            }
        };

        let diff = match repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), None) {
            Ok(diff) => diff,
            Err(e) => {
                debug!("Failed to diff commit {:?}: {:?}", oid, e);
                continue;
            }
        };

        let time = commit.time().seconds().max(0) as u64;
        for delta in diff.deltas() {
            match delta.status() {
                git2::Delta::Added | git2::Delta::Modified | git2::Delta::Typechange => {
                    if let Some(path) = delta.new_file().path() {
                        record_git_change(path, &mut seen, &mut commit_times, time);
                    }
                }
                git2::Delta::Deleted => {
                    if let Some(path) = delta.old_file().path() {
                        tombstone_git_path(path, &mut seen);
                    }
                }
                git2::Delta::Renamed => {
                    if let Some(path) = delta.old_file().path() {
                        tombstone_git_path(path, &mut seen);
                    }
                    if let Some(path) = delta.new_file().path() {
                        record_git_change(path, &mut seen, &mut commit_times, time);
                    }
                }
                git2::Delta::Copied => {
                    if let Some(path) = delta.new_file().path() {
                        record_git_change(path, &mut seen, &mut commit_times, time);
                    }
                }
                _ => {}
            }
        }
    }

    Some((repo_root, commit_times))
}

/// Get the commit time of the most recent change to each file using git2.
/// Returns a map from file path (relative to the repo root) to last commit Unix time.
/// If Git or .git folder is missing, returns None instead of erroring.
/// Only considers up to `max_commits` most recent commits.
pub fn get_recent_commit_times_git2(
    repo_path: &Path,
    max_commits: usize,
) -> Option<HashMap<String, u64>> {
    get_recent_commit_times_git2_with_root(repo_path, max_commits).map(|(_, times)| times)
}
