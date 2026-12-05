use chrono::{DateTime, Utc};
use gpui::{AnyElement, App, Context, DismissEvent, Entity, SharedString, Task, Window};
use paseo_client::protocol::RecentProviderSession;
use picker::{Picker, PickerDelegate};
use std::{rc::Rc, sync::Arc};
use ui::{ListItem, ListItemSpacing, prelude::*};
use workspace::Workspace;

use crate::PaseoStore;

type OnConfirm = Rc<dyn Fn(&RecentProviderSession, &mut Window, &mut App)>;

/// Picks a provider session started outside Paseo (as with the Claude or OpenCode CLI) in the
/// workspace's folder, to import as an agent, as Paseo's Import session dialog does.
pub(crate) struct ImportSessionDelegate {
    /// `None` until the daemon has listed them; an error says why there are none.
    sessions: Option<Result<Vec<RecentProviderSession>, SharedString>>,
    /// Providers that could not list their sessions.
    provider_errors: Vec<String>,
    /// Indices into the sessions.
    matches: Vec<usize>,
    selected_index: usize,
    on_confirm: OnConfirm,
}

/// Opens the picker in `workspace` for the sessions in `cwd`; `on_confirm` imports one.
pub(crate) fn open_import_session_picker(
    workspace: &mut Workspace,
    store: &Entity<PaseoStore>,
    cwd: String,
    on_confirm: impl Fn(&RecentProviderSession, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let sessions = store.read(cx).importable_sessions(cwd, cx);
    workspace.toggle_modal(window, cx, move |window, cx| {
        let delegate = ImportSessionDelegate {
            sessions: None,
            provider_errors: Vec::new(),
            matches: Vec::new(),
            selected_index: 0,
            on_confirm: Rc::new(on_confirm),
        };
        cx.spawn_in(window, async move |picker, cx| {
            let result = sessions.await;
            picker
                .update_in(
                    cx,
                    |picker: &mut Picker<ImportSessionDelegate>, window, cx| {
                        picker.delegate.sessions = Some(match result {
                            Ok((sessions, provider_errors)) => {
                                picker.delegate.provider_errors = provider_errors;
                                Ok(sessions)
                            }
                            Err(error) => Err(format!("{error:#}").into()),
                        });
                        picker.refresh(window, cx);
                    },
                )
                .ok();
        })
        .detach();
        Picker::uniform_list(delegate, window, cx)
    });
}

/// What the session is about: its title, else its first prompt.
fn session_title(session: &RecentProviderSession) -> String {
    session
        .title
        .as_deref()
        .or(session.first_prompt_preview.as_deref())
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "Untitled session".to_string())
}

/// "just now", "5 min ago", "3 h ago", "2 days ago".
fn time_ago(timestamp: &str, now: DateTime<Utc>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(timestamp).ok()?.with_timezone(&Utc);
    let minutes = (now - then).num_minutes().max(0);
    Some(match minutes {
        0 => "just now".to_string(),
        1..=59 => format!("{minutes} min ago"),
        60..=1439 => format!("{} h ago", minutes / 60),
        _ => match minutes / 1440 {
            1 => "1 day ago".to_string(),
            days => format!("{days} days ago"),
        },
    })
}

impl ImportSessionDelegate {
    fn sessions(&self) -> &[RecentProviderSession] {
        match &self.sessions {
            Some(Ok(sessions)) => sessions,
            _ => &[],
        }
    }

    fn set_matches(&mut self, query: &str) {
        let query = query.trim();
        let sessions = self.sessions();
        if query.is_empty() {
            self.matches = (0..sessions.len()).collect();
        } else {
            let mut scored: Vec<(i64, usize)> = sessions
                .iter()
                .enumerate()
                .filter_map(|(index, session)| {
                    let text = format!("{} {}", session_title(session), session.provider_label);
                    type_ahead::score(query, &text).map(|score| (score, index))
                })
                .collect();
            // Stable, so equal scores stay most recently active first.
            scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            self.matches = scored.into_iter().map(|(_, index)| index).collect();
        }
        self.selected_index = 0;
    }
}

impl PickerDelegate for ImportSessionDelegate {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "paseo-import-session"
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
        "Import an agent session started outside Paseo…".into()
    }

    fn no_matches_text(&self, _window: &mut Window, _cx: &mut App) -> Option<SharedString> {
        Some(match &self.sessions {
            None => "Loading sessions…".into(),
            Some(Err(error)) => error.clone(),
            Some(Ok(sessions)) if sessions.is_empty() => {
                "No sessions to import in this workspace's folder".into()
            }
            Some(Ok(_)) => "No session matches".into(),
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
        if let Some(session) = self
            .matches
            .get(self.selected_index)
            .and_then(|index| self.sessions().get(*index))
        {
            (self.on_confirm)(session, window, cx);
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
        if self.provider_errors.is_empty() {
            return None;
        }
        Some(
            v_flex()
                .px_2()
                .py_1()
                .children(self.provider_errors.iter().map(|error| {
                    Label::new(error.clone())
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate()
                }))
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
        let session = self.sessions().get(*self.matches.get(ix)?)?;
        let detail = match time_ago(&session.last_activity_at, Utc::now()) {
            Some(ago) => format!("{} · {ago}", session.provider_label),
            None => session.provider_label.clone(),
        };
        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .child(
                    h_flex()
                        .gap_2()
                        .child(Label::new(session_title(session)).truncate())
                        .child(
                            Label::new(detail)
                                .size(LabelSize::Small)
                                .color(Color::Muted),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_sessions() {
        let now = DateTime::parse_from_rfc3339("2026-12-05T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(time_ago("2026-12-05T11:59:40Z", now).as_deref(), Some("just now"));
        assert_eq!(time_ago("2026-12-05T11:55:00Z", now).as_deref(), Some("5 min ago"));
        assert_eq!(time_ago("2026-12-05T09:00:00Z", now).as_deref(), Some("3 h ago"));
        assert_eq!(time_ago("2026-12-03T12:00:00Z", now).as_deref(), Some("2 days ago"));
        let session = RecentProviderSession {
            provider_id: "claude".into(),
            provider_label: "Claude".into(),
            provider_handle_id: "abc".into(),
            cwd: "/repo".into(),
            title: None,
            first_prompt_preview: Some("Fix the\n  flaky test".into()),
            last_prompt_preview: None,
            last_activity_at: "2026-12-05T11:55:00Z".into(),
        };
        assert_eq!(session_title(&session), "Fix the flaky test");
    }
}
