use gpui::{App, Context, DismissEvent, Entity, SharedString, Task, Window};
use picker::{Picker, PickerDelegate};
use std::{rc::Rc, sync::Arc};
use ui::{ListItem, ListItemSpacing, prelude::*};
use workspace::Workspace;

use crate::PaseoStore;

/// A Paseo workspace the switcher offers.
#[derive(Clone)]
pub(crate) struct SwitcherItem {
    pub(crate) store: Entity<PaseoStore>,
    pub(crate) workspace_id: String,
    pub(crate) name: SharedString,
    /// Its project, and its machine when there are several daemons.
    pub(crate) detail: SharedString,
    pub(crate) is_open: bool,
}

type OnConfirm = Rc<dyn Fn(&SwitcherItem, &mut Window, &mut App)>;

/// Picks a Paseo workspace to open, like the file finder picks a file: the most recently opened
/// first, filtered by typing.
pub(crate) struct WorkspaceSwitcherDelegate {
    items: Vec<SwitcherItem>,
    /// Indices into `items`.
    matches: Vec<usize>,
    selected_index: usize,
    on_confirm: OnConfirm,
}

/// Opens the switcher in `workspace` with `items` in the order to show them.
pub(crate) fn open_workspace_switcher(
    workspace: &mut Workspace,
    items: Vec<SwitcherItem>,
    on_confirm: impl Fn(&SwitcherItem, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.toggle_modal(window, cx, move |window, cx| {
        let mut delegate = WorkspaceSwitcherDelegate {
            matches: Vec::new(),
            items,
            selected_index: 0,
            on_confirm: Rc::new(on_confirm),
        };
        delegate.set_matches("");
        Picker::uniform_list(delegate, window, cx)
    });
}

impl WorkspaceSwitcherDelegate {
    fn set_matches(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            self.matches = (0..self.items.len()).collect();
            // As in the file finder, the open one is listed first and the one before it is
            // selected, so enter goes back to it.
            let open_is_first = self.items.first().is_some_and(|item| item.is_open);
            self.selected_index = if open_is_first && self.items.len() > 1 {
                1
            } else {
                0
            };
            return;
        }
        let mut scored: Vec<(i64, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let text = format!("{} {}", item.name, item.detail);
                type_ahead::score(query, &text).map(|score| (score, index))
            })
            .collect();
        // Stable, so equal scores keep the most recently opened first.
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        self.matches = scored.into_iter().map(|(_, index)| index).collect();
        self.selected_index = 0;
    }
}

impl PickerDelegate for WorkspaceSwitcherDelegate {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "paseo-workspace-switcher"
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
        "Search Paseo workspaces…".into()
    }

    fn no_matches_text(&self, _window: &mut Window, _cx: &mut App) -> Option<SharedString> {
        Some(if self.items.is_empty() {
            "No Paseo workspaces".into()
        } else {
            "No workspace matches".into()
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
        if let Some(item) = self
            .matches
            .get(self.selected_index)
            .and_then(|index| self.items.get(*index))
        {
            (self.on_confirm)(item, window, cx);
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
        let item = self.items.get(*self.matches.get(ix)?)?;
        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .child(
                    h_flex()
                        .gap_2()
                        .child(Label::new(item.name.clone()).truncate())
                        .child(
                            Label::new(item.detail.clone())
                                .size(LabelSize::Small)
                                .color(Color::Muted)
                                .truncate(),
                        ),
                )
                .when(item.is_open, |this| {
                    this.end_slot(
                        Label::new("open")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                }),
        )
    }
}

#[cfg(test)]
pub(crate) fn switcher_matches(
    picker: &Picker<WorkspaceSwitcherDelegate>,
) -> (Vec<String>, usize) {
    let delegate = &picker.delegate;
    let names = delegate
        .matches
        .iter()
        .filter_map(|index| delegate.items.get(*index))
        .map(|item| item.workspace_id.clone())
        .collect();
    (names, delegate.selected_index)
}
