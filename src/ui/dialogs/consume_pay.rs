use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

fn next_method(method: PaymentMethod) -> PaymentMethod {
    match method {
        PaymentMethod::Cash => PaymentMethod::Wechat,
        PaymentMethod::Wechat => PaymentMethod::Alipay,
        PaymentMethod::Alipay => PaymentMethod::Card,
        PaymentMethod::Card => PaymentMethod::Cash,
    }
}

impl App {
    pub(crate) fn consume_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("consume_qty", "1", "1", false, window, cx);
        self.ensure_input(
            "consume_part_kw",
            "搜索配件名称 / 编码 / 机型 / 品牌",
            "",
            false,
            window,
            cx,
        );
        if self.repair.consume_part_kw_sub.is_none() {
            if let Some(state) = self.inputs.get("consume_part_kw").cloned() {
                let sub = cx.subscribe(
                    &state,
                    |_this: &mut App, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    },
                );
                self.repair.consume_part_kw_sub = Some(sub);
            }
        }
        let kw = self.text("consume_part_kw", cx).trim().to_lowercase();
        let matched: Vec<(usize, PartRow)> = self
            .data
            .parts
            .iter()
            .enumerate()
            .filter(|(_, x)| {
                kw.is_empty()
                    || x.name.to_lowercase().contains(&kw)
                    || x.sku.to_lowercase().contains(&kw)
                    || x.category.to_lowercase().contains(&kw)
                    || x.compat.to_lowercase().contains(&kw)
                    || x.brand.to_lowercase().contains(&kw)
            })
            .map(|(i, x)| (i, x.clone()))
            .collect();
        let selected_idx = self.repair.consume_part;
        let charge = self.repair.consume_charge;
        let edit = self.repair.consume_edit.clone();
        let editing = edit.is_some();
        let mut list = v_flex().w_full().gap(px(2.));
        if matched.is_empty() {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("未找到匹配配件，可调整关键词或先到「配件库存」新增配件档案")
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted),
                ),
            );
        } else {
            for (idx, part) in matched {
                let selected = idx == selected_idx;
                let stock_tone = if part.qty > 0 { p.success } else { p.danger };
                let sub_line = if part.compat.trim().is_empty() {
                    format!("{} · {}", part.sku, part.category)
                } else {
                    format!("{} · {} · {}", part.sku, part.category, part.compat)
                };
                let mut row = h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .bg(if selected { p.soft } else { p.surface })
                    .border_1()
                    .border_color(if selected { p.primary } else { p.border })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.repair.consume_part = idx;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(14.)).child(
                            Label::new(if selected { "●" } else { "○" })
                                .text_size(px(TEXT_MICRO))
                                .text_color(if selected { p.primary } else { p.muted }),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                Label::new(part.name.clone())
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.text)
                                    .truncate(),
                            )
                            .child(
                                Label::new(sub_line)
                                    .text_size(px(TEXT_MICRO))
                                    .text_color(p.muted)
                                    .truncate(),
                            ),
                    )
                    .child(
                        Label::new(format!("库存 {}", part.qty))
                            .text_size(px(TEXT_MICRO))
                            .text_color(stock_tone),
                    )
                    .child(
                        Label::new(fmt_money(part.sale_price))
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text),
                    );
                if selected {
                    row = row.child(pill(&p, "已选", p.primary));
                }
                list = list.child(row);
            }
        }
        let selected_part = self.data.parts.get(selected_idx).cloned();
        let available_qty = selected_part
            .as_ref()
            .map(|x| {
                x.qty
                    + match &edit {
                        Some(e) if e.part_id == x.id => e.remaining,
                        _ => 0,
                    }
            })
            .unwrap_or(0);
        let part_info = match &selected_part {
            Some(x) => format!(
                "已选：{} · 可领用库存 {} · 售价 {}",
                x.name,
                available_qty,
                fmt_money(x.sale_price)
            ),
            None => "暂无可领用的配件，请先在「配件库存」新增配件档案".into(),
        };
        let mut body = v_flex().w_full().gap(px(10.));
        if editing {
            body = body.child(
                Label::new("正在修改已领料记录：保存后将自动冲正原领料并重算工单配件成本")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.primary),
            );
        }
        body = body
            .child(Label::new("选择配件").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("consume_part_kw")))
            .child(
                div()
                    .w_full()
                    .max_h(px(240.))
                    .overflow_scrollbar()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.border)
                    .p(px(4.))
                    .child(list),
            )
            .child(Label::new(part_info).text_size(px(TEXT_MICRO)).text_color(p.muted));
        if selected_part.is_some() && available_qty <= 0 && charge != ChargeType::SelfSupplied {
            body = body.child(
                Label::new("该配件无可用库存，无法正常领料；可切换计费类型或先补货")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.danger),
            );
        }
        body = body.child(
            h_flex()
                .w_full()
                .items_start()
                .gap(px(16.))
                .child(
                    v_flex()
                        .gap(px(6.))
                        .child(Label::new("数量").text_size(px(TEXT_AUX)).text_color(p.muted))
                        .child(div().w(px(160.)).child(self.input_el("consume_qty"))),
                )
                .child(
                    v_flex()
                        .gap(px(6.))
                        .child(Label::new("计费类型").text_size(px(TEXT_AUX)).text_color(p.muted))
                        .child(cycle_button(&p, charge.label(), cx.listener(move |this, _, _, cx| {
                            this.repair.consume_charge = match this.repair.consume_charge {
                                ChargeType::Normal => ChargeType::SelfSupplied,
                                ChargeType::SelfSupplied => ChargeType::WarrantyFree,
                                ChargeType::WarrantyFree => ChargeType::Normal,
                            };
                            cx.notify();
                        }))),
                ),
        );
        let id = self.repair.selected_repair.clone();
        let title = if editing { "修改领料" } else { "工单领料" };
        let subtitle = if editing {
            "更换配件或调整数量与计费方式"
        } else {
            "选择配件与计费方式"
        };
        let save_label = if editing { "保存修改" } else { "领料" };
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("consume-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_consume = false;
                        this.repair.consume_edit = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("consume-save")
                    .primary()
                    .label(save_label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let qty_text = this.text("consume_qty", cx).trim().to_string();
                        let qty = match qty_text.parse::<i64>() {
                            Ok(q) if q > 0 => q,
                            _ => {
                                this.toast.error("领料数量必须为大于 0 的整数");
                                cx.notify();
                                return;
                            }
                        };
                        let Some(part) = this.data.parts.get(this.repair.consume_part).cloned() else {
                            this.toast.error("暂无可领用的配件");
                            cx.notify();
                            return;
                        };
                        let charge_type = this.repair.consume_charge;
                        let edit_now = this.repair.consume_edit.clone();
                        let available = part.qty
                            + match &edit_now {
                                Some(e) if e.part_id == part.id => e.remaining,
                                _ => 0,
                            };
                        if charge_type != ChargeType::SelfSupplied && qty > available {
                            this.toast.error(format!(
                                "「{}」库存不足，当前可领用 {} 件",
                                part.name, available
                            ));
                            cx.notify();
                            return;
                        }
                        let Some(id) = id.clone() else {
                            return;
                        };
                        if let Some(auth) = this.session.auth.clone() {
                            let item = ConsumeItem {
                                part_id: part.id.clone(),
                                name: part.name.clone(),
                                qty,
                                charge_type,
                            };
                            if let Some(ed) = edit_now {
                                this.send(Task::ReplaceConsume {
                                    auth,
                                    id,
                                    usage_id: ed.usage_id,
                                    item,
                                });
                            } else {
                                this.send(Task::Consume {
                                    auth,
                                    id,
                                    items: vec![item],
                                });
                            }
                            this.repair.show_consume = false;
                            this.repair.consume_edit = None;
                            this.reload_selected_detail(window, cx);
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, title, subtitle, body, footer)
            .into_any_element()
    }

    pub(crate) fn payment_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("pay_amount", "0.00", "", false, window, cx);
        self.ensure_input("pay_mix", "第二方式金额（可选）", "", false, window, cx);
        let method = self.repair.pay_method;
        let method2 = self.repair.pay_method2;
        let id = self.repair.selected_repair.clone();
        let detail = self
            .repair.detail
            .as_ref()
            .filter(|d| id.as_ref().map_or(false, |rid| &d.id == rid))
            .cloned();
        let status = detail.as_ref().map(|d| d.status).or_else(|| {
            id.as_ref().and_then(|rid| {
                self.data.repairs
                    .iter()
                    .find(|r| &r.id == rid)
                    .map(|r| r.status)
            })
        });
        let net_paid = detail.as_ref().map(|d| d.paid.max(0)).unwrap_or(0);
        let final_fee = detail.as_ref().map(|d| d.final_fee).unwrap_or(0);
        let due = (final_fee - net_paid).max(0);
        let payable = if matches!(status, Some(RepairStatus::Ready) | Some(RepairStatus::Done))
            || final_fee > 0
        {
            final_fee
        } else {
            detail.as_ref().map(|d| d.quoted_fee).unwrap_or(0)
        };
        let deposit_allowed = matches!(
            status,
            Some(RepairStatus::Pending)
                | Some(RepairStatus::Inspect)
                | Some(RepairStatus::Quoted)
                | Some(RepairStatus::Repairing)
        );
        let can_pay = status == Some(RepairStatus::Ready) && due > 0;
        let can_refund = net_paid > 0;

        let mut body = v_flex().gap(px(12.));
        if let Some(d) = &detail {
            body = body.child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(
                        Label::new(format!(
                            "工单 {} · {} · 客户 {}",
                            d.order_no,
                            d.status.label(),
                            d.customer
                        ))
                        .text_size(px(TEXT_AUX))
                        .text_color(p.text),
                    )
                    .child(
                        Label::new(if d.status == RepairStatus::Ready {
                            format!(
                                "应收 {} · 已收净额 {} · 待收 {}",
                                fmt_money(payable),
                                fmt_money(net_paid),
                                fmt_money(due)
                            )
                        } else {
                            format!(
                                "应收 {} · 已收净额 {}",
                                fmt_money(payable),
                                fmt_money(net_paid)
                            )
                        })
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                    ),
            );
        } else {
            body = body.child(
                Label::new("请先在左侧选择工单").text_size(px(TEXT_AUX)).text_color(p.muted),
            );
        }
        body = body
            .child(Label::new(if deposit_allowed || can_pay { "本次收款 · 第一方式金额（元）" } else { "退款金额（元）" }).text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w(px(240.)).child(self.input_el("pay_amount")))
            .child(Label::new("支付方式").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(cycle_button(&p, method.label(), cx.listener(move |this, _, _, cx| {
                this.repair.pay_method = match this.repair.pay_method {
                    PaymentMethod::Cash => PaymentMethod::Wechat,
                    PaymentMethod::Wechat => PaymentMethod::Alipay,
                    PaymentMethod::Alipay => PaymentMethod::Card,
                    PaymentMethod::Card => PaymentMethod::Cash,
                };
                if this.repair.pay_method == this.repair.pay_method2 {
                    this.repair.pay_method2 = match this.repair.pay_method {
                        PaymentMethod::Cash => PaymentMethod::Wechat,
                        _ => PaymentMethod::Cash,
                    };
                }
                cx.notify();
            })));
        if deposit_allowed || can_pay {
            body = body
                .child(
                    Label::new(format!(
                        "组合支付 · 第二方式（{}，留空则不分拆）",
                        method2.label()
                    ))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
                )
                .child(
                    h_flex().w_full().gap(px(8.)).items_center()
                        .child(div().w(px(240.)).child(self.input_el("pay_mix")))
                        .child(cycle_button(&p, method2.label(), cx.listener(move |this, _, _, cx| {
                            this.repair.pay_method2 = next_method(this.repair.pay_method2);
                            if this.repair.pay_method2 == this.repair.pay_method {
                                this.repair.pay_method2 = next_method(this.repair.pay_method2);
                            }
                            cx.notify();
                        }))),
                );
        }
        if id.is_some() && !deposit_allowed && !can_pay && !can_refund {
            body = body.child(
                Label::new("当前工单状态无需收款或退款")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("pay-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_payment = false;
                        cx.notify();
                    })),
            );
        let mut footer = footer;
        if let Some(id) = id {
            if deposit_allowed {
                let rid_deposit = id.clone();
                footer = footer.child(
                    Button::new("add-deposit")
                        .secondary()
                        .label("收定金")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let Some(amount) = parse_money_cents(&this.text("pay_amount", cx)) else {
                                this.toast.error("金额格式不正确");
                                cx.notify();
                                return;
                            };
                            if amount <= 0 {
                                this.toast.error("金额必须大于 0");
                                cx.notify();
                                return;
                            }
                            let method = this.repair.pay_method;
                            let method2 = this.repair.pay_method2;
                            let mix_text = this.text("pay_mix", cx);
                            let mix = if mix_text.trim().is_empty() { 0 } else {
                                match parse_money_cents(&mix_text) {
                                    Some(v) if v >= 0 => v,
                                    _ => { this.toast.error("第二方式金额格式不正确"); cx.notify(); return; }
                                }
                            };
                            if mix > 0 && method2 == method {
                                this.toast.error("组合支付需选择两种不同的支付方式");
                                cx.notify();
                                return;
                            }
                            let rid = rid_deposit.clone();
                            if mix > 0 {
                                this.with_auth(|a| Task::AddDepositMixed { auth: a.clone(), id: rid, payments: vec![(method, amount), (method2, mix)] });
                            } else {
                                this.with_auth(|a| Task::AddDeposit { auth: a.clone(), id: rid, amount, method });
                            }
                            this.repair.show_payment = false;
                            this.reload_selected_detail(window, cx);
                            cx.notify();
                        })),
                );
            }
            if can_refund {
                let rid_refund = id.clone();
                footer = footer.child(
                    Button::new("refund-pay")
                        .secondary()
                        .label("退款")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let Some(amount) = parse_money_cents(&this.text("pay_amount", cx)) else {
                                this.toast.error("金额格式不正确");
                                cx.notify();
                                return;
                            };
                            if amount <= 0 {
                                this.toast.error("金额必须大于 0");
                                cx.notify();
                                return;
                            }
                            let method = this.repair.pay_method;
                            let rid = rid_refund.clone();
                            this.with_auth(|a| Task::Refund { auth: a.clone(), id: rid, amount, method });
                            this.repair.show_payment = false;
                            this.reload_selected_detail(window, cx);
                            cx.notify();
                        })),
                );
            }
            if can_pay {
                let rid_pay = id.clone();
                footer = footer.child(
                    Button::new("do-pay")
                        .primary()
                        .label("收款")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let Some(amount) = parse_money_cents(&this.text("pay_amount", cx)) else {
                                this.toast.error("金额格式不正确");
                                cx.notify();
                                return;
                            };
                            if amount <= 0 {
                                this.toast.error("金额必须大于 0");
                                cx.notify();
                                return;
                            }
                            let method = this.repair.pay_method;
                            let method2 = this.repair.pay_method2;
                            let mix_text = this.text("pay_mix", cx);
                            let mix = if mix_text.trim().is_empty() { 0 } else {
                                match parse_money_cents(&mix_text) {
                                    Some(v) if v >= 0 => v,
                                    _ => { this.toast.error("第二方式金额格式不正确"); cx.notify(); return; }
                                }
                            };
                            if mix > 0 && method2 == method {
                                this.toast.error("组合支付需选择两种不同的支付方式");
                                cx.notify();
                                return;
                            }
                            if mix > due {
                                this.toast.error("组合支付合计不能高于待收金额");
                                cx.notify();
                                return;
                            }
                            if amount > due {
                                this.toast.error("收款金额不能高于待收金额");
                                cx.notify();
                                return;
                            }
                            let rid = rid_pay.clone();
                            if mix > 0 {
                                this.with_auth(|a| Task::PayMixed { auth: a.clone(), id: rid, payments: vec![(method, amount), (method2, mix)] });
                            } else {
                                this.with_auth(|a| Task::Pay { auth: a.clone(), id: rid, amount, method });
                            }
                            this.repair.show_payment = false;
                            this.reload_selected_detail(window, cx);
                            cx.notify();
                        })),
                );
            }
        }
        self.modal_frame(cx, "收款 / 退款", "登记收退款金额与方式", body, footer)
            .into_any_element()
    }
}
