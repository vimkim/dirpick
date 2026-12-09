use dirpick::session::{Command, SearchMode, SearchSession};
use std::{
    fs,
    time::{Duration, Instant},
};
use tempfile::tempdir;

fn settled(session: &mut SearchSession) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while session.state().scanning
        || session.state().preview.loading
        || session.state().scope_loading
    {
        assert!(
            Instant::now() < deadline,
            "session did not settle: {:?}",
            session.state()
        );
        session.wait(Duration::from_millis(20));
    }
}
fn paths(session: &SearchSession) -> Vec<&str> {
    session
        .state()
        .results
        .iter()
        .map(|row| row.relative.as_str())
        .collect()
}

#[test]
fn parent_browses_the_active_scope_and_history_restores_the_full_search() {
    let root = tempdir().unwrap();
    let child = root.path().join("child");
    fs::create_dir(&child).unwrap();
    for index in 0..3 {
        fs::write(
            child.join(format!("needle-{index}.txt")),
            "needle\n".repeat(60),
        )
        .unwrap();
        fs::create_dir(child.join(format!("needle-{index}"))).unwrap();
    }
    let mut session = SearchSession::open(root.path()).unwrap();
    session.command(Command::ApplyScope(child.clone()));
    settled(&mut session);
    for mode in [
        SearchMode::Files,
        SearchMode::Directories,
        SearchMode::Contents,
    ] {
        session.command(Command::SetMode(mode));
        session.command(Command::SetQuery("needle".into()));
        session.command(Command::SetInclude("needle".into()));
        session.command(Command::SetExclude("blocked".into()));
        session.command(Command::ToggleRegex);
        session.command(Command::ToggleHidden);
        session.command(Command::ToggleIgnored);
        settled(&mut session);
        session.command(Command::Select(1));
        session.command(Command::ScrollPreview(20));
        settled(&mut session);
        let before = session.state().clone();
        session.command(Command::Parent);
        settled(&mut session);
        let mut expected = before.settings.clone();
        expected.scope = root.path().to_path_buf();
        expected.query.clear();
        assert_eq!(session.state().settings, expected);
        assert_eq!(session.state().launch_cwd, root.path());
        session.command(Command::Back);
        settled(&mut session);
        assert_eq!(session.state().settings, before.settings);
        assert_eq!(session.state().preset, before.preset);
        assert_eq!(session.state().selected(), before.selected());
        assert_eq!(session.state().preview, before.preview);
    }
}

#[test]
fn parent_at_root_keeps_the_search_and_does_not_add_history() {
    use dirpick::session::{Limits, Options};
    let mut session = SearchSession::with_options(
        "/",
        Options {
            git_program: None,
            limits: Limits {
                entries: 1,
                results: 1,
            },
            ..Options::default()
        },
    )
    .unwrap();
    let before = session.state().clone();
    session.command(Command::Parent);
    assert_eq!(session.state().message, "Already at root");
    assert_eq!(session.state().settings, before.settings);
    assert_eq!(session.state().generation, before.generation);
    assert!(!session.state().scope_loading);
    session.command(Command::Back);
    assert_eq!(session.state().message, "No earlier scope");
}

#[test]
fn directories_share_fuzzy_filters_and_independent_traversal_settings() {
    let root = tempdir().unwrap();
    for name in [
        "Src",
        "src",
        "src-more",
        "other/source",
        "blocked/src",
        ".secret/src",
        "ignored/src",
    ] {
        fs::create_dir_all(root.path().join(name)).unwrap();
    }
    fs::write(root.path().join(".ignore"), "ignored/\n").unwrap();
    fs::write(root.path().join("src-file"), "file").unwrap();
    let mut session = SearchSession::open(root.path()).unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    session.command(Command::SetExclude("^blocked$".into()));
    settled(&mut session);
    assert_eq!(paths(&session), ["Src", "other", "src", "src-more"]);
    session.command(Command::SetQuery("src".into()));
    settled(&mut session);
    assert_eq!(paths(&session), ["Src", "src", "src-more", "other/source"]);
    session.command(Command::SetQuery("Src".into()));
    settled(&mut session);
    assert_eq!(paths(&session), ["Src"]);
    session.command(Command::SetQuery("src".into()));
    session.command(Command::SetInclude("/src$".into()));
    session.command(Command::ToggleIgnored);
    settled(&mut session);
    assert_eq!(paths(&session), ["ignored/src"]);
    session.command(Command::ToggleHidden);
    settled(&mut session);
    assert_eq!(paths(&session), [".secret/src", "ignored/src"]);
    session.command(Command::SetMode(SearchMode::Files));
    settled(&mut session);
    assert_eq!(session.state().settings.query, "src");
    assert_eq!(session.state().settings.include, "/src$");
    assert!(session.state().settings.hidden && session.state().settings.ignored);
}

#[test]
fn directory_preview_lists_immediate_children_with_scope_relative_visibility() {
    let root = tempdir().unwrap();
    for name in ["dest/keep-sub/nested", "dest/drop-sub", "dest/keep-ignored"] {
        fs::create_dir_all(root.path().join(name)).unwrap();
    }
    for name in [
        "dest/keep.txt",
        "dest/drop.txt",
        "dest/.keep-hidden",
        "dest/.git",
    ] {
        fs::write(root.path().join(name), "source").unwrap();
    }
    fs::write(root.path().join(".ignore"), "keep-ignored/\n").unwrap();
    std::os::unix::fs::symlink(root.path(), root.path().join("dest/keep-link")).unwrap();
    std::os::unix::fs::symlink(root.path().join("dest"), root.path().join("dest/self-loop"))
        .unwrap();
    let mut session = SearchSession::open(root.path()).unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    session.command(Command::SetQuery("dest".into()));
    session.command(Command::SetInclude(r"^dest($|/\.?keep)".into()));
    settled(&mut session);
    let children = |session: &SearchSession| {
        session
            .state()
            .preview
            .lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(children(&session), ["keep-link/", "keep-sub/", "keep.txt"]);
    session.command(Command::ToggleHidden);
    session.command(Command::ToggleIgnored);
    settled(&mut session);
    assert_eq!(
        children(&session),
        [
            ".keep-hidden",
            "keep-ignored/",
            "keep-link/",
            "keep-sub/",
            "keep.txt",
        ]
    );
    session.command(Command::SetExclude("^dest/keep-sub$".into()));
    settled(&mut session);
    assert_eq!(
        children(&session),
        [".keep-hidden", "keep-ignored/", "keep-link/", "keep.txt"]
    );
}

#[test]
fn browse_clears_only_query_and_back_restores_mode_selection_preview_and_settings() {
    use dirpick::session::ScopePreset;
    let root = tempdir().unwrap();
    for name in ["dest-a", "dest-b"] {
        fs::create_dir(root.path().join(name)).unwrap();
    }
    for index in 0..60 {
        fs::write(
            root.path().join(format!("dest-b/child-{index:02}")),
            "source",
        )
        .unwrap();
    }
    let mut session = SearchSession::open(root.path()).unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    session.command(Command::SetQuery("dest".into()));
    session.command(Command::SetInclude("^dest".into()));
    session.command(Command::SetExclude("blocked".into()));
    session.command(Command::ToggleHidden);
    session.command(Command::ToggleIgnored);
    settled(&mut session);
    session.command(Command::Select(1));
    settled(&mut session);
    session.command(Command::ScrollPreview(30));
    settled(&mut session);
    let before = session.state().clone();
    assert_eq!(before.preview.top, 30);
    session.command(Command::OpenSelected);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, root.path().join("dest-b"));
    assert_eq!(session.state().preset, ScopePreset::Custom);
    assert_eq!(session.state().settings.query, "");
    assert_eq!(session.state().settings.include, before.settings.include);
    assert_eq!(session.state().settings.exclude, before.settings.exclude);
    assert!(session.state().settings.hidden && session.state().settings.ignored);
    assert_eq!(session.state().launch_cwd, root.path());
    session.command(Command::SetMode(SearchMode::Files));
    session.command(Command::SetInclude(String::new()));
    session.command(Command::ToggleHidden);
    session.command(Command::Back);
    settled(&mut session);
    assert_eq!(session.state().settings.mode, before.settings.mode);
    assert_eq!(session.state().settings.scope, before.settings.scope);
    assert_eq!(session.state().selected(), before.selected());
    assert_eq!(session.state().preview, before.preview);
    assert_eq!(session.state().settings.query, before.settings.query);
    assert_eq!(session.state().settings.include, before.settings.include);
    assert_eq!(session.state().settings.exclude, before.settings.exclude);
    assert_eq!(session.state().settings.hidden, before.settings.hidden);
    assert_eq!(session.state().settings.ignored, before.settings.ignored);
    session.command(Command::OpenSelected);
    settled(&mut session);
    session.command(Command::ToggleScope);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, root.path());
    session.command(Command::ToggleScope);
    settled(&mut session);
    assert_eq!(session.state().preset, ScopePreset::Cwd);
    assert_eq!(session.state().settings.scope, root.path());
}

#[test]
fn directory_actions_require_integration_and_preserve_exact_json_paths() {
    use dirpick::{action::Action, session::Options};
    let root = tempdir().unwrap();
    let name = "-space 'quote' \"한글\"\t \n";
    fs::create_dir(root.path().join(name)).unwrap();
    let mut direct = SearchSession::open(root.path()).unwrap();
    direct.command(Command::SetMode(SearchMode::Directories));
    settled(&mut direct);
    direct.command(Command::ChangeDirectory);
    assert!(direct.take_action().is_none());
    assert!(direct.state().message.contains("--print-nu-wrapper"));
    assert_eq!(
        direct.state().selected().unwrap().path,
        root.path().join(name)
    );
    let mut session = SearchSession::with_options(
        root.path(),
        Options {
            shell_integration: true,
            ..Options::default()
        },
    )
    .unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    settled(&mut session);
    assert!(session.take_action().is_none());
    session.command(Command::ChangeDirectory);
    let action = session.take_action().unwrap();
    assert_eq!(
        action,
        Action::ChangeDirectory {
            path: root.path().join(name)
        }
    );
    let mut json = Vec::new();
    action.write_json(&mut json).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"action": "cd", "path": root.path().join(name).to_str().unwrap()})
    );
    session.command(Command::CopyPath);
    let copy = session.take_action().unwrap();
    let mut json = Vec::new();
    copy.write_json(&mut json).unwrap();
    assert!(json.is_empty());
    session.command(Command::ChangeDirectory);
    session.command(Command::SetQuery("no match".into()));
    assert!(
        session.take_action().is_none(),
        "a replacement search cannot return a stale action"
    );
    settled(&mut session);
    session.command(Command::ChangeDirectory);
    assert!(session.take_action().is_none());
}

#[test]
fn unsupported_or_vanished_directory_actions_retain_selection_without_partial_json() {
    use dirpick::{action::Action, session::Options};
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let root = tempdir().unwrap();
    let invalid = root
        .path()
        .join(OsString::from_vec(b"invalid-\xff".to_vec()));
    fs::create_dir(&invalid).unwrap();
    let mut session = SearchSession::with_options(
        root.path(),
        Options {
            shell_integration: true,
            ..Options::default()
        },
    )
    .unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    settled(&mut session);
    session.command(Command::ChangeDirectory);
    assert!(session.take_action().is_none());
    assert!(session.state().message.contains("UTF-8"));
    assert_eq!(session.state().selected().unwrap().path, invalid);
    let mut bytes = Vec::new();
    assert!(
        Action::ChangeDirectory { path: invalid }
            .write_json(&mut bytes)
            .is_err()
    );
    assert!(bytes.is_empty());
    let gone = root.path().join("gone");
    fs::create_dir(&gone).unwrap();
    session.command(Command::SetQuery("gone".into()));
    settled(&mut session);
    session.command(Command::ChangeDirectory);
    let action = session.take_action().unwrap();
    fs::remove_dir(&gone).unwrap();
    let result = action.write_json(&mut bytes);
    assert!(result.is_err());
    assert!(bytes.is_empty());
    session.complete_action(action, result);
    assert!(session.state().message.contains("search retained"));
    assert_eq!(session.state().selected().unwrap().path, gone);
}

#[test]
fn back_explains_a_vanished_directory_and_selects_a_remaining_result() {
    let root = tempdir().unwrap();
    for name in ["dest-a", "dest-b"] {
        fs::create_dir(root.path().join(name)).unwrap();
    }
    let mut session = SearchSession::open(root.path()).unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    settled(&mut session);
    session.command(Command::OpenSelected);
    settled(&mut session);
    fs::remove_dir(root.path().join("dest-a")).unwrap();
    session.command(Command::Back);
    settled(&mut session);
    assert_eq!(session.state().selected().unwrap().relative, "dest-b");
    assert!(
        session
            .state()
            .message
            .contains("Previous selection unavailable")
    );
}

#[test]
fn parent_auto_selects_exited_directory_and_forward_restores_undone_scope() {
    let root = tempdir().unwrap();
    let alpha = root.path().join("alpha");
    let beta = root.path().join("beta");
    let gamma = root.path().join("gamma");
    for dir in [&alpha, &beta, &gamma] {
        fs::create_dir(dir).unwrap();
        fs::write(dir.join("file.txt"), "content\n").unwrap();
    }
    let mut session = SearchSession::open(&beta).unwrap();
    session.command(Command::SetMode(SearchMode::Directories));
    settled(&mut session);

    session.command(Command::Parent);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, root.path());
    assert_eq!(session.state().selected().unwrap().path, beta);

    session.command(Command::BrowseSelected);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, beta);

    session.command(Command::Back);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, root.path());
    assert_eq!(session.state().selected().unwrap().path, beta);

    session.command(Command::Forward);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, beta);

    session.command(Command::Back);
    settled(&mut session);
    session.command(Command::Select(2));
    session.command(Command::BrowseSelected);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, gamma);
    session.command(Command::Forward);
    assert_eq!(session.state().message, "No newer scope");

    // In Files mode, Parent selects the first file inside the exited directory.
    session.command(Command::SetMode(SearchMode::Files));
    session.command(Command::ApplyScope(beta.clone()));
    settled(&mut session);
    session.command(Command::Parent);
    settled(&mut session);
    assert_eq!(session.state().settings.scope, root.path());
    assert_eq!(
        session.state().selected().unwrap().relative,
        "beta/file.txt"
    );
}
