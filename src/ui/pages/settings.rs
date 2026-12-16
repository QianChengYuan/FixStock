use crate::db::db_path;
use crate::domain::Role as AppRole;
use crate::task::Task;
use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- settings -----------------------------------------------------------

    pub(crate) fn start_update_check(&mut self, cx: &mut gpui_kit::Context<Self>) {
        self.settings_ui.update_state = UpdateState::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::update::check_latest() })
                .await;
            if let Some(this) = this.upgrade() {
                let _ = this.update(cx, |this, cx| {
                    this.settings_ui.update_state = match result {
                        Ok(crate::update::CheckResult::Available(info)) => {
                            UpdateState::Available(info)
                        }
                        Ok(crate::update::CheckResult::UpToDate { latest, .. }) => {
                            UpdateState::UpToDate { latest }
                        }
                        Err(e) => UpdateState::Error(e),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn start_update_download(
        &mut self,
        info: crate::update::UpdateInfo,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.settings_ui.update_state = UpdateState::Downloading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let staged = crate::update::stage_update_for_current(&info)?;
                    crate::update::apply_update_and_restart(&staged)?;
                    Ok::<(), String>(())
                })
                .await;
            if let Some(this) = this.upgrade() {
                let _ = this.update(cx, |this, cx| match result {
                    Ok(()) => {
                        cx.quit();
                    }
                    Err(e) => {
                        this.settings_ui.update_state = UpdateState::Error(e);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn update_section(
        &mut self,
        p: Palette,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let version = crate::update::current_version();
        let mut section = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                Label::new("软件更新")
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text),
            )
            .child(
                Label::new(format!("当前版本 v{version}"))
                    .text_size(px(12.))
                    .text_color(p.muted),
            )
            .child(
                Label::new("通过 GitHub Releases 在线检查并自动更新")
                    .text_size(px(11.))
                    .text_color(p.muted),
            );
        match &self.settings_ui.update_state {
            UpdateState::Idle => {
                section = section.child(
                    Button::new("check-update")
                        .ghost()
                        .label("检查更新")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_update_check(cx);
                        })),
                );
            }
            UpdateState::Checking => {
                section = section.child(
                    Button::new("check-update")
                        .ghost()
                        .disabled(true)
                        .label("正在检查更新..."),
                );
            }
            UpdateState::UpToDate { latest } => {
                let latest = latest.clone();
                section = section
                    .child(
                        Label::new(format!("已是最新版本（最新 v{latest}）"))
                            .text_size(px(12.))
                            .text_color(p.success),
                    )
                    .child(
                        Button::new("check-update")
                            .ghost()
                            .label("重新检查")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_update_check(cx);
                            })),
                    );
            }
            UpdateState::Available(info) => {
                let notes: String = info.notes.trim().chars().take(200).collect();
                let info_for_click = info.clone();
                let mut col = v_flex().w_full().gap(px(6.)).child(
                    Label::new(format!("发现新版本 v{}", info.version))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.primary),
                );
                if !notes.is_empty() {
                    col = col.child(
                        Label::new(notes)
                            .text_size(px(11.))
                            .text_color(p.muted)
                            .w_full(),
                    );
                }
                col = col.child(
                    Button::new("download-update")
                        .primary()
                        .label("下载并安装更新")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_update_download(info_for_click.clone(), cx);
                        })),
                );
                section = section.child(col);
            }
            UpdateState::Downloading => {
                section = section.child(
                    Button::new("download-update")
                        .primary()
                        .disabled(true)
                        .label("正在下载并校验更新..."),
                );
            }
            UpdateState::Error(e) => {
                let msg = e.clone();
                section = section
                    .child(
                        Label::new(format!("更新失败：{msg}"))
                            .text_size(px(12.))
                            .text_color(p.danger)
                            .w_full(),
                    )
                    .child(
                        Button::new("check-update")
                            .ghost()
                            .label("重试检查更新")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_update_check(cx);
                            })),
                    );
            }
        }
        section.into_any_element()
    }

    pub(crate) fn settings_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        if !self.settings_ui.settings_synced {
            self.set_text("set_store", &self.data.settings.store_name, window, cx);
            self.set_text("set_days", &self.data.settings.warranty_days.to_string(), window, cx);
            self.set_text("set_terms", &self.data.settings.warranty_terms, window, cx);
            let cur_dir = crate::db::data_dir().display().to_string();
            self.set_text("set_dbdir", &cur_dir, window, cx);
            self.settings_ui.settings_synced = true;
        }
        let can_users = self
            .session.auth
            .as_ref()
            .map(|a| a.can(Permission::ManageUsers))
            .unwrap_or(false);
        let head = page_title(&p, "设置", "账号、业务参数与数据备份");

        let mut account = v_flex().w_full().gap(px(10.));
        if let Some(auth) = &self.session.auth {
            account = account.child(
                h_flex()
                    .gap(px(10.))
                    .child(Label::new(auth.username.clone()).text_size(px(14.)).text_color(p.primary))
                    .child(pill(&p, auth.role.label(), p.primary)),
            );
        }
        account = account
            .child(Label::new("修改密码").text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(self.input_el("pwd_old"))
            .child(self.input_el("pwd_new"))
            .child(self.input_el("pwd_confirm"))
            .child(
                Button::new("change-pwd")
                    .primary()
                    .label("保存新密码")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let old = this.text("pwd_old", cx);
                        let new = this.text("pwd_new", cx);
                        let confirm = this.text("pwd_confirm", cx);
                        if new.is_empty() {
                            this.toast.message = Some("请输入新密码".into());
                        } else if new != confirm {
                            this.toast.message = Some("两次输入的新密码不一致".into());
                        } else if old.is_empty() {
                            this.toast.message = Some("请输入原密码".into());
                        } else {
                            this.with_auth(|a| Task::ChangePassword {
                                auth: a.clone(),
                                old_password: old,
                                new_password: new,
                            });
                            this.set_text("pwd_old", "", window, cx);
                            this.set_text("pwd_new", "", window, cx);
                            this.set_text("pwd_confirm", "", window, cx);
                        }
                        cx.notify();
                    })),
            );

        let update_section = self.update_section(p, cx);
        let data = v_flex()
            .w_full()
            .min_w(px(0.))
            .gap(px(10.))
            .child(Label::new("门店与业务参数").text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(Label::new("门店名称").text_size(px(12.)).text_color(p.muted))
            .child(self.input_el("set_store"))
            .child(Label::new("质保天数").text_size(px(12.)).text_color(p.muted))
            .child(self.input_el("set_days"))
            .child(Label::new("质保条款").text_size(px(12.)).text_color(p.muted))
            .child(self.input_el("set_terms"))
            .child(
                Button::new("save-settings")
                    .primary()
                    .label("保存业务设置")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let settings = StoreSettings {
                            store_name: this.text("set_store", cx),
                            warranty_days: this.text("set_days", cx).parse().unwrap_or(90),
                            warranty_terms: this.text("set_terms", cx),
                        };
                        this.with_auth(|a| Task::SaveSettings { auth: a.clone(), settings });
                        cx.notify();
                    })),
            )
            .child(Label::new("数据位置").text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(
                Label::new(db_path().display().to_string())
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .w_full()
                    .truncate(),
            )
            .child(
                Label::new(format!(
                    "默认使用软件安装目录：{}",
                    crate::config::install_dir().display()
                ))
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .w_full()
                    .truncate(),
            )
            .child(Label::new("数据目录（留空使用默认位置）").text_size(px(12.)).text_color(p.muted))
            .child(self.input_el("set_dbdir"))
            .child(
                Button::new("save-dbdir")
                    .ghost()
                    .label("迁移数据库并保存位置")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let dir = this.text("set_dbdir", cx);
                        this.with_auth(|a| Task::MigrateDataDir { auth: a.clone(), dir });
                        cx.notify();
                    })),
            )
            .child(
                Label::new("备份保留最近 7 份，启动时自动检查是否超过 24 小时未备份")
                    .text_size(px(11.))
                    .text_color(p.muted),
            )
            .child(
                Button::new("backup-settings")
                    .ghost()
                    .label("立即备份数据库")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::Backup { auth: a.clone() });
                        cx.notify();
                    })),
            )
            .child(div().w_full().h(px(1.)).bg(p.border))
            .child(update_section);

        let mut users_panel = div().into_any_element();
        if can_users {
            let mut users = v_flex().w_full().gap(px(2.));
            users = users.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(Label::new("用户与权限").text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
                    .child(
                        Button::new("user-new")
                            .primary()
                            .small()
                            .label("＋ 新增用户")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.settings_ui.user_edit_id = None;
                                this.settings_ui.user_role = AppRole::Admin;
                                this.settings_ui.user_active = true;
                                this.set_text("u_username", "", window, cx);
                                this.set_text("u_display", "", window, cx);
                                this.set_text("u_password", "", window, cx);
                                this.set_text("u_commission", "0", window, cx);
                                this.set_text("u_email", "", window, cx);
                                this.set_text("u_phone", "", window, cx);
                                this.settings_ui.show_user = true;
                                cx.notify();
                            })),
                    ),
            );
            users = users.child(table_header(
                &p,
                &["账号", "姓名", "角色", "提成比例", "状态", "操作"],
                &[0., 90., 70., 80., 60., 54.],
            ));
            for u in &self.data.users {
                let uid = u.id.clone();
                let uname = u.username.clone();
                let dname = u.display_name.clone();
                let role_s = u.role.as_str().to_string();
                let comm = u.commission_rate.to_string();
                let email = u.email.clone();
                let phone = u.phone.clone();
                let active = u.active;
                users = users.child(table_row(
                    &p,
                    vec![
                        text_cell(&p, u.username.clone(), 0., p.text),
                        text_cell(&p, u.display_name.clone(), 90., p.text),
                        text_cell(&p, u.role.label().to_string(), 70., p.muted),
                        text_cell(&p, format!("{}%", u.commission_rate as f64 / 100.0), 80., p.muted),
                        pill_cell(&p, if active { "启用" } else { "停用" }, 60., if active { p.success } else { p.danger }),
                        div().w(px(54.)).flex_shrink_0().child(
                            Button::new(format!("edit-user-{}", u.id))
                                .ghost()
                                .small()
                                .label("编辑")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.settings_ui.user_edit_id = Some(uid.clone());
                                    this.settings_ui.user_role = AppRole::parse(&role_s);
                                    this.settings_ui.user_active = active;
                                    this.set_text("u_username", &uname, window, cx);
                                    this.set_text("u_display", &dname, window, cx);
                                    this.set_text("u_password", "", window, cx);
                                    this.set_text("u_commission", &comm, window, cx);
                                    this.set_text("u_email", &email, window, cx);
                                    this.set_text("u_phone", &phone, window, cx);
                                    this.settings_ui.show_user = true;
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                    ],
                    false,
                ));
            }
            if self.data.users.is_empty() {
                users = users.child(placeholder(&p, "暂无用户"));
            }
            users_panel = panel(&p, "用户管理", table_scroll(users)).into_any_element();
        }

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .flex_wrap()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(320.))
                            .child(panel(&p, "账号安全", account)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(320.))
                            .child(panel(&p, "业务设置与备份", data)),
                    ),
            )
            .child(users_panel)
    }
}
