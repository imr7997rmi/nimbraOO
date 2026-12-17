//! nimbraOO: Settings › Composing › Nextcloud links. The server, the user and an app
//! password (kept in the system keychain, never shown again once saved), and the synced
//! folder, read from the desktop client when left empty (`crate::nextcloud`).

use super::*;
use crate::nextcloud;

/// The section's fields.
pub(super) struct NextcloudPane {
    pub(super) url: Entity<TextInput>,
    pub(super) user: Entity<TextInput>,
    pub(super) password: Entity<TextInput>,
    pub(super) local: Entity<TextInput>,
    pub(super) remote: Entity<TextInput>,
    filled: bool,
    busy: bool,
    /// What the last save of the password did.
    note: Option<(bool, SharedString)>,
}

impl NextcloudPane {
    pub(super) fn new(
        url: Entity<TextInput>,
        user: Entity<TextInput>,
        password: Entity<TextInput>,
        local: Entity<TextInput>,
        remote: Entity<TextInput>,
    ) -> Self {
        Self {
            url,
            user,
            password,
            local,
            remote,
            filled: false,
            busy: false,
            note: None,
        }
    }
}

impl SettingsWindow {
    /// Fills the fields from the settings the first time the section shows.
    fn fill_nextcloud_fields(&mut self, cx: &mut Context<Self>) {
        if self.nextcloud.filled {
            return;
        }
        self.nextcloud.filled = true;
        let s = nextcloud::load();
        let pane = &self.nextcloud;
        for (input, text) in [
            (&pane.url, s.url),
            (&pane.user, s.username),
            (&pane.local, s.local_path),
            (&pane.remote, s.remote_path),
        ] {
            input.update(cx, |i, cx| i.set(text, usize::MAX, cx));
        }
    }

    /// A field was typed in: saved as it is.
    pub(super) fn nextcloud_field_changed(&mut self, cx: &mut Context<Self>) {
        if !self.nextcloud.filled {
            return;
        }
        let url = self.nextcloud.url.read(cx).text();
        let user = self.nextcloud.user.read(cx).text();
        let local = self.nextcloud.local.read(cx).text();
        let remote = self.nextcloud.remote.read(cx).text();
        nextcloud::change(|s| {
            s.url = url.trim().to_string();
            s.username = user.trim().to_string();
            s.local_path = local.trim().to_string();
            s.remote_path = remote.trim().to_string();
        });
        cx.notify();
    }

    /// Saves the password typed (or, `forget`, removes the saved one), off the main thread.
    pub(super) fn nextcloud_save_password(&mut self, forget: bool, cx: &mut Context<Self>) {
        let password = if forget {
            String::new()
        } else {
            self.nextcloud.password.read(cx).text()
        };
        if !forget && password.is_empty() {
            return;
        }
        self.nextcloud
            .password
            .update(cx, |i, cx| i.set(String::new(), 0, cx));
        self.nextcloud.busy = true;
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { nextcloud::set_password(&password) })
                .await;
            this.update(cx, |this, cx| {
                this.nextcloud.busy = false;
                this.nextcloud.note = Some(match done {
                    Ok(()) if forget => (false, t!("settings-nextcloud-password-forgotten")),
                    Ok(()) => (false, t!("settings-nextcloud-password-saved")),
                    Err(e) => (true, e.to_string().into()),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The Nextcloud group for Settings › Composing.
    pub(super) fn nextcloud_group(&mut self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        self.fill_nextcloud_fields(cx);
        let settings = nextcloud::load();
        let field = |this: &Self, input: &Entity<TextInput>, cx: &mut Context<Self>| {
            let focus = input.read(cx).focus_handle(cx);
            div()
                .relative()
                .flex()
                .items_center()
                .h(dp(34.))
                .px(dp(12.))
                .w_full()
                .rounded(dp(9.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border)
                .child(input.clone())
                .child(this.stops.reveal_for(&focus, 9., t))
        };
        let detected = nextcloud::detect_folder();
        let folder_detail = match (&detected, settings.local_path.trim().is_empty()) {
            (Some((local, remote)), true) => {
                t!("settings-nextcloud-folder-detected", local = local.as_str(), remote = remote.as_str())
            }
            (None, true) => t!("settings-nextcloud-folder-none"),
            _ => t!("settings-nextcloud-folder-detail"),
        };
        let password_detail = if settings.has_password {
            t!("settings-ai-key-saved")
        } else {
            t!("settings-nextcloud-password-detail")
        };
        let password_row = stacked_row(
            t,
            &t!("settings-nextcloud-password"),
            &password_detail,
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .w_full()
                .child(
                    field(self, &self.nextcloud.password, cx)
                        .flex_1()
                        .min_w(dp(0.)),
                )
                .child(
                    button(t, ButtonKind::Secondary, &t!("settings-ai-key-save"), None)
                        .id("nextcloud-password-save")
                        .h(dp(34.))
                        .press_soft()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.nextcloud_save_password(false, cx)),
                        ),
                )
                .when(settings.has_password, |d| {
                    d.child(
                        button(t, ButtonKind::Ghost, &t!("settings-ai-key-forget"), None)
                            .id("nextcloud-password-forget")
                            .h(dp(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nextcloud_save_password(true, cx)
                            })),
                    )
                }),
        );
        let mut rows = vec![
            div()
                .px(dp(16.))
                .py(dp(12.))
                .child(meta(t!("settings-nextcloud-about"), t.text3))
                .into_any_element(),
            stacked_row(
                t,
                &t!("settings-nextcloud-url"),
                "",
                field(self, &self.nextcloud.url, cx),
            ),
            stacked_row(
                t,
                &t!("settings-nextcloud-user"),
                "",
                field(self, &self.nextcloud.user, cx),
            ),
            password_row,
            stacked_row(
                t,
                &t!("settings-nextcloud-local"),
                &folder_detail,
                field(self, &self.nextcloud.local, cx),
            ),
            stacked_row(
                t,
                &t!("settings-nextcloud-remote"),
                "",
                field(self, &self.nextcloud.remote, cx),
            ),
        ];
        if let Some((error, note)) = self.nextcloud.note.clone() {
            rows.push(
                div()
                    .px(dp(16.))
                    .py(dp(10.))
                    .child(meta(note, if error { t.rose } else { t.mint }))
                    .into_any_element(),
            );
        }
        let title = t!("settings-nextcloud");
        group(t, Some(&title), rows)
    }
}
