//! A workspace's worktree setup (the commands of `worktree.setup` in a project's `paseo.json`):
//! the sidebar's tooltip with each command's progress, and its log in a tab.

use std::time::Duration;

use anyhow::Result;
use editor::{Editor, MultiBuffer};
use gpui::{AsyncWindowContext, Entity, Task, prelude::*};
use language::{Buffer, Capability};
use paseo_client::protocol::{SetupCommandStatus, SetupStatus, WorkspaceSetupSnapshot};
use ui::{CommonAnimationExt as _, prelude::*, tooltip_container};

use crate::PaseoStore;

/// Lines of the current command's output the tooltip shows.
const TOOLTIP_LOG_LINES: usize = 6;

/// The tooltip of a workspace row's setup status. Follows the store, and redraws every second
/// while a command runs so that its time counts up.
pub(crate) struct SetupTooltip {
    store: Entity<PaseoStore>,
    workspace_id: String,
    _observe: gpui::Subscription,
    _tick: Task<()>,
}

impl SetupTooltip {
    pub(crate) fn new(
        store: Entity<PaseoStore>,
        workspace_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&store, |_, _, cx| cx.notify());
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            store,
            workspace_id,
            _observe: observe,
            _tick: tick,
        }
    }
}

impl Render for SetupTooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let status = store
            .workspace(&self.workspace_id)
            .and_then(|workspace| workspace.setup_status);
        let snapshot = store.setup_snapshot(&self.workspace_id).cloned();
        let started = store.setup_command_started(&self.workspace_id);

        let heading = match status {
            Some(SetupStatus::Failed) => "Worktree setup failed",
            Some(SetupStatus::Blocked) => "Worktree setup blocked",
            Some(SetupStatus::Completed) => "Worktree setup completed",
            _ => "Running the worktree setup",
        };
        tooltip_container(cx, move |container, cx| {
            let mut container = container
                .max_w(rems(28.))
                .gap_1()
                .child(Label::new(heading).size(LabelSize::Small));
            let Some(snapshot) = snapshot else {
                return container.child(
                    Label::new(match status {
                        Some(SetupStatus::Blocked) => {
                            "The daemon does not run the setup of a pull request from another \
                             repository until it is allowed."
                        }
                        _ => "The project's paseo.json setup commands",
                    })
                    .size(LabelSize::Small)
                    .color(Color::Muted),
                );
            };
            for command in &snapshot.detail.commands {
                let duration = match command.duration_ms {
                    Some(milliseconds) => Some(Duration::from_secs_f64(milliseconds / 1000.)),
                    None if command.status == SetupCommandStatus::Running => {
                        started.map(|started| started.elapsed())
                    }
                    None => None,
                };
                let icon = match command.status {
                    SetupCommandStatus::Running => Icon::new(IconName::ArrowCircle)
                        .size(IconSize::XSmall)
                        .color(Color::Muted)
                        .with_rotate_animation(2)
                        .into_any_element(),
                    SetupCommandStatus::Completed => Icon::new(IconName::Check)
                        .size(IconSize::XSmall)
                        .color(Color::Success)
                        .into_any_element(),
                    SetupCommandStatus::Failed => Icon::new(IconName::XCircle)
                        .size(IconSize::XSmall)
                        .color(Color::Error)
                        .into_any_element(),
                    SetupCommandStatus::Unknown => Icon::new(IconName::Circle)
                        .size(IconSize::XSmall)
                        .color(Color::Disabled)
                        .into_any_element(),
                };
                let details = [
                    command
                        .exit_code
                        .filter(|code| *code != 0)
                        .map(|code| format!("exit {code}")),
                    duration.map(format_duration),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
                container = container.child(
                    h_flex()
                        .gap_1p5()
                        .child(icon)
                        .child(
                            div().flex_1().min_w_0().child(
                                Label::new(command.command.clone())
                                    .size(LabelSize::Small)
                                    .buffer_font(cx)
                                    .truncate(),
                            ),
                        )
                        .when(!details.is_empty(), |row| {
                            row.child(
                                Label::new(details)
                                    .size(LabelSize::Small)
                                    .color(Color::Muted),
                            )
                        }),
                );
            }
            let current = snapshot.detail.commands.iter().rev().find(|command| {
                matches!(
                    command.status,
                    SetupCommandStatus::Running | SetupCommandStatus::Failed
                )
            });
            if let Some(command) = current {
                let tail = log_tail(&command.log, TOOLTIP_LOG_LINES);
                if !tail.is_empty() {
                    container = container.child(
                        div()
                            .mt_0p5()
                            .p_1()
                            .rounded_sm()
                            .bg(cx.theme().colors().editor_background)
                            .child(
                                Label::new(tail)
                                    .size(LabelSize::XSmall)
                                    .buffer_font(cx)
                                    .color(Color::Muted),
                            ),
                    );
                }
            }
            if let Some(error) = &snapshot.error {
                container = container.child(
                    Label::new(error.clone())
                        .size(LabelSize::Small)
                        .color(Color::Error),
                );
            }
            container.child(
                Label::new("Click to show the full log")
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(Duration::from_millis(40)), "40ms");
        assert_eq!(format_duration(Duration::from_millis(3150)), "3.1s");
        assert_eq!(format_duration(Duration::from_secs(16)), "16s");
        assert_eq!(format_duration(Duration::from_secs(75)), "1m 15s");
    }

    #[test]
    fn keeps_the_last_lines_of_a_log() {
        assert_eq!(log_tail("a\n\nb\nc\n", 2), "b\nc");
        assert_eq!(log_tail("a\n", 6), "a");
        assert_eq!(log_tail("", 6), "");
    }
}

fn log_tail(log: &str, count: usize) -> String {
    let lines: Vec<&str> = log.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

pub(crate) fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs_f64();
    if seconds < 1. {
        format!("{}ms", duration.as_millis())
    } else if seconds < 10. {
        format!("{seconds:.1}s")
    } else if seconds < 60. {
        format!("{}s", seconds as u64)
    } else {
        let seconds = seconds as u64;
        format!("{}m {}s", seconds / 60, seconds % 60)
    }
}

/// The whole setup log: each command with its state and output, as the daemon kept it.
pub(crate) fn setup_log_text(snapshot: &WorkspaceSetupSnapshot) -> String {
    let mut text = String::new();
    if snapshot.detail.truncated {
        text.push_str("(The daemon dropped the start of this log.)\n\n");
    }
    for command in &snapshot.detail.commands {
        let state = match command.status {
            SetupCommandStatus::Running => "running".to_string(),
            SetupCommandStatus::Completed => "completed".to_string(),
            SetupCommandStatus::Failed => match command.exit_code {
                Some(code) => format!("failed, exit {code}"),
                None => "failed".to_string(),
            },
            SetupCommandStatus::Unknown => "unknown".to_string(),
        };
        let duration = command
            .duration_ms
            .map(|milliseconds| {
                format!(
                    ", {}",
                    format_duration(Duration::from_secs_f64(milliseconds / 1000.))
                )
            })
            .unwrap_or_default();
        text.push_str(&format!("$ {}  ({state}{duration})\n", command.command));
        text.push_str(&command.log);
        if !command.log.is_empty() && !command.log.ends_with('\n') {
            text.push('\n');
        }
        text.push('\n');
    }
    if let Some(error) = &snapshot.error {
        text.push_str(error);
        text.push('\n');
    }
    text
}

/// Opens the log in a read-only tab of `workspace`.
pub(crate) fn open_setup_log(
    workspace: &Entity<workspace::Workspace>,
    title: String,
    text: String,
    cx: &mut AsyncWindowContext,
) -> Result<()> {
    workspace.update_in(cx, |workspace, window, cx| {
        let project = workspace.project().clone();
        // A buffer that starts with its text is not dirty, so closing the tab asks nothing.
        let buffer = cx.new(|cx| {
            let mut buffer = Buffer::local(text, cx);
            buffer.set_capability(Capability::ReadOnly, cx);
            buffer
        });
        let multibuffer = cx.new(|cx| MultiBuffer::singleton(buffer, cx).with_title(title));
        let editor = cx.new(|cx| {
            let mut editor = Editor::for_multibuffer(multibuffer, Some(project), window, cx);
            editor.set_soft_wrap_mode(language::language_settings::SoftWrap::EditorWidth, cx);
            editor
        });
        workspace.add_item_to_active_pane(Box::new(editor), None, true, window, cx);
    })
}
