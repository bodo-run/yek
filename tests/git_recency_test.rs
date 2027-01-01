#[cfg(test)]
mod git_recency_tests {
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;
    use std::process::Command as StdCommand;
    use std::sync::Arc;

    use assert_cmd::Command;
    use tempfile::tempdir;
    use yek::config::YekConfig;
    use yek::models::{InputConfig, OutputConfig, ProcessingConfig, RepositoryInfo};
    use yek::parallel::{process_files_parallel, ParallelFileProcessor};
    use yek::pipeline::ProcessingContext;
    use yek::priority::get_recent_commit_times_git2;
    use yek::repository::{RealFileSystem, RepositoryFactory};
    use yek::serialize_repo;

    const TIME_2020: &str = "2020-01-01T00:00:00Z";
    const TIME_2021: &str = "2021-01-01T00:00:00Z";
    const TIME_2022: &str = "2022-01-01T00:00:00Z";
    const TIME_2023: &str = "2023-01-01T00:00:00Z";
    const EPOCH_2020: u64 = 1_577_836_800;
    const EPOCH_2021: u64 = 1_609_459_200;
    const EPOCH_2022: u64 = 1_640_995_200;
    const EPOCH_2023: u64 = 1_672_531_200;

    fn run_git(repo: &Path, args: &[&str], date: Option<&str>) {
        let mut command = StdCommand::new("git");
        command.args(args).current_dir(repo);
        if let Some(date) = date {
            command
                .env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date);
        }
        let output = command.output().expect("failed to run git");
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn init_repo(repo: &Path) {
        run_git(repo, &["init", "-q", "-b", "main"], None);
        run_git(repo, &["config", "user.name", "Test User"], None);
        run_git(repo, &["config", "user.email", "test@example.com"], None);
        run_git(repo, &["config", "commit.gpgsign", "false"], None);
    }

    fn commit_all(repo: &Path, message: &str, date: &str) {
        run_git(repo, &["add", "-A"], None);
        run_git(repo, &["commit", "-q", "-m", message], Some(date));
    }

    fn test_config(path: &Path, git_boost_max: Option<i32>, max_git_depth: i32) -> YekConfig {
        YekConfig {
            input_paths: vec![path.to_string_lossy().into_owned()],
            git_boost_max,
            max_git_depth,
            ..Default::default()
        }
    }

    fn file_url(path: &Path) -> String {
        let normalized = path.to_string_lossy().replace('\\', "/");
        if normalized.starts_with('/') {
            format!("file://{normalized}")
        } else {
            format!("file:///{normalized}")
        }
    }

    fn find_file<'a>(
        files: &'a [yek::models::ProcessedFile],
        name: &str,
    ) -> &'a yek::models::ProcessedFile {
        files
            .iter()
            .find(|file| file.rel_path.ends_with(name))
            .unwrap_or_else(|| panic!("missing processed file {name}"))
    }

    #[test]
    fn test_recent_commit_times_track_each_file_last_change() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("z_old.txt"), "old").unwrap();
        commit_all(repo, "add old file", TIME_2020);

        fs::write(repo.join("a_new.txt"), "new").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        fs::write(repo.join("z_old.txt"), "changed").unwrap();
        commit_all(repo, "change old file", TIME_2022);

        fs::write(repo.join("head.txt"), "head").unwrap();
        commit_all(repo, "add head file", TIME_2023);

        let times = get_recent_commit_times_git2(repo, 100).unwrap();
        assert_eq!(times.get("z_old.txt"), Some(&EPOCH_2022));
        assert_eq!(times.get("a_new.txt"), Some(&EPOCH_2021));
        assert_eq!(times.get("head.txt"), Some(&EPOCH_2023));
        assert_eq!(times.len(), 3);
    }

    #[test]
    fn test_recent_commit_times_skip_deleted_files() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("gone.txt"), "bye").unwrap();
        fs::write(repo.join("keep.txt"), "stay").unwrap();
        commit_all(repo, "add files", TIME_2020);

        run_git(repo, &["rm", "-q", "gone.txt"], None);
        commit_all(repo, "delete file", TIME_2021);

        let times = get_recent_commit_times_git2(repo, 100).unwrap();
        assert_eq!(times.get("keep.txt"), Some(&EPOCH_2020));
        assert!(!times.contains_key("gone.txt"));
        assert_eq!(times.len(), 1);
    }

    #[test]
    fn test_merge_resolution_keeps_first_parent_file_timestamp() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("keep.txt"), "keep").unwrap();
        commit_all(repo, "add keep", TIME_2020);

        run_git(repo, &["checkout", "-q", "-b", "side"], None);
        run_git(repo, &["rm", "-q", "keep.txt"], None);
        commit_all(repo, "delete keep on side", TIME_2021);

        run_git(repo, &["checkout", "-q", "main"], None);
        fs::write(repo.join("main.txt"), "main").unwrap();
        commit_all(repo, "add main file", TIME_2022);

        run_git(repo, &["merge", "--no-ff", "--no-commit", "side"], None);
        run_git(repo, &["checkout", "HEAD", "--", "keep.txt"], None);
        commit_all(repo, "keep file in merge", TIME_2023);

        let times = get_recent_commit_times_git2(repo, 100).unwrap();
        assert_eq!(times.get("keep.txt"), Some(&EPOCH_2020));
        assert_eq!(times.get("main.txt"), Some(&EPOCH_2022));
        assert_eq!(times.len(), 2);
    }

    #[test]
    fn test_max_git_depth_window_excludes_older_files() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("old_untouched.txt"), "old").unwrap();
        commit_all(repo, "add old file", TIME_2020);

        fs::write(repo.join("middle.txt"), "middle").unwrap();
        commit_all(repo, "add middle file", TIME_2021);

        fs::write(repo.join("newest.txt"), "newest").unwrap();
        commit_all(repo, "add newest file", TIME_2022);

        let times = get_recent_commit_times_git2(repo, 2).unwrap();
        assert_eq!(times.get("newest.txt"), Some(&EPOCH_2022));
        assert_eq!(times.get("middle.txt"), Some(&EPOCH_2021));
        assert!(!times.contains_key("old_untouched.txt"));
        assert_eq!(times.len(), 2);
    }

    #[test]
    fn test_repository_factory_records_per_file_history() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("z_old.txt"), "old").unwrap();
        commit_all(repo, "add old file", TIME_2020);
        fs::write(repo.join("a_new.txt"), "new").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        let factory = RepositoryFactory::new();
        let info = factory
            .create_repository_info(repo, &InputConfig::default())
            .unwrap();
        assert_eq!(info.commit_times.get("z_old.txt"), Some(&EPOCH_2020));
        assert_eq!(info.commit_times.get("a_new.txt"), Some(&EPOCH_2021));
    }

    #[test]
    fn test_shallow_clone_missing_parent_is_skipped() {
        let origin_dir = tempdir().unwrap();
        let origin = origin_dir.path();
        init_repo(origin);
        fs::write(origin.join("old.txt"), "old").unwrap();
        commit_all(origin, "add old", TIME_2020);
        fs::write(origin.join("recent.txt"), "recent").unwrap();
        commit_all(origin, "add recent", TIME_2021);

        let clone_dir = tempdir().unwrap();
        let clone_path = clone_dir.path().join("clone");
        run_git(
            clone_dir.path(),
            &[
                "clone",
                "-q",
                "--depth",
                "1",
                &file_url(origin),
                clone_path.to_str().unwrap(),
            ],
            None,
        );

        let times = get_recent_commit_times_git2(&clone_path, 100).unwrap();
        assert!(
            !times.contains_key("recent.txt"),
            "shallow boundary commit must not be treated as adding every file: {:?}",
            times
        );
        assert!(!times.contains_key("old.txt"));
    }

    #[test]
    fn test_serialize_repo_orders_recent_file_last() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("z_old.txt"), "old content").unwrap();
        commit_all(repo, "add old file", TIME_2020);
        fs::write(repo.join("a_new.txt"), "new content").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        let config = test_config(repo, Some(100), 100);
        let (output, _) = serialize_repo(&config).unwrap();

        let old_pos = output.find(">>>> z_old.txt").unwrap();
        let new_pos = output.find(">>>> a_new.txt").unwrap();
        assert!(
            old_pos < new_pos,
            "recent file should appear later in output: {}",
            output
        );
    }

    #[test]
    fn test_serialize_repo_boosts_subdirectory_inputs() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::write(repo.join("src/z_old.txt"), "old content").unwrap();
        commit_all(repo, "add old file", TIME_2020);
        fs::write(repo.join("src/a_new.txt"), "new content").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        let config = test_config(&repo.join("src"), Some(100), 100);
        let (output, _) = serialize_repo(&config).unwrap();

        let old_pos = output.find(">>>> z_old.txt").unwrap();
        let new_pos = output.find(">>>> a_new.txt").unwrap();
        assert!(
            old_pos < new_pos,
            "subdirectory input should still use repo history: {}",
            output
        );
    }

    #[test]
    fn test_serialize_repo_boosts_symlinked_directory_input() {
        let dir = tempdir().unwrap();
        let repo = dir.path().join("repo");
        fs::create_dir(&repo).unwrap();

        init_repo(&repo);
        fs::write(repo.join("z_old.txt"), "old content").unwrap();
        commit_all(&repo, "add old file", TIME_2020);
        fs::write(repo.join("a_new.txt"), "new content").unwrap();
        commit_all(&repo, "add new file", TIME_2021);

        let link_dir = tempdir().unwrap();
        let link = link_dir.path().join("repo-link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&repo, &link).unwrap();
        #[cfg(windows)]
        {
            if std::os::windows::fs::symlink_dir(&repo, &link).is_err() {
                let status = StdCommand::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(&link)
                    .arg(&repo)
                    .status()
                    .expect("failed to create directory link");
                assert!(status.success(), "failed to create symlink or junction");
            }
        }

        let config = test_config(&link, Some(100), 100);
        let (output, files) = serialize_repo(&config).unwrap();

        let old = find_file(&files, "z_old.txt");
        let new = find_file(&files, "a_new.txt");
        assert_eq!(
            new.priority - old.priority,
            100,
            "symlinked input directory should still receive Git recency boost: {:?}",
            files
        );
        let old_marker = format!(">>>> {}", old.rel_path);
        let new_marker = format!(">>>> {}", new.rel_path);
        let old_pos = output
            .find(&old_marker)
            .unwrap_or_else(|| panic!("missing marker {old_marker:?} in output: {output}"));
        let new_pos = output
            .find(&new_marker)
            .unwrap_or_else(|| panic!("missing marker {new_marker:?} in output: {output}"));
        assert!(
            old_pos < new_pos,
            "recent file should appear later in output: {}",
            output
        );
    }

    #[test]
    fn test_serialize_repo_zero_git_boost_disables_reordering() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("z_old.txt"), "old content").unwrap();
        commit_all(repo, "add old file", TIME_2020);
        fs::write(repo.join("a_new.txt"), "new content").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        let config = test_config(repo, Some(0), 100);
        let (output, _) = serialize_repo(&config).unwrap();

        let old_pos = output.find(">>>> z_old.txt").unwrap();
        let new_pos = output.find(">>>> a_new.txt").unwrap();
        assert!(
            new_pos < old_pos,
            "zero boost should fall back to alphabetical order: {}",
            output
        );
    }

    #[test]
    fn test_process_files_parallel_applies_exact_boost_from_map() {
        let dir = tempdir().unwrap();
        let repo = dir.path();
        fs::write(repo.join("old.txt"), "old").unwrap();
        fs::write(repo.join("new.txt"), "new").unwrap();

        let config = test_config(repo, Some(100), 100);
        let mut boosts = HashMap::new();
        boosts.insert(repo.join("new.txt").to_string_lossy().into_owned(), 100);

        let files = process_files_parallel(repo, &config, &boosts).unwrap();
        let old = find_file(&files, "old.txt");
        let new = find_file(&files, "new.txt");
        assert_eq!(new.priority - old.priority, 100);
    }

    #[test]
    fn test_parallel_processor_falls_back_to_repository_commit_times() {
        let dir = tempdir().unwrap();
        let repo = dir.path();
        fs::write(repo.join("old.txt"), "old").unwrap();
        fs::write(repo.join("new.txt"), "new").unwrap();

        let mut repo_info = RepositoryInfo::new(repo.to_path_buf(), true);
        repo_info
            .commit_times
            .insert("old.txt".to_string(), EPOCH_2020);
        repo_info
            .commit_times
            .insert("new.txt".to_string(), EPOCH_2021);

        let context = ProcessingContext::new(
            InputConfig {
                input_paths: vec![repo.to_string_lossy().into_owned()],
                git_boost_max: Some(100),
                ..Default::default()
            },
            OutputConfig::default(),
            ProcessingConfig::default(),
            repo_info,
            Arc::new(RealFileSystem),
        );

        let processor = ParallelFileProcessor::new(context);
        let files = processor.process_files_parallel(repo).unwrap();
        let old = find_file(&files, "old.txt");
        let new = find_file(&files, "new.txt");
        assert_eq!(new.priority - old.priority, 100);
    }

    #[test]
    fn test_cli_no_config_uses_default_git_history() {
        let dir = tempdir().unwrap();
        let repo = dir.path();

        init_repo(repo);
        fs::write(repo.join("z_old.txt"), "old content").unwrap();
        commit_all(repo, "add old file", TIME_2020);
        fs::write(repo.join("a_new.txt"), "new content").unwrap();
        commit_all(repo, "add new file", TIME_2021);

        Command::cargo_bin("yek")
            .unwrap()
            .current_dir(repo)
            .args(["--no-config", "--output-name", "out.txt", "."])
            .assert()
            .success();

        let output = fs::read_to_string(repo.join("out.txt")).unwrap();
        let old_pos = output.find(">>>> z_old.txt").unwrap();
        let new_pos = output.find(">>>> a_new.txt").unwrap();
        assert!(
            old_pos < new_pos,
            "CLI default config should apply recency boost: {}",
            output
        );
    }
}
