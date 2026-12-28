use crate::db::db_path;
use crate::domain::Role as AppRole;
use crate::task::Task;
use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

/// 操作日志的动作码转为适合设置页展示的中文名称；未知动作保留原始值。
fn audit_action_label(action: &str) -> &str {
    match action {
        "change_password" => "修改密码",
        "update_user" => "修改用户",
        "create_user" => "新增用户",
        "save_settings" => "保存门店参数",
        "save_part" => "保存配件档案",
        "save_customer" => "保存客户资料",
        "update_customer" => "修改客户资料",
        "delete_customer" => "删除客户资料",
        "create_repair" => "新建维修工单",
        "update_fault" => "修改故障信息",
        "assign_technician" => "分配维修工程师",
        "set_quote" => "设置维修报价",
        "consume_parts" => "领用配件",
        "replace_consumed_part" => "更换已领配件",
        "return_parts" => "退回配件",
        "finish_repair" => "完成维修",
        "add_deposit" => "收取定金",
        "pay_repair" => "维修收款",
        "pickup_repair" => "工单取机",
        "refund_repair" => "维修退款",
        "repair_status" => "变更工单状态",
        "save_supplier" => "保存供应商",
        "delete_supplier" => "删除供应商",
        "create_purchase" => "新建采购单",
        "receive_purchase" => "采购入库",
        "return_purchase" => "采购退货",
        "cancel_purchase" => "取消采购单",
        "create_sale" => "新建销售单",
        "repay_credit" => "客户还款",
        "return_sale" => "销售退货",
        "void_sale" => "作废销售单",
        "adjust_stock" => "库存调整",
        "scrap_stock" => "库存报废",
        "reverse_stock_move" => "冲销库存流水",
        "create_stocktake" => "新建盘点单",
        "confirm_stocktake" => "确认盘点",
        "cancel_stocktake" => "取消盘点",
        "add_dictionary_item" => "新增基础资料",
        "update_dictionary_item" => "修改基础资料",
        "delete_dictionary_item" => "删除基础资料",
        "create_income_expense" => "新增收支记录",
        "create_recycle_order" => "回收登记",
        "void_recycle_order" => "撤销回收",
        "load_demo_data" => "载入测试数据",
        "clear_business_data" => "清空业务数据",
        _ => action,
    }
}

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
        let mut section = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                Label::new("通过 GitHub Releases 在线检查并自动更新")
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted)
                    .w_full(),
            );
        match &self.settings_ui.update_state {
            UpdateState::Idle => {
                section = section.child(
                    Button::new("check-update")
                        .secondary()
                        .label("检查更新")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_update_check(cx);
                        })),
                );
            }
            UpdateState::Checking => {
                section = section.child(
                    Button::new("check-update")
                        .secondary()
                        .disabled(true)
                        .label("正在检查更新..."),
                );
            }
            UpdateState::UpToDate { latest } => {
                let latest = latest.clone();
                section = section
                    .child(
                        Label::new(format!("已是最新版本（最新 v{latest}）"))
                            .text_size(px(TEXT_AUX))
                            .text_color(p.success),
                    )
                    .child(
                        Button::new("check-update")
                            .secondary()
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
                        .text_size(px(TEXT_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.primary),
                );
                if !notes.is_empty() {
                    col = col.child(
                        Label::new(notes)
                            .text_size(px(TEXT_MICRO))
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
                            .text_size(px(TEXT_AUX))
                            .text_color(p.danger)
                            .w_full(),
                    )
                    .child(
                        Button::new("check-update")
                            .secondary()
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
            self.set_text("set_phone", &self.data.settings.store_phone, window, cx);
            self.set_text("set_address", &self.data.settings.store_address, window, cx);
            self.set_text("set_logo", &self.data.settings.store_logo, window, cx);
            self.set_text(
                "set_paper",
                if self.data.settings.paper_width == 58 { "58mm" } else { "80mm" },
                window,
                cx,
            );
            let cur_dir = crate::db::data_dir().display().to_string();
            self.set_text("set_dbdir", &cur_dir, window, cx);
            self.settings_ui.settings_synced = true;
        }
        let can_users = self
            .session.auth
            .as_ref()
            .map(|a| a.can(Permission::ManageUsers))
            .unwrap_or(false);
        let can_manage_data = self
            .session
            .auth
            .as_ref()
            .map(|a| a.role == AppRole::Admin)
            .unwrap_or(false);
        let mut head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "设置", "账号安全、门店参数、数据备份与操作日志"))
            .child(div().flex_1());
        if can_manage_data {
            head = head
                .child(
                    Button::new("open-demo-seed")
                        .secondary()
                        .small()
                        .label("载入测试数据")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_ui.show_demo_seed = true;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("open-clear-data")
                        .danger()
                        .small()
                        .label("清空数据")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_ui.clear_scope = ClearDataScope::default();
                            this.settings_ui.show_clear_data = true;
                            cx.notify();
                        })),
                );
        }

        let mut account = v_flex().w_full().gap(px(10.));
        if let Some(auth) = &self.session.auth {
            account = account.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(RADIUS_CONTROL))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        Label::new(auth.username.clone())
                            .text_size(px(TEXT_BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    )
                    .child(pill(&p, auth.role.label(), p.primary)),
            );
        }
        account = account
            .child(
                Label::new("修改密码")
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text),
            )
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
                            this.toast.error("请输入新密码");
                        } else if new.chars().count() < 6 {
                            this.toast.error("新密码至少 6 位");
                        } else if new != confirm {
                            this.toast.error("两次输入的新密码不一致");
                        } else if old.is_empty() {
                            this.toast.error("请输入原密码");
                        } else if old == new {
                            this.toast.error("新密码不能与原密码相同");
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

        let version = crate::update::current_version();
        let update_section = self.update_section(p, cx);

        let business_fields = v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                h_flex()
                    .w_full()
                    .items_end()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(Label::new("门店名称").text_size(px(TEXT_AUX)).text_color(p.muted))
                            .child(self.input_el("set_store")),
                    )
                    .child(
                        v_flex()
                            .w(px(112.))
                            .flex_shrink_0()
                            .gap(px(6.))
                            .child(Label::new("质保天数").text_size(px(TEXT_AUX)).text_color(p.muted))
                            .child(self.input_el("set_days")),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(Label::new("质保条款").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(self.input_el("set_terms")),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_end()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(Label::new("门店电话（打印抬头）").text_size(px(TEXT_AUX)).text_color(p.muted))
                            .child(self.input_el("set_phone")),
                    )
                    .child(
                        v_flex()
                            .w(px(132.))
                            .flex_shrink_0()
                            .gap(px(6.))
                            .child(Label::new("小票纸张").text_size(px(TEXT_AUX)).text_color(p.muted))
                            .child(
                                Button::new("set-paper-cycle")
                                    .secondary()
                                    .label(self.text("set_paper", cx))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let next = if this.text("set_paper", cx).starts_with("58") {
                                            "80mm"
                                        } else {
                                            "58mm"
                                        };
                                        this.set_text("set_paper", next, window, cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(Label::new("门店地址（打印抬头）").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(self.input_el("set_address")),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(Label::new("Logo 图片路径（PNG/JPG，可选）").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(self.input_el("set_logo")),
            );
        let business = v_flex()
            .flex_1()
            .w_full()
            .justify_between()
            .gap(px(10.))
            .child(business_fields)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        Label::new("保存后用于新工单与质保展示")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    )
                    .child(
                        Button::new("save-settings")
                            .primary()
                            .label("保存业务设置")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let store_name = this.text("set_store", cx).trim().to_string();
                                let terms = this.text("set_terms", cx).trim().to_string();
                                let days = this.text("set_days", cx).trim().to_string();
                                let phone = this.text("set_phone", cx).trim().to_string();
                                let address = this.text("set_address", cx).trim().to_string();
                                let logo = this.text("set_logo", cx).trim().to_string();
                                let paper = this.text("set_paper", cx);
                                let paper_width = if paper.starts_with("58") { 58 } else { 80 };
                                if store_name.is_empty() {
                                    this.toast.error("门店名称必填");
                                } else if terms.is_empty() {
                                    this.toast.error("质保条款不能为空");
                                } else if phone.chars().count() > 40 {
                                    this.toast.error("门店电话不能超过 40 个字符");
                                } else if address.chars().count() > 120 {
                                    this.toast.error("门店地址不能超过 120 个字符");
                                } else {
                                    match days.parse::<i64>() {
                                        Ok(warranty_days) if (1..=3650).contains(&warranty_days) => {
                                            this.with_auth(|a| Task::SaveSettings {
                                                auth: a.clone(),
                                                settings: StoreSettings {
                                                    store_name,
                                                    warranty_days,
                                                    warranty_terms: terms,
                                                    store_phone: phone,
                                                    store_address: address,
                                                    store_logo: logo,
                                                    paper_width,
                                                },
                                            });
                                        }
                                        _ => this.toast.error("质保天数需在 1~3650 之间"),
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            );

        let data = v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(Label::new("当前数据库").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(
                        div()
                            .w_full()
                            .px(px(12.))
                            .py(px(8.))
                            .rounded(px(RADIUS_CONTROL))
                            .bg(p.bg)
                            .border_1()
                            .border_color(p.border)
                            .child(
                                Label::new(db_path().display().to_string())
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.text)
                                    .w_full()
                                    .truncate(),
                            ),
                    ),
            )
            .child(
                Label::new(format!(
                    "默认位置：{}",
                    crate::config::install_dir().display()
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted)
                .w_full()
                .truncate(),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(
                        Label::new("数据目录（留空使用默认位置）")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    )
                    .child(self.input_el("set_dbdir")),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("backup-settings")
                            .secondary()
                            .label("立即备份数据库")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.with_auth(|a| Task::Backup { auth: a.clone() });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-dbdir")
                            .secondary()
                            .label("迁移并保存位置")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let dir = this.text("set_dbdir", cx);
                                this.with_auth(|a| Task::MigrateDataDir { auth: a.clone(), dir });
                                cx.notify();
                            })),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(2.))
                    .child(
                        Label::new("自动备份：启动时检查，超过 24 小时未备份则自动备份，保留最近 7 份；备份时数据库与工单过程附件目录一并复制到同一批次，恢复时需同时保留 .db 与同名 _attachments 目录。")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted)
                            .w_full(),
                    )
                    .child(
                        Label::new("迁移数据目录时会同步复制 attachments 附件目录，重启软件后生效；数据库与附件目录请保持存放在同一数据目录，分开备份时需确保两者一致。")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted)
                            .w_full(),
                    ),
            );

        let mut users_panel = div().into_any_element();
        if can_users {
            let mut users = v_flex().w_full().gap(px(2.));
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
            let trailing = h_flex()
                .items_center()
                .gap(px(8.))
                .child(
                    Label::new(format!("共 {} 人", self.data.users.len()))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                )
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
                )
                .into_any_element();
            users_panel = panel_with_action(&p, "用户管理", Some(trailing), table_scroll(users))
                .into_any_element();
        }

        let update_trailing = pill(&p, &format!("v{version}"), p.primary).into_any_element();
        let log_trailing = h_flex()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!(
                    "最近 {} 条记录",
                    self.dictionary.dicts.operation_logs.len()
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
            )
            .child(
                Button::new("refresh-audit-logs")
                    .secondary()
                    .small()
                    .label("刷新")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(Task::ListDictionaries);
                        cx.notify();
                    })),
            )
            .into_any_element();
        let logs_panel = {
            let logs = &self.dictionary.dicts.operation_logs;
            let mut rows = v_flex().w_full().gap(px(2.)).child(table_header(
                &p,
                &["时间", "操作人", "动作", "详情"],
                &[150., 100., 170., 0.],
            ));
            for (time, user, action, detail) in logs {
                let time_text = time
                    .chars()
                    .take(16)
                    .collect::<String>()
                    .replace('T', " ");
                rows = rows.child(table_row(
                    &p,
                    vec![
                        text_cell(&p, time_text, 150., p.muted),
                        text_cell(&p, user.clone(), 100., p.text),
                        text_cell(&p, audit_action_label(action).to_string(), 170., p.primary),
                        text_cell(&p, detail.clone(), 0., p.muted),
                    ],
                    false,
                ));
            }
            if logs.is_empty() {
                rows = rows.child(placeholder(&p, "暂无操作日志"));
            }
            let logs_body = v_flex()
                .w_full()
                .gap(px(6.))
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .max_h(px(240.))
                        .overflow_y_scrollbar()
                        .child(table_scroll(rows)),
                )
                .child(
                    Label::new("记录保存最近 100 条操作，按时间倒序排列。")
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                );
            panel_with_action(&p, "操作日志", Some(log_trailing), logs_body)
        };
        let left_column = v_flex()
            .w(px(360.))
            .flex_shrink_0()
            .gap(px(SPACE_4))
            .child(panel(&p, "账号安全", account))
            .child(panel_with_action(
                &p,
                "软件更新",
                Some(update_trailing),
                update_section,
            ));
        let right_column = v_flex()
            .flex_1()
            .min_w(px(420.))
            .gap(px(SPACE_4))
            .child(
                h_flex()
                    .w_full()
                    .items_stretch()
                    .flex_wrap()
                    .gap(px(SPACE_4))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(300.))
                            .child(
                                card_frame(&p)
                                    .w_full()
                                    .h_full()
                                    .child(panel_header(&p, "门店与业务参数", None))
                                    .child(business),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(300.))
                            .child(
                                card_frame(&p)
                                    .w_full()
                                    .h_full()
                                    .child(panel_header(&p, "数据与备份", None))
                                    .child(data),
                            ),
                    ),
            )
            .child(users_panel);

        let main_area = h_flex()
            .w_full()
            .items_start()
            .flex_wrap()
            .gap(px(SPACE_4))
            .child(left_column)
            .child(right_column);

        v_flex()
            .w_full()
            .gap(px(SPACE_4))
            .child(head)
            .child(main_area)
            .child(logs_panel)
    }
}
