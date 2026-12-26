use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    pub(crate) fn moves_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(div().flex_1().child(self.input_el("move_kw")))
                .child(
                Button::new("move-search")
                    .secondary()
                        .label("搜索")
                        .on_click(cx.listener(|this, _, _, cx| {
                            let kw = this.text("move_kw", cx);
                            this.with_auth(|a| Task::ListMoves {
                                auth: a.clone(),
                                part_id: None,
                                keyword: kw,
                            });
                            cx.notify();
                        })),
                ),
        );
        body = body.child(table_header(
            &p,
            &["时间", "配件", "类型", "数量", "金额", "来源/备注", "操作"],
            &[82., 0., 84., 44., 76., 0., 54.],
        ));
        for m in self.data.moves.clone() {
            let mid = m.id.clone();
            let can_reverse = m.move_type != "REVERSE" && m.reversal_of.is_empty();
            let cells = vec![
                text_cell(&p, m.created_at.chars().take(16).collect(), 82., p.muted),
                text_cell(&p, format!("{} {}", m.sku, m.part_name), 0., p.text),
                text_cell(&p, move_type_label(&m.move_type).to_string(), 84., p.muted),
                text_cell(&p, m.qty.to_string(), 44., if m.qty < 0 { p.danger } else { p.success }),
                text_cell(&p, fmt_money(m.amount), 76., p.text),
                text_cell(&p, if m.note.is_empty() { m.ref_type.clone() } else { m.note.clone() }, 0., p.muted),
                if can_reverse {
                    div().w(px(54.)).flex_shrink_0().child(
                        Button::new(format!("rev-move-{}", m.id))
                            .ghost()
                            .small()
                            .label("冲销")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let mid = mid.clone();
                                this.with_auth(|a| Task::ReverseMove {
                                    auth: a.clone(),
                                    move_id: mid,
                                    reason: "手工冲销".into(),
                                });
                                cx.notify();
                            })),
                    )
                    .into_any_element()
                } else if !m.reversal_of.is_empty() {
                    text_cell(&p, "冲销单".into(), 54., p.warning)
                } else {
                    text_cell(&p, "—".into(), 54., p.muted)
                },
            ];
            body = body.child(table_row(&p, cells, false));
        }
        if self.data.moves.is_empty() {
            body = body.child(placeholder(&p, "暂无库存流水"));
        }
        let footer = h_flex().w_full().justify_end().gap(px(8.)).child(
            Button::new("moves-close")
                .primary()
                .label("关闭")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.inventory.show_moves = false;
                    cx.notify();
                })),
        );
        self.modal_frame(cx, "库存流水", "库存变动明细 · 不可修改，仅可生成反向流水冲销", body, footer)
            .into_any_element()
    }

    pub(crate) fn adjust_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let parts = self.data.parts.clone();
        if self.inventory.adjust_part >= parts.len() && !parts.is_empty() {
            self.inventory.adjust_part = 0;
        }
        let current = parts
            .get(self.inventory.adjust_part)
            .map(|x| format!("{} · {}（库存 {}）", x.sku, x.name, x.qty))
            .unwrap_or_else(|| "请选择配件".into());
        let len = parts.len();
        let mut body = v_flex().w_full().gap(px(10.));
        body = body
            .child(Label::new("配件").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(cycle_button(&p, current, cx.listener(move |this, _, _, cx| {
                if len > 0 {
                    this.inventory.adjust_part = (this.inventory.adjust_part + 1) % len;
                }
                cx.notify();
            })))
            .child(Label::new("库存调整（正数入库，负数出库）").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(self.input_el("stock_delta"))
            .child(Label::new("报废数量").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(self.input_el("scrap_qty"))
            .child(Label::new("原因").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(self.input_el("stock_reason"));
        let part_scrap = parts.get(self.inventory.adjust_part).cloned();
        let part_adjust = parts.get(self.inventory.adjust_part).cloned();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("adjust-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_adjust = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("scrap-save")
                    .danger()
                    .label("确认报废")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(part) = part_scrap.clone() else {
                            this.toast.error("请先选择配件");
                            cx.notify();
                            return;
                        };
                        let qty: i64 = this.text("scrap_qty", cx).parse().unwrap_or(0);
                        let reason = this.text("stock_reason", cx);
                        if qty <= 0 {
                            this.toast.error("报废数量必须大于 0");
                        } else if reason.trim().is_empty() {
                            this.toast.error("请填写报废原因");
                        } else {
                            this.with_auth(|a| Task::ScrapStock {
                                auth: a.clone(),
                                part_id: part.id.clone(),
                                qty,
                                reason,
                            });
                            this.inventory.show_adjust = false;
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("adjust-save")
                    .primary()
                    .label("保存调整")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(part) = part_adjust.clone() else {
                            this.toast.error("请先选择配件");
                            cx.notify();
                            return;
                        };
                        let delta: i64 = this.text("stock_delta", cx).parse().unwrap_or(0);
                        let reason = this.text("stock_reason", cx);
                        if delta == 0 {
                            this.toast.error("调整增量不能为 0");
                        } else if reason.trim().is_empty() {
                            this.toast.error("请填写调整原因");
                        } else {
                            this.with_auth(|a| Task::AdjustStock {
                                auth: a.clone(),
                                part_id: part.id.clone(),
                                delta,
                                reason,
                            });
                            this.inventory.show_adjust = false;
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "库存调整 / 报废", "手工调整将生成 ADJUST 流水，报废生成 OUT_SCRAP 流水", body, footer)
            .into_any_element()
    }

    pub(crate) fn stocktake_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let items = self.inventory.stocktake_items.clone();
        for it in &items {
            let key = format!("stk_{}", it.part_id);
            self.ensure_input(&key, "实盘数", &it.actual_qty.to_string(), false, window, cx);
        }
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(table_header(
            &p,
            &["SKU", "配件", "建单快照", "当前库存", "实盘数量"],
            &[80., 0., 62., 62., 110.],
        ));
        for it in &items {
            let key = format!("stk_{}", it.part_id);
            let cells = vec![
                text_cell(&p, it.sku.clone(), 80., p.primary),
                text_cell(&p, it.name.clone(), 0., p.text),
                text_cell(&p, it.system_qty.to_string(), 62., p.muted),
                text_cell(&p, it.current_qty.to_string(), 62., p.warning),
                div().w(px(110.)).flex_shrink_0().child(self.input_el(&key)).into_any_element(),
            ];
            body = body.child(table_row(&p, cells, false));
        }
        if items.is_empty() {
            body = body.child(placeholder(&p, "暂无盘点明细"));
        }
        let sid = self.inventory.stocktake_id.clone();
        let sid_cancel = sid.clone();
        let items2 = items.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("stk-cancel")
                    .danger()
                    .label("作废盘点单")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(sid) = sid_cancel.clone() else { return };
                        this.with_auth(|a| Task::CancelStocktake {
                            auth: a.clone(),
                            stocktake_id: sid,
                        });
                        this.inventory.show_stocktake = false;
                        this.inventory.stocktake_items.clear();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("stk-save")
                    .primary()
                    .label("确认盘点并调整库存")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(sid) = sid.clone() else { return };
                        let actuals: Vec<(String, i64)> = items2
                            .iter()
                            .map(|it| {
                                let v = this
                                    .text(&format!("stk_{}", it.part_id), cx)
                                    .parse::<i64>()
                                    .unwrap_or(it.actual_qty);
                                (it.part_id.clone(), v)
                            })
                            .collect();
                        this.with_auth(|a| Task::ConfirmStocktake {
                            auth: a.clone(),
                            stocktake_id: sid,
                            actuals,
                        });
                        this.inventory.show_stocktake = false;
                        this.inventory.stocktake_items.clear();
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "库存盘点", "确认时按当前实时库存重算差异并生成 ADJUST 流水", body, footer)
            .into_any_element()
    }

    pub(crate) fn open_purchase_pay(
        &mut self,
        order_id: String,
        unpaid: Cents,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input("po_pay_amount", "本次付款金额（元）", "", false, window, cx);
        self.ensure_input("po_pay_note", "付款备注（选填）", "", false, window, cx);
        self.set_text("po_pay_amount", &format!("{:.2}", unpaid as f64 / 100.0), window, cx);
        self.set_text("po_pay_note", "", window, cx);
        self.purchase.purchase_pay_id = order_id;
        self.purchase.purchase_pay_method = PaymentMethod::Cash;
        self.purchase.show_purchase_pay = true;
        cx.notify();
    }

    pub(crate) fn purchase_pay_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("po_pay_amount", "本次付款金额（元）", "", false, window, cx);
        self.ensure_input("po_pay_note", "付款备注（选填）", "", false, window, cx);
        let id = self.purchase.purchase_pay_id.clone();
        let Some(order) = self.data.purchases.iter().find(|x| x.id == id).cloned() else {
            return div().into_any_element();
        };
        let method = self.purchase.purchase_pay_method;
        let body = v_flex().w_full().gap(px(10.))
            .child(
                Label::new(format!("采购单 {} · {}", order.order_no, order.supplier))
                    .text_size(px(TEXT_BODY)).text_color(p.text),
            )
            .child(
                Label::new(format!(
                    "应付 {} · 已付 {} · 未付 {}",
                    fmt_money(order.total),
                    fmt_money(order.paid_amount),
                    fmt_money(order.unpaid_amount)
                ))
                .text_size(px(TEXT_AUX)).text_color(p.muted),
            )
            .child(Label::new("本次付款金额（元）").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w(px(260.)).child(self.input_el("po_pay_amount")))
            .child(Label::new("付款方式").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(
                Button::new("po-pay-method")
                    .secondary()
                    .label(method.label())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.purchase.purchase_pay_method = match this.purchase.purchase_pay_method {
                            PaymentMethod::Cash => PaymentMethod::Wechat,
                            PaymentMethod::Wechat => PaymentMethod::Alipay,
                            PaymentMethod::Alipay => PaymentMethod::Card,
                            PaymentMethod::Card => PaymentMethod::Cash,
                        };
                        cx.notify();
                    })),
            )
            .child(Label::new("付款备注（选填）").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("po_pay_note")));
        let order_id = order.id.clone();
        let unpaid = order.unpaid_amount;
        let footer = h_flex().w_full().justify_end().gap(px(8.))
            .child(
                Button::new("po-pay-cancel").secondary().label("取消").on_click(cx.listener(|this, _, _, cx| {
                    this.purchase.show_purchase_pay = false;
                    cx.notify();
                })),
            )
            .child(
                Button::new("po-pay-confirm").primary().label("确认付款").on_click(cx.listener(move |this, _, window, cx| {
                    let Some(amount) = parse_money_cents(&this.text("po_pay_amount", cx)) else {
                        this.toast.error("付款金额格式不正确");
                        cx.notify();
                        return;
                    };
                    if amount <= 0 {
                        this.toast.error("付款金额必须大于 0");
                        cx.notify();
                        return;
                    }
                    if unpaid > 0 && amount > unpaid {
                        this.toast.error(format!("付款金额不能超过未付金额 {}", fmt_money(unpaid)));
                        cx.notify();
                        return;
                    }
                    let method = this.purchase.purchase_pay_method;
                    let note = this.text("po_pay_note", cx);
                    let oid = order_id.clone();
                    this.with_auth(|a| Task::PayPurchase { auth: a.clone(), order_id: oid, amount, method, note });
                    this.purchase.show_purchase_pay = false;
                    this.set_text("po_pay_amount", "", window, cx);
                    this.set_text("po_pay_note", "", window, cx);
                    cx.notify();
                })),
            );
        self.modal_frame(cx, "登记采购付款", "按采购单记录付款流水，已入库/部分到货订单可付款", body, footer)
            .into_any_element()
    }

    pub(crate) fn purchase_detail_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(d) = self.purchase.purchase_detail.clone() else {
            return div().into_any_element();
        };
        for it in &d.items {
            let remain = (it.qty - it.received_qty).max(0);
            let kr = format!("recv_{}", it.part_id);
            let kt = format!("ret_{}", it.part_id);
            self.ensure_input(&kr, "本次入库", &remain.to_string(), false, window, cx);
            self.ensure_input(&kt, "本次退货", "0", false, window, cx);
        }
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(Label::new(format!("单号 {}", d.order_no)).text_size(px(TEXT_BODY)).text_color(p.primary))
                .child(pill(&p, purchase_status_label(&d.status), p.text_tone(&d.status)))
                .child(Label::new(format!("供应商 {}", d.supplier)).text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(Label::new(format!("实收金额 {}", fmt_money(d.total))).text_size(px(TEXT_AUX)).text_color(p.text)),
        );
        body = body.child(table_header(
            &p,
            &["SKU", "配件", "采购", "已入库", "已退", "单价", "本次入库", "本次退货"],
            &[74., 0., 42., 48., 38., 66., 82., 82.],
        ));
        for it in &d.items {
            let kr = format!("recv_{}", it.part_id);
            let kt = format!("ret_{}", it.part_id);
            let cells = vec![
                text_cell(&p, it.sku.clone(), 74., p.primary),
                text_cell(&p, it.name.clone(), 0., p.text),
                text_cell(&p, it.qty.to_string(), 42., p.muted),
                text_cell(&p, it.received_qty.to_string(), 48., p.success),
                text_cell(&p, it.returned_qty.to_string(), 38., p.warning),
                text_cell(&p, fmt_money(it.unit_cost), 66., p.text),
                div().w(px(82.)).flex_shrink_0().child(self.input_el(&kr)).into_any_element(),
                div().w(px(82.)).flex_shrink_0().child(self.input_el(&kt)).into_any_element(),
            ];
            body = body.child(table_row(&p, cells, false));
        }
        if d.items.is_empty() {
            body = body.child(placeholder(&p, "暂无采购明细"));
        }
        let po_id = d.id.clone();
        let items = d.items.clone();
        let status = d.status.clone();
        let (paid_amount, unpaid_amount) = self
            .data
            .purchases
            .iter()
            .find(|x| x.id == d.id)
            .map(|x| (x.paid_amount, x.unpaid_amount))
            .unwrap_or((0, 0));
        let can_collect = self.session.auth.as_ref().map_or(false, |a| a.can(Permission::Collect));
        if status == "received" || status == "partial" {
            body = body.child(
                h_flex()
                    .w_full()
                    .gap(px(12.))
                    .items_center()
                    .child(Label::new(format!("应付 {}", fmt_money(d.total))).text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(Label::new(format!("已付 {}", fmt_money(paid_amount))).text_size(px(TEXT_AUX)).text_color(p.success))
                    .child(
                        Label::new(if unpaid_amount > 0 {
                            format!("未付 {}", fmt_money(unpaid_amount))
                        } else {
                            "已付清".to_string()
                        })
                        .text_size(px(TEXT_AUX))
                        .text_color(if unpaid_amount > 0 { p.warning } else { p.success }),
                    ),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("po-close")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.purchase.show_purchase_detail = false;
                        cx.notify();
                    })),
            );
        let mut footer = footer;
        if (status == "received" || status == "partial") && unpaid_amount > 0 && can_collect {
            let pay_id = po_id.clone();
            footer = footer.child(
                Button::new("po-pay")
                    .secondary()
                    .label("登记付款")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = pay_id.clone();
                        this.open_purchase_pay(id, unpaid_amount, window, cx);
                    })),
            );
        }
        if status == "draft" {
            let id_c = po_id.clone();
            footer = footer.child(
                    Button::new("po-cancel-order")
                        .danger()
                    .label("取消采购单")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id_c.clone();
                        this.with_auth(|a| Task::CancelPurchase { auth: a.clone(), id });
                        this.purchase.show_purchase_detail = false;
                        cx.notify();
                    })),
            );
        }
        let items_ret = items.clone();
        let id_ret = po_id.clone();
        footer = footer.child(
                    Button::new("po-return")
                .danger()
                .label("确认退货")
                .on_click(cx.listener(move |this, _, _, cx| {
                    let lines: Vec<ReceiveLine> = items_ret
                        .iter()
                        .filter_map(|it| {
                            let qty = this.text(&format!("ret_{}", it.part_id), cx).parse::<i64>().unwrap_or(0);
                            if qty > 0 {
                                Some(ReceiveLine {
                                    part_id: it.part_id.clone(),
                                    qty,
                                    unit_cost: it.unit_cost,
                                })
                            } else {
                                None
                            }
                        })
                        .collect();
                    if lines.is_empty() {
                        this.toast.error("请填写本次退货数量");
                    } else {
                        let id = id_ret.clone();
                        this.with_auth(|a| Task::ReturnPurchase { auth: a.clone(), id, lines });
                        this.purchase.show_purchase_detail = false;
                    }
                    cx.notify();
                })),
        );
        let items_recv = items;
        let id_recv = po_id;
        if status == "draft" || status == "partial" {
            footer = footer.child(
                Button::new("po-receive")
                    .primary()
                    .label("确认入库")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let lines: Vec<ReceiveLine> = items_recv
                            .iter()
                            .filter_map(|it| {
                                let qty = this.text(&format!("recv_{}", it.part_id), cx).parse::<i64>().unwrap_or(0);
                                if qty > 0 {
                                    Some(ReceiveLine {
                                        part_id: it.part_id.clone(),
                                        qty,
                                        unit_cost: it.unit_cost,
                                    })
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if lines.is_empty() {
                            this.toast.error("请填写本次入库数量");
                        } else {
                            let id = id_recv.clone();
                            this.with_auth(|a| Task::ReceivePurchase { auth: a.clone(), id, lines });
                            this.purchase.show_purchase_detail = false;
                        }
                        cx.notify();
                    })),
            );
        }
        self.modal_frame(
            cx,
            &format!("采购单 {}", d.order_no),
            "分批到货按实收入库并更新移动加权成本；退货按原采购单价出库",
            body,
            footer,
        )
        .into_any_element()
    }

    pub(crate) fn sale_detail_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(d) = self.sale.sale_detail.clone() else {
            return div().into_any_element();
        };
        for it in &d.items {
            let key = format!("sret_{}", it.id);
            self.ensure_input(&key, "退货数", "0", false, window, cx);
        }
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(Label::new(format!("单号 {}", d.order_no)).text_size(px(TEXT_BODY)).text_color(p.primary))
                .child(pill(&p, sale_status_label(&d.status), p.text_tone(&d.status)))
                .child(Label::new(format!("客户 {}", if d.customer.is_empty() { "散客" } else { &d.customer })).text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(
                    Label::new(format!("应收 {} 优惠 {} 已收 {}", fmt_money(d.total), fmt_money(d.discount), fmt_money(d.paid)))
                        .text_size(px(TEXT_AUX))
                        .text_color(p.text),
                ),
        );
        body = body.child(table_header(
            &p,
            &["配件", "数量", "已退", "单价", "小计", "本次退货"],
            &[0., 42., 42., 76., 76., 80.],
        ));
        for it in &d.items {
            let key = format!("sret_{}", it.id);
            let cells = vec![
                text_cell(&p, it.name.clone(), 0., p.text),
                text_cell(&p, it.qty.to_string(), 42., p.muted),
                text_cell(&p, it.returned_qty.to_string(), 42., p.warning),
                text_cell(&p, fmt_money(it.unit_price), 76., p.text),
                text_cell(&p, fmt_money(it.unit_price * it.qty), 76., p.text),
                div().w(px(80.)).flex_shrink_0().child(self.input_el(&key)).into_any_element(),
            ];
            body = body.child(table_row(&p, cells, false));
        }
        if !d.payments.is_empty() {
            body = body.child(Label::new("收退款流水").text_size(px(TEXT_MICRO)).text_color(p.muted));
            for pay in &d.payments {
                body = body.child(
                    Label::new(format!("{} {} {} {}", pay.kind, pay.method, fmt_money(pay.amount), pay.note))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                );
            }
        }
        let method = self.repair.pay_method;
        if d.status == "credit" {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(Label::new("收付款方式").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(cycle_button(&p, method.label().to_string(), cx.listener(move |this, _, _, cx| {
                        this.repair.pay_method = match this.repair.pay_method {
                            PaymentMethod::Cash => PaymentMethod::Wechat,
                            PaymentMethod::Wechat => PaymentMethod::Alipay,
                            PaymentMethod::Alipay => PaymentMethod::Card,
                            PaymentMethod::Card => PaymentMethod::Cash,
                        };
                        cx.notify();
                    }))),
            );
        } else if d.paid > 0 {
            body = body.child(
                Label::new("退货时按原支付方式自动原路退款，无需选择退款方式。")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        }
        let sid = d.id.clone();
        let items = d.items.clone();
        let status = d.status.clone();
        let paid = d.paid;
        let mut footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child({
                let id = sid.clone();
                Button::new("sale-print-receipt")
                    .secondary()
                    .label("打印小票")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        this.with_auth(|a| Task::PrintDocument {
                            auth: a.clone(),
                            document: PrintDocument::SaleReceipt(id),
                        });
                        cx.notify();
                    }))
            })
            .child(
                Button::new("sale-close")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sale.show_sale_detail = false;
                        cx.notify();
                    })),
            );
        if status == "credit" {
            let id_pay = sid.clone();
            footer = footer.child(
                    Button::new("sale-repay")
                        .primary()
                    .label("赊账还款")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let amount = parse_money_cents(&this.text("sale_repay", cx)).unwrap_or(0);
                        if amount <= 0 {
                            this.toast.error("请输入还款金额");
                        } else {
                            let id = id_pay.clone();
                            let method = this.repair.pay_method;
                            this.with_auth(|a| Task::RepayCredit { auth: a.clone(), id, amount, method });
                            this.set_text("sale_repay", "0.00", window, cx);
                            this.sale.show_sale_detail = false;
                        }
                        cx.notify();
                    })),
            );
            if paid == 0 {
                let id_void = sid.clone();
                footer = footer.child(
                        Button::new("sale-void")
                            .danger()
                        .label("作废订单")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let id = id_void.clone();
                            this.with_auth(|a| Task::VoidSale { auth: a.clone(), id });
                            this.sale.show_sale_detail = false;
                            cx.notify();
                        })),
                );
            }
        }
        if !matches!(status.as_str(), "void" | "returned") {
            let items_ret = items;
            let id_ret = sid;
            footer = footer.child(
                Button::new("sale-return")
                    .primary()
                    .label("确认退货")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let lines: Vec<(String, i64)> = items_ret
                            .iter()
                            .filter_map(|it| {
                                let qty = this.text(&format!("sret_{}", it.id), cx).parse::<i64>().unwrap_or(0);
                                if qty > 0 {
                                    Some((it.id.clone(), qty))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if lines.is_empty() {
                            this.toast.error("请填写本次退货数量");
                        } else {
                            let id = id_ret.clone();
                            this.with_auth(|a| Task::ReturnSaleAuto { auth: a.clone(), id, lines });
                            this.sale.show_sale_detail = false;
                        }
                        cx.notify();
                    })),
            );
        }
        if status == "credit" {
            body = body.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(Label::new("还款金额（元）").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(div().w(px(140.)).child(self.input_el("sale_repay"))),
            );
        }
        self.modal_frame(
            cx,
            &format!("零售单 {}", d.order_no),
            "支持赊账还款、部分/整单退货与未付款错误单作废",
            body,
            footer,
        )
        .into_any_element()
    }

    pub(crate) fn return_parts_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(detail) = self
            .repair.detail
            .clone()
            .filter(|d| self.repair.selected_repair.as_ref().map_or(false, |rid| &d.id == rid))
        else {
            return div().into_any_element();
        };
        let rows: Vec<(String, String, i64, Cents, ChargeType)> = detail
            .usages
            .iter()
            .enumerate()
            .filter_map(|(i, (name, qty, cost, ct))| {
                detail
                    .usage_ids
                    .get(i)
                    .map(|uid| (uid.clone(), name.clone(), *qty, *cost, *ct))
            })
            .filter(|(_, _, _, _, ct)| *ct != ChargeType::SelfSupplied)
            .collect();
        for (uid, _, _, _, _) in &rows {
            let key = format!("retqty_{}", uid);
            self.ensure_input(&key, "退料数量", "0", false, window, cx);
        }
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(table_header(
            &p,
            &["配件", "领用数", "成本", "类型", "本次退料"],
            &[0., 60., 84., 70., 96.],
        ));
        for (uid, name, qty, cost, ct) in &rows {
            let key = format!("retqty_{}", uid);
            let cells = vec![
                text_cell(&p, name.clone(), 0., p.text),
                text_cell(&p, qty.to_string(), 60., p.muted),
                text_cell(&p, fmt_money(*cost), 84., p.muted),
                text_cell(&p, ct.label().to_string(), 70., p.muted),
                div().w(px(96.)).flex_shrink_0().child(self.input_el(&key)).into_any_element(),
            ];
            body = body.child(table_row(&p, cells, false));
        }
        if rows.is_empty() {
            body = body.child(placeholder(&p, "暂无可退料记录"));
        }
        let order_id = detail.id.clone();
        let ids: Vec<(String, ChargeType)> = rows
            .iter()
            .map(|(uid, _, _, _, ct)| (uid.clone(), *ct))
            .collect();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("retparts-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_return_parts = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("retparts-save")
                    .primary()
                    .label("确认退料")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut items: Vec<ReturnItem> = Vec::new();
                        let mut error: Option<String> = None;
                        for (uid, ct) in &ids {
                            if *ct == ChargeType::SelfSupplied {
                                continue;
                            }
                            let text = this.text(&format!("retqty_{}", uid), cx).trim().to_string();
                            if text.is_empty() {
                                continue;
                            }
                            match text.parse::<i64>() {
                                Ok(q) if q > 0 => items.push(ReturnItem {
                                    usage_id: uid.clone(),
                                    qty: q,
                                }),
                                Ok(0) => {}
                                _ => {
                                    error = Some("退料数量必须为大于 0 的整数".into());
                                    break;
                                }
                            }
                        }
                        if let Some(msg) = error {
                            this.toast.error(msg);
                            cx.notify();
                            return;
                        }
                        if items.is_empty() {
                            this.toast.error("请填写本次退料数量");
                        } else {
                            let id = order_id.clone();
                            this.with_auth(|a| Task::ReturnParts { auth: a.clone(), id, items });
                            this.inventory.show_return_parts = false;
                            this.reload_selected_detail(window, cx);
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "工单退料", "按原领料成本回库并冲减工单配件成本", body, footer)
            .into_any_element()
    }
}
