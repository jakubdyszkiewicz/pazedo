use gpui::{AnyElement, App, Context, DismissEvent, Entity, SharedString, Task, Window};
use paseo_client::protocol::ForgeSearchItem;
use picker::{Picker, PickerDelegate};
use std::{rc::Rc, sync::Arc};
use ui::{ListItem, ListItemSpacing, prelude::*};
use workspace::Workspace;

use crate::PaseoStore;

/// Where a new workspace of a project lives, as in Paseo's new-workspace dialog.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NewWorkspaceChoice {
    /// The project's own checkout.
    Local,
    /// A new git worktree on a new branch off `base_branch`; the daemon names the branch.
    Worktree { base_branch: String },
    /// A new git worktree with the pull request checked out.
    PullRequest(ForgeSearchItem),
}

type OnConfirm = Rc<dyn Fn(NewWorkspaceChoice, &mut Window, &mut App)>;

/// Picks where a new workspace of a project lives: its checkout, a new worktree of one of its
/// open pull requests, or a new worktree off one of its branches (most recently committed
/// first), searchable.
pub(crate) struct NewWorkspaceDelegate {
    project_name: SharedString,
    /// `None` until the daemon has listed them.
    branches: Option<Vec<String>>,
    /// `None` until the daemon has listed them; an error says why there are none.
    pull_requests: Option<Result<Vec<ForgeSearchItem>, SharedString>>,
    matches: Vec<NewWorkspaceChoice>,
    selected_index: usize,
    on_confirm: OnConfirm,
}

/// Opens the picker in `workspace`; `on_confirm` creates the workspace.
pub(crate) fn open_new_workspace_picker(
    workspace: &mut Workspace,
    store: &Entity<PaseoStore>,
    project_name: SharedString,
    project_root: String,
    on_confirm: impl Fn(NewWorkspaceChoice, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let branches = store.read(cx).branch_suggestions(project_root.clone(), cx);
    let pull_requests = store.read(cx).pull_requests(project_root, cx);
    workspace.toggle_modal(window, cx, move |window, cx| {
        let delegate = NewWorkspaceDelegate {
            project_name,
            branches: None,
            pull_requests: None,
            matches: vec![NewWorkspaceChoice::Local],
            selected_index: 0,
            on_confirm: Rc::new(on_confirm),
        };
        cx.spawn_in(window, async move |picker, cx| {
            let branches = match branches.await {
                Ok(branches) => branches,
                Err(error) => {
                    log::warn!("{error:#}");
                    Vec::new()
                }
            };
            picker
                .update_in(
                    cx,
                    |picker: &mut Picker<NewWorkspaceDelegate>, window, cx| {
                        picker.delegate.branches = Some(branches);
                        picker.refresh(window, cx);
                    },
                )
                .ok();
        })
        .detach();
        cx.spawn_in(window, async move |picker, cx| {
            let pull_requests = pull_requests
                .await
                .map_err(|error| SharedString::from(format!("{error:#}")));
            picker
                .update_in(
                    cx,
                    |picker: &mut Picker<NewWorkspaceDelegate>, window, cx| {
                        picker.delegate.pull_requests = Some(pull_requests);
                        picker.refresh(window, cx);
                    },
                )
                .ok();
        })
        .detach();
        Picker::uniform_list(delegate, window, cx)
    });
}

impl NewWorkspaceDelegate {
    fn set_matches(&mut self, query: &str) {
        let query = query.trim().to_lowercase();
        let query = query.trim_start_matches('#');
        let mut matches = Vec::new();
        if query.is_empty() || "local checkout".contains(query) {
            matches.push(NewWorkspaceChoice::Local);
        }
        let pull_requests = match &self.pull_requests {
            Some(Ok(pull_requests)) => pull_requests.as_slice(),
            _ => &[],
        };
        matches.extend(
            pull_requests
                .iter()
                .filter(|pull_request| {
                    let text = format!(
                        "{} {} {}",
                        pull_request.number,
                        pull_request.title,
                        pull_request.head_ref_name.as_deref().unwrap_or_default()
                    );
                    query.is_empty() || text.to_lowercase().contains(query)
                })
                .cloned()
                .map(NewWorkspaceChoice::PullRequest),
        );
        matches.extend(
            self.branches
                .iter()
                .flatten()
                .filter(|branch| branch.to_lowercase().contains(query))
                .map(|branch| NewWorkspaceChoice::Worktree {
                    base_branch: branch.clone(),
                }),
        );
        self.matches = matches;
        self.selected_index = 0;
    }
}

impl PickerDelegate for NewWorkspaceDelegate {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "paseo-new-workspace"
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn selected_index(&self) -> usize {
        self.selected_index
    }

    fn set_selected_index(
        &mut self,
        ix: usize,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) {
        self.selected_index = ix;
    }

    fn separators_after_indices(&self) -> Vec<usize> {
        let kind = |choice: &NewWorkspaceChoice| std::mem::discriminant(choice);
        self.matches
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| kind(&pair[0]) != kind(&pair[1]))
            .map(|(index, _)| index)
            .collect()
    }

    fn placeholder_text(&self, _window: &mut Window, _cx: &mut App) -> Arc<str> {
        format!(
            "New workspace in {}: local, a pull request or a branch…",
            self.project_name
        )
        .into()
    }

    fn no_matches_text(&self, _window: &mut Window, _cx: &mut App) -> Option<SharedString> {
        Some(match self.branches {
            None => "Loading branches…".into(),
            Some(_) => "No pull request or branch matches".into(),
        })
    }

    fn update_matches(
        &mut self,
        query: String,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        self.set_matches(&query);
        Task::ready(())
    }

    fn confirm(&mut self, _secondary: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        if let Some(choice) = self.matches.get(self.selected_index).cloned() {
            (self.on_confirm)(choice, window, cx);
        }
        cx.emit(DismissEvent);
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<Picker<Self>>) {
        cx.emit(DismissEvent);
    }

    fn render_footer(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Option<AnyElement> {
        let message: SharedString = match &self.pull_requests {
            None => "Loading pull requests…".into(),
            Some(Err(error)) => format!("No pull requests: {error}").into(),
            Some(Ok(_)) => return None,
        };
        Some(
            h_flex()
                .px_2()
                .py_1()
                .child(
                    Label::new(message)
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                )
                .into_any_element(),
        )
    }

    fn render_match(
        &self,
        ix: usize,
        selected: bool,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Option<Self::ListItem> {
        let (icon, label, detail) = match self.matches.get(ix)? {
            NewWorkspaceChoice::Local => (
                IconName::Folder,
                SharedString::from("Local checkout"),
                Some(SharedString::from("Work in the project's own folder")),
            ),
            NewWorkspaceChoice::Worktree { base_branch } => (
                IconName::GitBranch,
                SharedString::from(format!("New worktree from {base_branch}")),
                None,
            ),
            NewWorkspaceChoice::PullRequest(pull_request) => (
                IconName::PullRequest,
                SharedString::from(format!("Worktree of PR #{}", pull_request.number)),
                Some(SharedString::from(pull_request.title.clone())),
            ),
        };
        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .start_slot(Icon::new(icon).size(IconSize::Small).color(Color::Muted))
                .child(
                    h_flex()
                        .gap_2()
                        .child(Label::new(label))
                        .children(detail.map(|detail| {
                            Label::new(detail)
                                .size(LabelSize::Small)
                                .color(Color::Muted)
                                .truncate()
                        })),
                ),
        )
    }
}

#[cfg(test)]
pub(crate) fn new_workspace_choices_for_test(
    pull_requests: Vec<ForgeSearchItem>,
    branches: Vec<String>,
    query: &str,
) -> Vec<NewWorkspaceChoice> {
    let mut delegate = NewWorkspaceDelegate {
        project_name: "project".into(),
        branches: Some(branches),
        pull_requests: Some(Ok(pull_requests)),
        matches: Vec::new(),
        selected_index: 0,
        on_confirm: Rc::new(|_, _, _| {}),
    };
    delegate.set_matches(query);
    delegate.matches
}

/// A project the new workspace can go in: one daemon's placement of it.
#[derive(Clone)]
pub(crate) struct ProjectChoice {
    pub(crate) store: Entity<PaseoStore>,
    pub(crate) project_id: String,
    pub(crate) name: SharedString,
    pub(crate) root_path: String,
    /// The daemon's name, for a project on several daemons.
    pub(crate) host: Option<SharedString>,
}

type OnProjectConfirm = Rc<dyn Fn(&ProjectChoice, &mut Window, &mut App)>;

/// Picks the project of a new workspace, before [`NewWorkspaceDelegate`] picks where in it.
pub(crate) struct ProjectPickerDelegate {
    projects: Vec<ProjectChoice>,
    /// Indices into `projects`.
    matches: Vec<usize>,
    selected_index: usize,
    /// Selected while there is no query.
    initial_index: usize,
    on_confirm: OnProjectConfirm,
}

/// Opens the project picker in `workspace` with `projects` in the sidebar's order, selecting the
/// one at `initial_index`.
pub(crate) fn open_project_picker(
    workspace: &mut Workspace,
    projects: Vec<ProjectChoice>,
    initial_index: usize,
    on_confirm: impl Fn(&ProjectChoice, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.toggle_modal(window, cx, move |window, cx| {
        let delegate = ProjectPickerDelegate {
            matches: (0..projects.len()).collect(),
            selected_index: initial_index,
            initial_index,
            projects,
            on_confirm: Rc::new(on_confirm),
        };
        Picker::uniform_list(delegate, window, cx)
    });
}

impl PickerDelegate for ProjectPickerDelegate {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "paseo-new-workspace-project"
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn selected_index(&self) -> usize {
        self.selected_index
    }

    fn set_selected_index(
        &mut self,
        ix: usize,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) {
        self.selected_index = ix;
    }

    fn placeholder_text(&self, _window: &mut Window, _cx: &mut App) -> Arc<str> {
        "New workspace in project…".into()
    }

    fn no_matches_text(&self, _window: &mut Window, _cx: &mut App) -> Option<SharedString> {
        Some(if self.projects.is_empty() {
            "No Paseo projects".into()
        } else {
            "No project matches".into()
        })
    }

    fn update_matches(
        &mut self,
        query: String,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        let query = query.trim();
        if query.is_empty() {
            self.matches = (0..self.projects.len()).collect();
            self.selected_index = self.initial_index;
            return Task::ready(());
        }
        let mut scored: Vec<(i64, usize)> = self
            .projects
            .iter()
            .enumerate()
            .filter_map(|(index, project)| {
                let text = match &project.host {
                    Some(host) => format!("{} {host}", project.name),
                    None => project.name.to_string(),
                };
                type_ahead::score(query, &text).map(|score| (score, index))
            })
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        self.matches = scored.into_iter().map(|(_, index)| index).collect();
        self.selected_index = 0;
        Task::ready(())
    }

    fn confirm(&mut self, _secondary: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        if let Some(project) = self
            .matches
            .get(self.selected_index)
            .and_then(|index| self.projects.get(*index))
        {
            (self.on_confirm)(project, window, cx);
        }
        cx.emit(DismissEvent);
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<Picker<Self>>) {
        cx.emit(DismissEvent);
    }

    fn render_match(
        &self,
        ix: usize,
        selected: bool,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Option<Self::ListItem> {
        let project = self.projects.get(*self.matches.get(ix)?)?;
        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .start_slot(
                    Icon::new(IconName::Folder)
                        .size(IconSize::Small)
                        .color(Color::Muted),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(Label::new(project.name.clone()).truncate())
                        .children(project.host.clone().map(|host| {
                            Label::new(host).size(LabelSize::Small).color(Color::Muted)
                        })),
                ),
        )
    }
}

#[cfg(test)]
pub(crate) fn new_workspace_project_name(picker: &Picker<NewWorkspaceDelegate>) -> SharedString {
    picker.delegate.project_name.clone()
}

#[cfg(test)]
pub(crate) fn project_picker_state(picker: &Picker<ProjectPickerDelegate>) -> (Vec<String>, usize) {
    let delegate = &picker.delegate;
    let ids = delegate
        .matches
        .iter()
        .filter_map(|index| delegate.projects.get(*index))
        .map(|project| project.project_id.clone())
        .collect();
    (ids, delegate.selected_index)
}
