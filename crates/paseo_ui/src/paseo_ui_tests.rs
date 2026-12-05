use crate::{
    DaemonConfig, PaseoAgentItem, PaseoDaemons, PaseoPanel, PaseoSidebar, PaseoStore,
    PaseoTerminalItem,
    store::{DirectorySnapshot, DirectorySubscriptions},
};
use fs::FakeFs;
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use paseo_client::{
    Event,
    frames::{TerminalFrame, TerminalOpcode},
    protocol::{
        Agent, AgentUpdate, ProjectSummary, ServerMessage, TerminalInfo, TerminalsChanged,
        Workspace, WorkspaceStatus, WorkspaceUpdate,
    },
};
use pretty_assertions::assert_eq;
use project::Project;
use serde_json::{Value, json};
use settings::SettingsStore;
use std::path::Path;
use util::path;
use workspace::{MultiWorkspace, Sidebar as _};

fn init_test(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let settings_store = SettingsStore::test(cx);
        cx.set_global(settings_store);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
    });
}

fn workspace(id: &str, project_id: &str, directory: &str, created_at: &str) -> Workspace {
    serde_json::from_value(json!({
        "id": id,
        "projectId": project_id,
        "projectDisplayName": project_id.trim_start_matches("prj_"),
        "projectRootPath": directory,
        "workspaceDirectory": directory,
        "projectKind": "git",
        "workspaceKind": "local_checkout",
        "name": "main",
        "status": "done",
        "activityAt": null,
        "createdAt": created_at,
    }))
    .unwrap()
}

fn with_status(mut value: Workspace, status: WorkspaceStatus) -> Workspace {
    value.status = status;
    value
}

fn agent(id: &str, workspace_id: &str, status: &str, extra: Value) -> Agent {
    let mut agent = json!({
        "id": id,
        "provider": "mock",
        "cwd": "/sandbox",
        "workspaceId": workspace_id,
        "model": null,
        "createdAt": format!("2026-11-14T10:00:0{}Z", id.len() % 10),
        "updatedAt": "2026-11-14T10:00:00Z",
        "lastUserMessageAt": null,
        "status": status,
        "capabilities": {},
        "currentModeId": null,
        "availableModes": [],
        "pendingPermissions": [],
        "persistence": null,
        "title": id,
    });
    if let (Value::Object(agent), Value::Object(extra)) = (&mut agent, extra) {
        agent.extend(extra);
    }
    serde_json::from_value(agent).unwrap()
}

fn project(id: &str, name: &str, root: &str) -> ProjectSummary {
    serde_json::from_value(json!({
        "projectId": id,
        "projectDisplayName": name,
        "projectRootPath": root,
        "projectKind": "git",
    }))
    .unwrap()
}

fn workspace_upsert(subscription: &str, workspace: Workspace) -> Event {
    Event::Message(ServerMessage::WorkspaceUpdate(WorkspaceUpdate::Upsert {
        subscription_id: Some(subscription.into()),
        workspace,
    }))
}

fn snapshot(
    projects: Vec<ProjectSummary>,
    workspaces: Vec<Workspace>,
    agents: Vec<Agent>,
) -> DirectorySnapshot {
    DirectorySnapshot {
        projects,
        workspaces,
        agents,
        subscriptions: DirectorySubscriptions {
            workspaces: Some("workspaces-2".into()),
            agents: Some("agents-2".into()),
        },
    }
}

fn new_store(cx: &mut TestAppContext) -> Entity<PaseoStore> {
    cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx))
}

fn workspace_names(store: &Entity<PaseoStore>, cx: &TestAppContext) -> Vec<(String, Vec<String>)> {
    store.read_with(cx, |store, _| {
        store
            .project_groups()
            .into_iter()
            .map(|group| {
                (
                    group.name.to_string(),
                    group
                        .workspaces
                        .into_iter()
                        .map(|entry| entry.workspace.id)
                        .collect(),
                )
            })
            .collect()
    })
}

#[gpui::test]
fn test_updates_during_sync_apply_after_the_snapshot(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        // Arrives on the new subscription before the snapshot response is applied.
        store.handle_event(
            workspace_upsert(
                "workspaces-2",
                with_status(
                    workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z"),
                    WorkspaceStatus::Running,
                ),
            ),
            cx,
        );
        // A late push from the previous connection's subscription.
        store.handle_event(
            workspace_upsert(
                "workspaces-1",
                with_status(
                    workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z"),
                    WorkspaceStatus::Failed,
                ),
            ),
            cx,
        );
        store.finish_sync(Ok(snapshot(
            vec![project("prj_a", "a", "/a")],
            vec![workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z")],
            Vec::new(),
        )));
        assert_eq!(
            store.workspace("wks_a").map(|workspace| workspace.status),
            Some(WorkspaceStatus::Running)
        );

        store.handle_event(
            workspace_upsert(
                "workspaces-1",
                with_status(
                    workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z"),
                    WorkspaceStatus::Failed,
                ),
            ),
            cx,
        );
        assert_eq!(
            store.workspace("wks_a").map(|workspace| workspace.status),
            Some(WorkspaceStatus::Running),
            "pushes from a released subscription are ignored"
        );
    });
}

#[gpui::test]
fn test_background_work_follows_the_daemons_updates(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_a", "a", "/a")],
            vec![workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z")],
            vec![
                agent(
                    "agt_busy",
                    "wks_a",
                    "idle",
                    json!({"backgroundWork": {"count": 2}}),
                ),
                agent("agt_quiet", "wks_a", "idle", json!({})),
            ],
        )));
        assert_eq!(store.background_work_count("agt_busy"), 2);
        assert!(
            store.background_work("agt_busy").is_none(),
            "only the count is known until the list is loaded or pushed"
        );
        assert_eq!(store.background_work_count("agt_quiet"), 0);

        let update = |items: Value| {
            Event::Message(ServerMessage::BackgroundWorkUpdate(
                serde_json::from_value(
                    json!({"subscriptionId": "events-1", "agentId": "agt_busy", "items": items}),
                )
                .unwrap(),
            ))
        };
        store.handle_event(
            update(
                json!([{"id": "b1", "kind": "shell", "description": "Dev server",
                           "command": "npm run dev", "startedAt": "2026-11-21T10:00:00Z",
                           "canStop": true, "stopToken": "s1"}]),
            ),
            cx,
        );
        let items = store.background_work("agt_busy").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].stop_token.as_deref(), Some("s1"));
        assert_eq!(
            store.background_work_count("agt_busy"),
            1,
            "the pushed list counts, not the snapshot's count"
        );

        store.handle_event(update(json!([])), cx);
        assert_eq!(store.background_work_count("agt_busy"), 0);
    });
}

#[gpui::test]
fn test_groups_workspaces_and_agents(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![
                project("prj_b", "beta", "/b"),
                project("prj_a", "Alpha", "/a"),
                project("prj_empty", "empty", "/empty"),
            ],
            vec![
                workspace("wks_old", "prj_a", "/a", "2026-11-14T08:00:00Z"),
                workspace("wks_new", "prj_a", "/a", "2026-11-14T09:00:00Z"),
                workspace("wks_b", "prj_b", "/b", "2026-11-14T09:00:00Z"),
                // Its project is not known yet; it still gets a group.
                workspace("wks_c", "prj_gamma", "/c", "2026-11-14T09:00:00Z"),
            ],
            vec![
                agent("one", "wks_new", "running", json!({})),
                agent(
                    "two",
                    "wks_new",
                    "idle",
                    json!({"pendingPermissions": [
                        {"id": "p", "provider": "mock", "name": "bash", "kind": "tool"}
                    ]}),
                ),
                agent("three", "wks_old", "idle", json!({})),
            ],
        )));

        store.handle_event(
            Event::Message(ServerMessage::AgentUpdate(AgentUpdate::Upsert {
                subscription_id: Some("agents-2".into()),
                agent: agent("four", "wks_b", "initializing", json!({})),
                project: None,
            })),
            cx,
        );
        store.handle_event(
            Event::Message(ServerMessage::AgentUpdate(AgentUpdate::Remove {
                subscription_id: Some("agents-2".into()),
                agent_id: "three".into(),
            })),
            cx,
        );

        let groups = store.project_groups();
        let new_workspace = &groups[0].workspaces[0];
        assert_eq!(new_workspace.workspace.id, "wks_new");
        assert_eq!(new_workspace.agents.len(), 2);
        assert_eq!(new_workspace.running_agent_count(), 1);
        assert_eq!(new_workspace.pending_permission_count(), 1);
        assert!(groups[0].workspaces[1].agents.is_empty());
        assert_eq!(groups[1].workspaces[0].running_agent_count(), 1);
    });

    assert_eq!(
        workspace_names(&store, cx),
        vec![
            (
                "Alpha".to_string(),
                vec!["wks_new".to_string(), "wks_old".to_string()]
            ),
            ("beta".to_string(), vec!["wks_b".to_string()]),
            ("empty".to_string(), Vec::new()),
            ("gamma".to_string(), vec!["wks_c".to_string()]),
        ]
    );
}

#[gpui::test]
fn test_workspace_removal_updates_projects(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_a", "a", "/a"), project("prj_b", "b", "/b")],
            vec![
                workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z"),
                workspace("wks_b", "prj_b", "/b", "2026-11-14T10:00:00Z"),
            ],
            Vec::new(),
        )));
        store.handle_event(
            Event::Message(ServerMessage::WorkspaceUpdate(WorkspaceUpdate::Remove {
                subscription_id: Some("workspaces-2".into()),
                id: "wks_b".into(),
                empty_project: None,
                removed_project_id: Some("prj_b".into()),
            })),
            cx,
        );
        store.handle_event(
            Event::Message(ServerMessage::WorkspaceUpdate(WorkspaceUpdate::Remove {
                subscription_id: Some("workspaces-2".into()),
                id: "wks_a".into(),
                empty_project: Some(project("prj_a", "a renamed", "/a")),
                removed_project_id: None,
            })),
            cx,
        );
    });
    assert_eq!(
        workspace_names(&store, cx),
        vec![("a renamed".to_string(), Vec::new())]
    );
}

#[gpui::test]
fn test_disconnect_keeps_the_last_directory(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_a", "a", "/a")],
            vec![workspace("wks_a", "prj_a", "/a", "2026-11-14T10:00:00Z")],
            Vec::new(),
        )));
        store.handle_event(
            Event::Disconnected {
                reason: "connection reset".into(),
            },
            cx,
        );
        assert!(matches!(
            store.status(),
            crate::ConnectionStatus::Disconnected(reason) if reason.as_ref() == "connection reset"
        ));
        assert!(store.workspace("wks_a").is_some());
    });
}

#[gpui::test]
fn test_a_refused_hello_asks_for_the_password(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.handle_event(
            Event::Disconnected {
                reason: "password required".into(),
            },
            cx,
        );
        store.handle_event(
            Event::Rejected(paseo_client::protocol::HelloRejectionReason::PasswordRequired),
            cx,
        );
        assert!(matches!(
            store.status(),
            crate::ConnectionStatus::PasswordRequired { rejected: false }
        ));
    });
}

#[gpui::test]
async fn test_selecting_a_workspace_activates_its_directory(cx: &mut TestAppContext) {
    init_test(cx);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    fs.insert_tree(path!("/other"), json!({ "lib.rs": "" }))
        .await;
    let other_project = Project::test(fs.clone(), [path!("/other").as_ref()], cx).await;
    let sandbox_project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;

    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(other_project, window, cx));
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        multi_workspace.test_add_workspace(sandbox_project, window, cx);
    });
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        let other = multi_workspace
            .workspaces()
            .find(|workspace| root_is(workspace, path!("/other"), cx))
            .cloned()
            .unwrap();
        multi_workspace.activate(other, None, window, cx);
    });
    cx.run_until_parked();

    let (sidebar, store) = sidebar_with_directory(&multi_workspace, cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.open_workspace(&store, "wks_second", window, cx);
    });
    cx.run_until_parked();

    multi_workspace.read_with(cx, |multi_workspace, cx| {
        assert!(root_is(multi_workspace.workspace(), path!("/sandbox"), cx));
    });
    sidebar.read_with(cx, |sidebar, cx| {
        assert_eq!(
            sidebar.highlighted_workspace_id(cx).as_deref(),
            Some("wks_second"),
            "the clicked row is highlighted even though another workspace shares its directory"
        );
    });
}

#[gpui::test]
async fn test_keyboard_navigation_in_the_sidebar(cx: &mut TestAppContext) {
    init_test(cx);
    // The New Workspace picker needs an editor for its query.
    cx.update(editor::init);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let (sidebar, _store) = sidebar_with_directory(&multi_workspace, cx);
    multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace.register_sidebar(sidebar.clone(), cx);
    });
    cx.run_until_parked();

    let selected =
        |cx: &mut VisualTestContext| sidebar.read_with(cx, |sidebar, _| sidebar.selected_row());
    let press = |action: &dyn gpui::Action, cx: &mut VisualTestContext| {
        let action = action.boxed_clone();
        cx.update(|window, cx| window.dispatch_action(action, cx));
        cx.run_until_parked();
    };

    press(&workspace::FocusWorkspaceSidebar, cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        assert!(sidebar.focus_handle(cx).contains_focused(window, cx));
    });
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_second"),
        "focusing the sidebar selects the open workspace's row (the first with its folder)"
    );

    press(&menu::SelectNext, cx);
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_first"));
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_first"),
        "stops at the bottom"
    );
    press(&menu::SelectPrevious, cx);
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_second"));
    press(&menu::SelectPrevious, cx);
    assert_eq!(selected(cx).as_deref(), Some("project prj_sandbox"));
    press(&menu::SelectPrevious, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("project prj_sandbox"),
        "stops at the top"
    );

    press(&menu::SelectParent, cx);
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("project prj_sandbox"),
        "left collapsed the project, so there is nothing below it"
    );
    press(&menu::SelectChild, cx);
    press(&menu::SelectChild, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_second"),
        "right expands the project, then moves into it"
    );
    press(&menu::SelectLast, cx);
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_first"));
    press(&menu::SelectParent, cx);
    assert_eq!(selected(cx).as_deref(), Some("project prj_sandbox"));
    press(&menu::Confirm, cx);
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("project prj_sandbox"),
        "enter on a project collapses it"
    );

    press(&menu::SelectChild, cx);
    press(&menu::SelectChild, cx);
    press(&crate::sidebar::NewWorkspace, cx);
    multi_workspace.update(cx, |multi_workspace, cx| {
        let workspace = multi_workspace.workspace().read(cx);
        assert!(
            workspace
                .active_modal::<picker::Picker<crate::new_workspace::NewWorkspaceDelegate>>(cx)
                .is_some(),
            "cmd-n on a workspace row opens its project's New Workspace picker"
        );
    });
    press(&menu::Cancel, cx);
    let grouping =
        |cx: &mut VisualTestContext| sidebar.read_with(cx, |sidebar, _| sidebar.grouping());
    assert_eq!(grouping(cx), crate::sidebar::Grouping::Project);
    press(&crate::sidebar::ToggleGrouping, cx);
    assert_eq!(grouping(cx), crate::sidebar::Grouping::Status);
    press(&crate::sidebar::ToggleGrouping, cx);
    assert_eq!(grouping(cx), crate::sidebar::Grouping::Project);
    press(&workspace::FocusWorkspaceSidebar, cx);

    press(&menu::Cancel, cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        assert!(
            !sidebar.focus_handle(cx).contains_focused(window, cx),
            "escape hands focus back"
        );
    });
}

#[gpui::test]
async fn test_revealing_the_open_workspace_expands_its_project(cx: &mut TestAppContext) {
    init_test(cx);
    cx.update(crate::sidebar::init);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let (sidebar, store) = sidebar_with_directory(&multi_workspace, cx);
    multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace.register_sidebar(sidebar.clone(), cx);
    });
    cx.run_until_parked();
    let selected =
        |cx: &mut VisualTestContext| sidebar.read_with(cx, |sidebar, _| sidebar.selected_row());
    let press = |action: &dyn gpui::Action, cx: &mut VisualTestContext| {
        let action = action.boxed_clone();
        cx.update(|window, cx| window.dispatch_action(action, cx));
        cx.run_until_parked();
    };
    let sidebar_is_focused = |cx: &mut VisualTestContext| {
        sidebar.update_in(cx, |sidebar, window, cx| {
            sidebar.focus_handle(cx).contains_focused(window, cx)
        })
    };
    let focus_editor_pane = |cx: &mut VisualTestContext| {
        multi_workspace.update_in(cx, |multi_workspace, window, cx| {
            let pane = multi_workspace.workspace().read(cx).active_pane().clone();
            window.focus(&pane.focus_handle(cx), cx);
        });
        cx.run_until_parked();
    };

    // Collapse the open workspace's project, then leave and close the sidebar.
    focus_editor_pane(cx);
    press(&workspace::FocusWorkspaceSidebar, cx);
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_second"));
    press(&crate::sidebar::CollapseAll, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("project prj_sandbox"),
        "collapsing all moves the selection to the workspace's project"
    );
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("project prj_sandbox"),
        "collapsed"
    );
    press(&crate::sidebar::ExpandAll, cx);
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_second"),
        "expanding all shows the project's workspaces again"
    );
    press(&crate::sidebar::CollapseAll, cx);
    press(&menu::Cancel, cx);
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        multi_workspace.close_sidebar(window, cx);
    });
    focus_editor_pane(cx);

    press(&crate::sidebar::RevealActiveWorkspace, cx);
    assert!(
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.sidebar_open()),
        "revealing opens the sidebar"
    );
    assert!(sidebar_is_focused(cx));
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_second"),
        "the open workspace's row is selected"
    );
    press(&menu::SelectNext, cx);
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_first"),
        "its project was expanded"
    );

    press(&crate::sidebar::RevealActiveWorkspace, cx);
    assert!(sidebar_is_focused(cx), "revealing again keeps the focus");
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_second"));

    // Zed's dock resize actions resize the focused sidebar.
    let width = |cx: &mut VisualTestContext| {
        sidebar.read_with(cx, |sidebar, cx| workspace::Sidebar::width(sidebar, cx))
    };
    let default_width = width(cx);
    press(&workspace::IncreaseActiveDockSize { px: 20 }, cx);
    assert_eq!(width(cx), default_width + gpui::px(20.));
    press(&workspace::DecreaseActiveDockSize { px: 30 }, cx);
    assert_eq!(width(cx), default_width - gpui::px(10.));
    press(&workspace::ResetActiveDockSize, cx);
    assert_eq!(width(cx), default_width);

    // Renaming from the editor opens the sidebar and edits the open workspace's title there.
    press(&crate::sidebar::CollapseAll, cx);
    press(&menu::Cancel, cx);
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        multi_workspace.close_sidebar(window, cx);
    });
    focus_editor_pane(cx);
    press(&crate::sidebar::workspace_actions::RenameWorkspace, cx);
    assert!(
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.sidebar_open()),
        "renaming opens the sidebar"
    );
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_second"));
    let (renaming, name) = sidebar
        .read_with(cx, |sidebar, cx| sidebar.renaming(cx))
        .expect("the open workspace is being renamed");
    assert_eq!(renaming, "wks_second");
    let expected_name = store.read_with(cx, |store, _| {
        store
            .workspace("wks_second")
            .map(|workspace| workspace.name.clone())
    });
    assert_eq!(Some(name), expected_name, "the editor starts from its name");

    // In the sidebar, it renames the selected workspace instead.
    assert!(sidebar_is_focused(cx), "the rename editor has the focus");
    press(&editor::actions::Cancel, cx);
    assert!(sidebar_is_focused(cx), "cancelling the rename keeps the sidebar focused");
    press(&menu::SelectNext, cx);
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_first"));
    press(&crate::sidebar::workspace_actions::RenameWorkspace, cx);
    let (renaming, _) = sidebar
        .read_with(cx, |sidebar, cx| sidebar.renaming(cx))
        .expect("the selected workspace is being renamed");
    assert_eq!(renaming, "wks_first");
}

#[gpui::test]
async fn test_next_and_previous_workspace_follow_the_sidebar_order(cx: &mut TestAppContext) {
    init_test(cx);
    cx.update(crate::sidebar::init);
    // The switcher's search field.
    cx.update(editor::init);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/a"), json!({ "main.rs": "" })).await;
    fs.insert_tree(path!("/b"), json!({ "lib.rs": "" })).await;
    let a_project = Project::test(fs.clone(), [path!("/a").as_ref()], cx).await;
    let b_project = Project::test(fs, [path!("/b").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(a_project, window, cx));
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        let a_workspace = multi_workspace.workspace().clone();
        multi_workspace.test_add_workspace(b_project, window, cx);
        multi_workspace.activate(a_workspace, None, window, cx);
    });
    let store = cx.update(|_, cx| {
        let store = cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx));
        PaseoDaemons::set_global_for_test(vec![store.clone()], cx);
        store
    });
    let sidebar =
        cx.update(|window, cx| cx.new(|cx| PaseoSidebar::new(multi_workspace.clone(), window, cx)));
    // The key-value store is shared by the tests of a process, and the grouping is kept there.
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_grouping(crate::Grouping::Project, cx)
    });
    let status_workspace = |id: &str, project: &str, dir: &str, created: &str, status, entered| {
        let mut value = with_status(workspace(id, project, dir, created), status);
        value.status_entered_at = Some(entered);
        value.name = format!("{} task", id.trim_start_matches("wks_"));
        value
    };
    store.update(cx, |store, cx| {
        // Grouping by status lists only connected daemons.
        let server_info = serde_json::from_value(json!({ "serverId": "srv_test" })).unwrap();
        store.handle_event(Event::Connected(std::sync::Arc::new(server_info)), cx);
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![
                project("prj_beta", "beta", path!("/b")),
                project("prj_alpha", "alpha", path!("/a")),
            ],
            vec![
                status_workspace(
                    "wks_a1",
                    "prj_alpha",
                    path!("/a"),
                    "2026-11-14T09:00:00Z",
                    WorkspaceStatus::Done,
                    "2026-11-14T12:00:00Z".into(),
                ),
                status_workspace(
                    "wks_a2",
                    "prj_alpha",
                    path!("/a"),
                    "2026-11-14T10:00:00Z",
                    WorkspaceStatus::Running,
                    "2026-11-14T12:00:00Z".into(),
                ),
                status_workspace(
                    "wks_b1",
                    "prj_beta",
                    path!("/b"),
                    "2026-11-14T11:00:00Z",
                    WorkspaceStatus::Done,
                    "2026-11-14T13:00:00Z".into(),
                ),
            ],
            Vec::new(),
        )));
    });
    multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace.register_sidebar(sidebar.clone(), cx);
    });
    cx.run_until_parked();

    let order = |cx: &mut VisualTestContext| {
        sidebar.read_with(cx, |sidebar, cx| sidebar.workspace_order_ids(cx))
    };
    assert_eq!(
        order(cx),
        ["wks_a2", "wks_a1", "wks_b1"],
        "by project: projects by name, each newest first"
    );
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_grouping(crate::Grouping::Status, cx)
    });
    assert_eq!(
        order(cx),
        ["wks_a2", "wks_b1", "wks_a1"],
        "by status: sections in order, each most recently changed first"
    );
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_grouping(crate::Grouping::Project, cx)
    });

    let press = |action: &dyn gpui::Action, cx: &mut VisualTestContext| {
        let action = action.boxed_clone();
        cx.update(|window, cx| window.dispatch_action(action, cx));
        cx.run_until_parked();
    };
    let highlighted = |cx: &mut VisualTestContext| {
        sidebar.read_with(cx, |sidebar, cx| sidebar.highlighted_workspace_id(cx))
    };
    multi_workspace.update_in(cx, |multi_workspace, window, cx| {
        let pane = multi_workspace.workspace().read(cx).active_pane().clone();
        window.focus(&pane.focus_handle(cx), cx);
    });
    cx.run_until_parked();
    // Two workspaces share /a; the window opened it without choosing, so the first is shown.
    assert_eq!(highlighted(cx).as_deref(), Some("wks_a2"));
    press(&crate::sidebar::workspace_actions::NextWorkspace, cx);
    assert_eq!(highlighted(cx).as_deref(), Some("wks_a1"));
    press(&crate::sidebar::workspace_actions::PreviousWorkspace, cx);
    assert_eq!(highlighted(cx).as_deref(), Some("wks_a2"));
    press(&crate::sidebar::workspace_actions::PreviousWorkspace, cx);
    assert_eq!(
        highlighted(cx).as_deref(),
        Some("wks_b1"),
        "previous from the first wraps around to the last"
    );
    multi_workspace.read_with(cx, |multi_workspace, cx| {
        assert!(root_is(multi_workspace.workspace(), path!("/b"), cx));
    });

    // Opened: a2, then b1 (a1 before them). The switcher lists the open one first and selects
    // the one before it.
    press(&crate::sidebar::workspace_actions::SwitchWorkspace, cx);
    let switcher = |cx: &mut VisualTestContext| {
        multi_workspace.update(cx, |multi_workspace, cx| {
            multi_workspace
                .workspace()
                .read(cx)
                .active_modal::<picker::Picker<crate::workspace_switcher::WorkspaceSwitcherDelegate>>(cx)
                .expect("the switcher is open")
        })
    };
    let picker = switcher(cx);
    assert_eq!(
        picker.read_with(cx, |picker, _| crate::workspace_switcher::switcher_matches(picker)),
        (
            vec!["wks_b1".to_string(), "wks_a2".into(), "wks_a1".into()],
            1
        )
    );
    picker.update_in(cx, |picker, window, cx| {
        picker.set_query("a1 task", window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        picker.read_with(cx, |picker, _| crate::workspace_switcher::switcher_matches(picker)).0,
        ["wks_a1"],
        "typing filters by name and project"
    );
    press(&menu::Confirm, cx);
    assert_eq!(highlighted(cx).as_deref(), Some("wks_a1"));

    // A new workspace first asks for the project, the open workspace's selected.
    press(&crate::sidebar::workspace_actions::NextWorkspace, cx);
    assert_eq!(highlighted(cx).as_deref(), Some("wks_b1"));
    press(&crate::sidebar::workspace_actions::NewWorkspace, cx);
    let project_picker = multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace
            .workspace()
            .read(cx)
            .active_modal::<picker::Picker<crate::new_workspace::ProjectPickerDelegate>>(cx)
            .expect("the project picker is open")
    });
    assert_eq!(
        project_picker.read_with(cx, |picker, _| crate::new_workspace::project_picker_state(picker)),
        (vec!["prj_alpha".to_string(), "prj_beta".into()], 1)
    );
    press(&menu::SelectPrevious, cx);
    press(&menu::Confirm, cx);
    let where_picker = multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace
            .workspace()
            .read(cx)
            .active_modal::<picker::Picker<crate::new_workspace::NewWorkspaceDelegate>>(cx)
            .expect("then the local checkout or worktree picker")
    });
    assert_eq!(
        where_picker.read_with(cx, |picker, _| crate::new_workspace::new_workspace_project_name(picker)),
        "alpha"
    );
}

#[test]
fn test_new_workspace_offers_pull_requests() {
    use crate::new_workspace::{NewWorkspaceChoice, new_workspace_choices_for_test};
    let pull_request: paseo_client::protocol::ForgeSearchItem = serde_json::from_value(json!({
        "kind": "change_request", "forge": "github", "number": 52, "title": "Restructure the docs",
        "url": "", "state": "OPEN", "headRefName": "docs-structure"
    }))
    .unwrap();
    let branches = vec!["main".to_string(), "docs-structure".to_string()];
    let labels = |query: &str| -> Vec<String> {
        new_workspace_choices_for_test(vec![pull_request.clone()], branches.clone(), query)
            .into_iter()
            .map(|choice| match choice {
                NewWorkspaceChoice::Local => "local".to_string(),
                NewWorkspaceChoice::PullRequest(pull_request) => format!("#{}", pull_request.number),
                NewWorkspaceChoice::Worktree { base_branch } => base_branch,
            })
            .collect()
    };
    assert_eq!(labels(""), ["local", "#52", "main", "docs-structure"]);
    assert_eq!(labels("#52"), ["#52"], "by number");
    assert_eq!(labels("restructure"), ["#52"], "by title");
    assert_eq!(labels("docs-str"), ["#52", "docs-structure"], "by branch");
}

#[gpui::test]
async fn test_a_workspace_being_created_has_a_row_until_it_ends(cx: &mut TestAppContext) {
    init_test(cx);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let (sidebar, store) = sidebar_with_directory(&multi_workspace, cx);
    // The store has no daemon connection, so the creation fails.
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.create_workspace_for_test(store.clone(), "Checking out PR #52…".into(), window, cx);
        assert_eq!(sidebar.creating_workspace_messages(), ["Checking out PR #52…"]);
    });
    cx.run_until_parked();
    sidebar.read_with(cx, |sidebar, _| {
        assert!(
            sidebar.creating_workspace_messages().is_empty(),
            "the row goes when the creation fails"
        );
    });
}

#[gpui::test]
async fn test_typing_in_the_sidebar_selects_a_matching_workspace(cx: &mut TestAppContext) {
    init_test(cx);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let zed_project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(zed_project, window, cx));
    let (sidebar, store) = sidebar_with_directory(&multi_workspace, cx);
    store.update(cx, |store, _| {
        let titled = |id: &str, title: &str, created_at: &str| {
            let mut value = workspace(id, "prj_sandbox", path!("/sandbox"), created_at);
            value.name = title.to_string();
            value
        };
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_sandbox", "sandbox", path!("/sandbox"))],
            vec![
                titled("wks_dark", "Dark mode", "2026-11-14T09:00:00Z"),
                titled("wks_hello", "Say hello", "2026-11-14T10:00:00Z"),
                titled("wks_docs", "Docs pass", "2026-11-14T11:00:00Z"),
            ],
            Vec::new(),
        )));
    });
    multi_workspace.update(cx, |multi_workspace, cx| {
        multi_workspace.register_sidebar(sidebar.clone(), cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.dispatch_action(Box::new(workspace::FocusWorkspaceSidebar), cx));
    cx.run_until_parked();
    let selected =
        |cx: &mut VisualTestContext| sidebar.read_with(cx, |sidebar, _| sidebar.selected_row());

    cx.simulate_keystrokes("d");
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_docs"),
        "of equal matches, the one listed first (newest)"
    );
    cx.simulate_keystrokes("a");
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_dark"));
    cx.simulate_keystrokes("backspace backspace s a y");
    assert_eq!(selected(cx).as_deref(), Some("workspace wks_hello"));
    cx.simulate_keystrokes("x");
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_hello"),
        "without a match the selection stays"
    );
    // Tests have no keymap: escape and down are the actions they are bound to.
    cx.update(|window, cx| window.dispatch_action(Box::new(menu::Cancel), cx));
    cx.update(|window, cx| window.dispatch_action(Box::new(menu::SelectNext), cx));
    cx.run_until_parked();
    assert_eq!(
        selected(cx).as_deref(),
        Some("workspace wks_dark"),
        "escape ends the search; down moves on from the found workspace"
    );
}

fn sidebar_with_directory(
    multi_workspace: &Entity<MultiWorkspace>,
    cx: &mut VisualTestContext,
) -> (Entity<PaseoSidebar>, Entity<PaseoStore>) {
    let store = cx.update(|_, cx| {
        let store = cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx));
        PaseoDaemons::set_global_for_test(vec![store.clone()], cx);
        store
    });
    let sidebar =
        cx.update(|window, cx| cx.new(|cx| PaseoSidebar::new(multi_workspace.clone(), window, cx)));
    // The key-value store is shared by the tests of a process, and the grouping is kept there.
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_grouping(crate::Grouping::Project, cx)
    });
    sidebar.update(cx, |sidebar, cx| {
        store.update(cx, |store, _| {
            store.begin_sync();
            store.finish_sync(Ok(snapshot(
                vec![project("prj_sandbox", "sandbox", path!("/sandbox"))],
                vec![
                    workspace(
                        "wks_first",
                        "prj_sandbox",
                        path!("/sandbox"),
                        "2026-11-14T09:00:00Z",
                    ),
                    workspace(
                        "wks_second",
                        "prj_sandbox",
                        path!("/sandbox"),
                        "2026-11-14T10:00:00Z",
                    ),
                ],
                Vec::new(),
            )));
        });
        assert!(!sidebar.has_notifications(cx));
    });
    (sidebar, store)
}

fn root_is(workspace: &Entity<workspace::Workspace>, path: &str, cx: &gpui::App) -> bool {
    workspace.read(cx).root_paths(cx).as_slice() == [Path::new(path).into()]
}

fn terminals_changed(workspace_id: &str, subscription: &str, names: &[&str]) -> Event {
    Event::Message(ServerMessage::TerminalsChanged(TerminalsChanged {
        subscription_id: Some(subscription.into()),
        workspace_id: Some(workspace_id.into()),
        cwd: Some(path!("/sandbox").into()),
        terminals: names
            .iter()
            .map(|name| TerminalInfo {
                id: format!("term-{name}"),
                name: name.to_string(),
                cwd: Some(path!("/sandbox").into()),
                workspace_id: Some(workspace_id.into()),
                title: None,
            })
            .collect(),
    }))
}

fn terminal_names(
    store: &Entity<PaseoStore>,
    workspace_id: &str,
    cx: &TestAppContext,
) -> Vec<String> {
    store.read_with(cx, |store, _| {
        store
            .project_groups()
            .into_iter()
            .flat_map(|group| group.workspaces)
            .filter(|entry| entry.workspace.id == workspace_id)
            .flat_map(|entry| entry.terminals)
            .map(|terminal| terminal.name)
            .collect()
    })
}

#[gpui::test]
fn test_terminal_lists_follow_watched_workspaces(cx: &mut TestAppContext) {
    init_test(cx);
    let store = new_store(cx);
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_sandbox", "sandbox", path!("/sandbox"))],
            vec![
                workspace(
                    "wks_watched",
                    "prj_sandbox",
                    path!("/sandbox"),
                    "2026-11-14T09:00:00Z",
                ),
                workspace(
                    "wks_other",
                    "prj_sandbox",
                    path!("/sandbox"),
                    "2026-11-14T10:00:00Z",
                ),
            ],
            Vec::new(),
        )));
        store.watch_terminals("wks_watched", cx);
        store.handle_event(
            terminals_changed("wks_watched", "terminals-1", &["zsh", "server"]),
            cx,
        );
        store.handle_event(
            terminals_changed("wks_other", "terminals-2", &["ignored"]),
            cx,
        );
    });
    assert_eq!(
        terminal_names(&store, "wks_watched", cx),
        vec!["zsh", "server"]
    );
    assert_eq!(
        terminal_names(&store, "wks_other", cx),
        Vec::<String>::new()
    );

    store.update(cx, |store, cx| {
        store.handle_event(
            terminals_changed("wks_watched", "terminals-1", &["zsh"]),
            cx,
        );
    });
    assert_eq!(
        terminal_names(&store, "wks_watched", cx),
        vec!["zsh"],
        "later pushes carry the full list"
    );
}

#[gpui::test]
async fn test_terminal_tab_shows_the_restored_screen_then_output(cx: &mut TestAppContext) {
    init_test(cx);
    let store = cx.update(|cx| {
        let store = cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx));
        PaseoDaemons::set_global_for_test(vec![store.clone()], cx);
        store
    });
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let workspace =
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.workspace().clone());
    workspace.update_in(cx, |workspace, window, cx| {
        PaseoTerminalItem::open(
            workspace,
            store.clone(),
            "term-1".into(),
            "zsh".into(),
            window,
            cx,
        );
        PaseoTerminalItem::open(
            workspace,
            store.clone(),
            "term-1".into(),
            "zsh".into(),
            window,
            cx,
        );
    });
    let items: Vec<Entity<PaseoTerminalItem>> = workspace.read_with(cx, |workspace, cx| {
        workspace.items_of_type::<PaseoTerminalItem>(cx).collect()
    });
    assert_eq!(items.len(), 1, "opening an open terminal focuses its tab");
    let item = items[0].clone();

    item.update(cx, |item, cx| {
        for (opcode, payload) in [
            (TerminalOpcode::Output, &b"stale output"[..]),
            (TerminalOpcode::Restore, b"$ echo hi\r\nhi\r\n$ "),
            (TerminalOpcode::Output, b"ls"),
        ] {
            item.apply_frame(
                TerminalFrame {
                    opcode,
                    slot: 0,
                    payload: payload.to_vec(),
                },
                cx,
            );
        }
    });
    cx.run_until_parked();
    item.read_with(cx, |item, cx| {
        let content = item.terminal().read(cx).get_content();
        assert_eq!(content.trim_end(), "$ echo hi\nhi\n$ ls");
    });
}

#[gpui::test]
async fn test_paseo_tabs_open_in_the_paseo_panel(cx: &mut TestAppContext) {
    init_test(cx);
    let store = cx.update(|cx| {
        let store = cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx));
        PaseoDaemons::set_global_for_test(vec![store.clone()], cx);
        store
    });
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let workspace =
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.workspace().clone());
    let panel = workspace.update_in(cx, |workspace, window, cx| {
        let weak_workspace = workspace.weak_handle();
        let project = workspace.project().clone();
        let panel = cx.new(|cx| PaseoPanel::new(weak_workspace, project, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        panel
    });

    workspace.update_in(cx, |workspace, window, cx| {
        PaseoTerminalItem::open(
            workspace,
            store.clone(),
            "term-1".into(),
            "zsh".into(),
            window,
            cx,
        );
        PaseoTerminalItem::open(
            workspace,
            store.clone(),
            "term-2".into(),
            "server".into(),
            window,
            cx,
        );
        PaseoTerminalItem::open(
            workspace,
            store.clone(),
            "term-1".into(),
            "zsh".into(),
            window,
            cx,
        );
    });
    cx.run_until_parked();

    let pane = panel.read_with(cx, |panel, _| panel.pane().clone());
    pane.read_with(cx, |pane, cx| {
        assert_eq!(pane.items_len(), 2, "reopening a tab activates it");
        let active = pane
            .active_item()
            .and_then(|item| item.downcast::<PaseoTerminalItem>())
            .expect("a Paseo terminal is active");
        assert_eq!(active.read(cx).terminal_id(), "term-1");
    });
    workspace.read_with(cx, |workspace, cx| {
        assert_eq!(
            workspace.items_of_type::<PaseoTerminalItem>(cx).count(),
            0,
            "nothing opens in the center pane"
        );
        assert!(workspace.panel::<PaseoPanel>(cx).is_some());
    });
}

/// The ids of the panel's tabs, agents first as they are added.
fn panel_tabs(panel: &Entity<PaseoPanel>, cx: &mut VisualTestContext) -> Vec<String> {
    panel.read_with(cx, |panel, cx| {
        panel
            .pane()
            .read(cx)
            .items()
            .filter_map(|item| {
                if let Some(agent) = item.downcast::<PaseoAgentItem>() {
                    agent.read(cx).agent_id(cx)
                } else {
                    item.downcast::<PaseoTerminalItem>()
                        .map(|terminal| terminal.read(cx).terminal_id().to_string())
                }
            })
            .collect()
    })
}

#[gpui::test]
async fn test_panel_tabs_follow_the_open_paseo_workspace(cx: &mut TestAppContext) {
    init_test(cx);
    let store = cx.update(|cx| {
        let store = cx.new(|cx| PaseoStore::new(DaemonConfig::default(), cx));
        PaseoDaemons::set_global_for_test(vec![store.clone()], cx);
        store
    });
    store.update(cx, |store, cx| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_sandbox", "sandbox", path!("/sandbox"))],
            vec![
                workspace(
                    "wks_old",
                    "prj_sandbox",
                    path!("/sandbox"),
                    "2026-11-14T09:00:00Z",
                ),
                workspace(
                    "wks_new",
                    "prj_sandbox",
                    path!("/sandbox"),
                    "2026-11-14T10:00:00Z",
                ),
            ],
            vec![
                agent("a1", "wks_new", "idle", json!({})),
                agent("a22", "wks_new", "running", json!({})),
                agent(
                    "archived",
                    "wks_new",
                    "idle",
                    json!({"archivedAt": "2026-11-14T11:00:00Z"}),
                ),
                agent("elsewhere", "wks_old", "idle", json!({})),
            ],
        )));
        store.set_terminals(
            "wks_new",
            vec![TerminalInfo {
                id: "t1".into(),
                name: "Terminal 1".into(),
                cwd: Some(path!("/sandbox").into()),
                workspace_id: Some("wks_new".into()),
                title: None,
            }],
            cx,
        );
    });

    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let workspace =
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.workspace().clone());
    let panel = workspace.update_in(cx, |workspace, window, cx| {
        let weak_workspace = workspace.weak_handle();
        let project = workspace.project().clone();
        let panel = cx.new(|cx| PaseoPanel::new(weak_workspace, project, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        panel
    });
    cx.run_until_parked();
    assert_eq!(
        panel_tabs(&panel, cx),
        vec!["a1", "a22", "t1"],
        "the newest workspace of the folder, without archived agents"
    );

    // Opening the other workspace of the same folder from the sidebar swaps the tabs, without
    // closing (archiving) anything.
    store.update(cx, |store, cx| store.select_workspace("wks_old", cx));
    cx.run_until_parked();
    assert_eq!(panel_tabs(&panel, cx), vec!["elsewhere"]);
    store.read_with(cx, |store, _| {
        assert!(!store.is_closing("a1") && !store.is_closing("t1"));
    });

    // An agent started elsewhere in the open workspace gets a tab.
    store.update(cx, |store, cx| {
        store.handle_event(
            Event::Message(ServerMessage::AgentUpdate(AgentUpdate::Upsert {
                subscription_id: None,
                agent: agent("from-phone", "wks_old", "running", json!({})),
                project: None,
            })),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(panel_tabs(&panel, cx), vec!["elsewhere", "from-phone"]);
}

#[gpui::test]
fn test_the_daemon_settings_connect_and_reconnect(cx: &mut TestAppContext) {
    if std::env::var(crate::ENDPOINT_ENV_VAR).is_ok() {
        // The environment variable replaces the settings.
        return;
    }
    init_test(cx);
    let set_paseo = |paseo: Option<settings::PaseoSettingsContent>, cx: &mut TestAppContext| {
        cx.update(|cx| {
            gpui::BorrowAppContext::update_global::<SettingsStore, _>(cx, |settings, cx| {
                settings.update_user_settings(cx, |content| content.paseo = paseo);
            });
        });
    };
    let single = |endpoint: &str| settings::PaseoSettingsContent {
        endpoint: Some(endpoint.to_string()),
        ..Default::default()
    };
    let daemons = cx.update(PaseoDaemons::global);
    let statuses = |cx: &mut TestAppContext| {
        daemons.read_with(cx, |daemons, cx| {
            daemons
                .stores()
                .iter()
                .map(|store| format!("{:?}", store.read(cx).status()))
                .collect::<Vec<_>>()
        })
    };
    let stores =
        |cx: &mut TestAppContext| daemons.read_with(cx, |daemons, _| daemons.stores().to_vec());
    assert!(stores(cx).is_empty());

    set_paseo(Some(single("127.0.0.1:1")), cx);
    assert!(
        statuses(cx)[0].contains("Connecting(Tcp"),
        "{:?}",
        statuses(cx)
    );
    // The client itself starts once the saved password has been looked up; running that would
    // open a real socket, which the test scheduler does not allow.
    let first = stores(cx)[0].clone();

    set_paseo(
        Some(settings::PaseoSettingsContent {
            endpoint: Some("127.0.0.1:1".into()),
            name: None,
            ssh: None,
            dock: None,
            daemons: Some(vec![settings::PaseoDaemonContent {
                name: Some("dev box".into()),
                endpoint: Some("127.0.0.1:2".into()),
                ssh: Some("root@devbox".into()),
            }]),
        }),
        cx,
    );
    let both = stores(cx);
    assert_eq!(both.len(), 2);
    assert_eq!(
        both[0], first,
        "a daemon whose endpoint stays keeps its store"
    );
    assert_eq!(
        both[1].read_with(cx, |store, _| store.display_name()),
        "dev box"
    );

    set_paseo(Some(single("ws://")), cx);
    assert_eq!(stores(cx).len(), 1);
    assert!(statuses(cx)[0].starts_with("InvalidEndpoint"));
    assert!(
        first.read_with(cx, |store, _| store.client().is_none()),
        "a removed daemon's store disconnects even if an open tab keeps it"
    );

    set_paseo(None, cx);
    assert!(stores(cx).is_empty());
}

#[gpui::test]
fn test_finished_and_failed_agents_are_unseen_until_cleared(cx: &mut TestAppContext) {
    let store = new_store(cx);
    store.update(cx, |store, _| {
        store.begin_sync();
        store.finish_sync(Ok(snapshot(
            vec![project("prj_sandbox", "sandbox", "/sandbox")],
            vec![with_status(
                workspace("wks", "prj_sandbox", "/sandbox", "2026-11-14T09:00:00Z"),
                WorkspaceStatus::Attention,
            )],
            vec![
                agent(
                    "finished",
                    "wks",
                    "idle",
                    json!({
                        "requiresAttention": true,
                        "attentionReason": "finished",
                        "attentionTimestamp": "2026-11-14T10:00:00Z",
                    }),
                ),
                agent(
                    "failed",
                    "wks",
                    "error",
                    json!({"requiresAttention": true, "attentionReason": "error"}),
                ),
                agent(
                    "asking",
                    "wks",
                    "idle",
                    json!({"requiresAttention": true, "attentionReason": "permission"}),
                ),
                agent("seen", "wks", "idle", json!({})),
            ],
        )));
        assert!(store.has_unseen_attention("finished"));
        assert!(store.has_unseen_attention("failed"));
        assert!(
            !store.has_unseen_attention("asking"),
            "a permission request stays until it is answered"
        );
        assert!(!store.has_unseen_attention("seen"));
        assert!(!store.has_unseen_attention("unknown"));
    });
}

#[gpui::test]
async fn test_the_ssh_setting_puts_the_daemon_on_a_remote_host(cx: &mut TestAppContext) {
    if std::env::var(crate::ENDPOINT_ENV_VAR).is_ok() {
        // The environment variables replace the settings.
        return;
    }
    init_test(cx);
    let fs = FakeFs::new(cx.executor());
    fs.insert_tree(path!("/sandbox"), json!({ "main.rs": "" }))
        .await;
    let project = Project::test(fs, [path!("/sandbox").as_ref()], cx).await;
    cx.update(|cx| {
        gpui::BorrowAppContext::update_global::<SettingsStore, _>(cx, |settings, cx| {
            settings.update_user_settings(cx, |content| {
                content.paseo = Some(settings::PaseoSettingsContent {
                    endpoint: Some("127.0.0.1:1".into()),
                    name: None,
                    ssh: None,
                    dock: None,
                    daemons: Some(vec![
                        settings::PaseoDaemonContent {
                            name: None,
                            endpoint: Some("127.0.0.1:2".into()),
                            ssh: Some("root@devbox".into()),
                        },
                        settings::PaseoDaemonContent {
                            name: None,
                            endpoint: Some("127.0.0.1:3".into()),
                            ssh: Some("ssh -p".into()),
                        },
                    ]),
                });
                content.remote.ssh_connections = Some(vec![settings::SshConnection {
                    host: "devbox".into(),
                    username: Some("root".into()),
                    args: vec!["-A".into()],
                    nickname: Some("dev box".into()),
                    ..Default::default()
                }]);
            });
        });
    });
    // Stores from the parsed settings, but without endpoints: connecting is not part of this.
    let stores = cx.update(|cx| {
        let configs = <crate::store::PaseoSettings as settings::Settings>::get_global(cx)
            .daemons
            .clone();
        assert_eq!(
            configs
                .iter()
                .map(|config| config.endpoint.as_deref())
                .collect::<Vec<_>>(),
            vec![
                Some("127.0.0.1:1"),
                Some("127.0.0.1:2"),
                Some("127.0.0.1:3")
            ],
            "the top-level daemon comes first"
        );
        configs
            .into_iter()
            .map(|config| {
                cx.new(|cx| {
                    PaseoStore::new(
                        DaemonConfig {
                            endpoint: None,
                            ..config
                        },
                        cx,
                    )
                })
            })
            .collect::<Vec<_>>()
    });

    cx.update(|cx| {
        let [local, remote, invalid] = stores.as_slice() else {
            panic!("expected three daemons, got {}", stores.len());
        };
        assert_eq!(local.read(cx).host(cx).unwrap(), None);
        assert!(
            local.read(cx).is_on_host(project.read(cx), cx),
            "a local folder belongs to a daemon on this machine"
        );

        let Some(remote::RemoteConnectionOptions::Ssh(options)) = remote.read(cx).host(cx).unwrap()
        else {
            panic!("expected an SSH host");
        };
        assert_eq!(options.host.to_string(), "devbox");
        assert_eq!(options.username.as_deref(), Some("root"));
        assert_eq!(
            options.nickname.as_deref(),
            Some("dev box"),
            "the matching ssh_connections entry fills in its options"
        );
        assert_eq!(options.args, Some(vec!["-A".to_string()]));
        assert!(
            !remote.read(cx).is_on_host(project.read(cx), cx),
            "a local folder must not show a remote daemon's workspace of the same path"
        );

        assert!(invalid.read(cx).host(cx).is_err());
    });
}
