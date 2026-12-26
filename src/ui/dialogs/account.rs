use crate::domain::Role as AppRole;
use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    pub(crate) fn user_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let active = self.settings_ui.user_active;
        let mut body = v_flex().w_full().gap(px(10.));
        for (label, key) in [
            ("登录账号", "u_username"),
            ("显示姓名", "u_display"),
            ("密码（编辑时留空则不修改）", "u_password"),
            ("提成比例（万分比）", "u_commission"),
            ("邮箱", "u_email"),
            ("手机号", "u_phone"),
        ] {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted).w(px(170.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        body = body
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("角色").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(170.)))
                    .child(cycle_button(&p, self.settings_ui.user_role.label().to_string(), cx.listener(|this, _, _, cx| {
                        this.settings_ui.user_role = match this.settings_ui.user_role {
                            AppRole::Admin => AppRole::Manager,
                            AppRole::Manager => AppRole::Clerk,
                            AppRole::Clerk => AppRole::Technician,
                            AppRole::Technician => AppRole::Stock,
                            AppRole::Stock => AppRole::Admin,
                        };
                        cx.notify();
                    }))),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("状态").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(170.)))
                    .child(cycle_button(
                        &p,
                        if active { "启用".to_string() } else { "停用".to_string() },
                        cx.listener(|this, _, _, cx| {
                            this.settings_ui.user_active = !this.settings_ui.user_active;
                            cx.notify();
                        }),
                    )),
            );
        let edit_id = self.settings_ui.user_edit_id.clone();
        let title = if edit_id.is_some() { "编辑用户" } else { "新增用户" };
        let role = self.settings_ui.user_role;
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("user-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_ui.show_user = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("user-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let draft = UserDraft {
                            username: this.text("u_username", cx),
                            display_name: this.text("u_display", cx),
                            password: this.text("u_password", cx),
                            role,
                            commission_rate: this.text("u_commission", cx).parse().unwrap_or(0),
                            active: this.settings_ui.user_active,
                            email: this.text("u_email", cx),
                            phone: this.text("u_phone", cx),
                        };
                        let id = edit_id.clone();
                        this.with_auth(|a| Task::SaveUser {
                            auth: a.clone(),
                            user_id: id,
                            draft,
                        });
                        this.settings_ui.show_user = false;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, title, "管理员可维护账号角色、提成比例与启停状态", body, footer)
            .into_any_element()
    }

    pub(crate) fn detail_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let d = self.repair.detail.clone().unwrap();
        let mut body = v_flex().gap(px(8.));
        body = body
            .child(
                Label::new(format!("客户：{} 设备：{}", d.customer, d.device))
                    .text_size(px(TEXT_BODY)).text_color(p.text),
            )
            .child(
                Label::new(format!("状态：{} 故障：{}", d.status.label(), d.fault_desc))
                    .text_size(px(TEXT_AUX)).text_color(p.muted),
            )
            .child(Label::new("费用明细（报价）").text_size(px(TEXT_BODY)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (name, qty, price, _, _, discount) in &d.quote {
            let net = price.saturating_mul(*qty) - *discount;
            body = body.child(
                Label::new(if *discount > 0 {
                    format!(
                        "{} ×{} 原价 {} · 优惠 {} · 小计 {}",
                        name,
                        qty,
                        fmt_money(*price * *qty),
                        fmt_money(*discount),
                        fmt_money(net)
                    )
                } else {
                    format!("{} ×{} 小计 {}", name, qty, fmt_money(net))
                })
                    .text_size(px(TEXT_AUX)).text_color(p.text),
            );
        }
        body = body.child(Label::new("领料成本").text_size(px(TEXT_BODY)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (name, qty, cost, ct) in &d.usages {
            body = body.child(
                Label::new(format!("{} ×{} {} {}", name, qty, fmt_money(*cost), ct.label()))
                    .text_size(px(TEXT_AUX)).text_color(p.text),
            );
        }
        body = body.child(
            Label::new(format!(
                "报价 {} · 优惠 {} · 应收 {} · 已收 {} · 成本 {} · 定金 {}",
                fmt_money(d.quoted_fee), fmt_money(d.quote_discount), fmt_money(d.final_fee), fmt_money(d.paid), fmt_money(d.parts_cost), fmt_money(d.deposit)
            ))
            .text_size(px(TEXT_BODY)).text_color(p.primary),
        );
        if d.warranty_free {
            body = body.child(
                Label::new(format!(
                    "质保期内返修免单{}{}",
                    d.parent_order_no
                        .as_ref()
                        .map(|no| format!(" · 原工单 {no}"))
                        .unwrap_or_default(),
                    d.parent_warranty_end
                        .as_ref()
                        .map(|end| format!(" · 原质保至 {}", end.chars().take(10).collect::<String>()))
                        .unwrap_or_default()
                ))
                .text_size(px(TEXT_AUX))
                .text_color(p.success),
            );
        }
        body = body.child(Label::new("状态日志").text_size(px(TEXT_BODY)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (from, to, note) in &d.logs {
            let from_label = if from.is_empty() {
                "新建".to_string()
            } else {
                RepairStatus::parse(from).label().to_string()
            };
            let to_label = RepairStatus::parse(to).label();
            body = body.child(
                Label::new(format!("{from_label} → {to_label}（{note}）"))
                    .text_size(px(TEXT_MICRO)).text_color(p.muted),
            );
        }
        let mut footer = h_flex().w_full().items_center().gap(px(8.)).child({
            let id = d.id.clone();
            Button::new("detail-print-intake")
                .secondary()
                .label("接机单")
                .on_click(cx.listener(move |this, _, _, cx| {
                    let id = id.clone();
                    this.with_auth(|a| Task::PrintDocument {
                        auth: a.clone(),
                        document: PrintDocument::RepairIntake(id),
                    });
                    cx.notify();
                }))
        });
        if !d.quote.is_empty() {
            let id = d.id.clone();
            footer = footer.child(
                Button::new("detail-print-quote")
                    .secondary()
                    .label("报价单")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        this.with_auth(|a| Task::PrintDocument {
                            auth: a.clone(),
                            document: PrintDocument::RepairQuote(id),
                        });
                        cx.notify();
                    })),
            );
        }
        if matches!(d.status, RepairStatus::Ready | RepairStatus::Done) {
            let id = d.id.clone();
            footer = footer.child(
                Button::new("detail-print-pickup")
                    .secondary()
                    .label("取机单")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        this.with_auth(|a| Task::PrintDocument {
                            auth: a.clone(),
                            document: PrintDocument::RepairPickup(id),
                        });
                        cx.notify();
                    })),
            );
        }
        footer = footer.child(div().flex_1()).child(
            Button::new("detail-close")
                .primary()
                .label("知道了")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.repair.detail_open = false;
                    cx.notify();
                })),
        );
        self.modal_frame(cx, &format!("工单 {}", d.order_no), "费用与状态记录", body, footer)
            .into_any_element()
    }
}
