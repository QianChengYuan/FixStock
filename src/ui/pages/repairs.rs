use crate::domain::Role as AppRole;
use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- repairs ------------------------------------------------------------

    pub(crate) fn reset_repair_form(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        self.repair.repair_step = 0;
        self.repair.repair_form_model_idx = 0;
        self.repair.repair_customer_type = "个人".into();
        self.repair.repair_channel = "到店".into();
        for (key, placeholder, default, masked) in [
            ("rep_customer", "请输入客户姓名", "", false),
            ("rep_phone", "手机号 / 座机", "", false),
            ("rep_imei", "请输入 IMEI", "", false),
            ("rep_fault", "请描述故障现象与客户诉求", "", false),
        ] {
            self.ensure_input(key, placeholder, default, masked, window, cx);
            self.set_text(key, default, window, cx);
        }
    }

    pub(crate) fn open_new_repair(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        self.reset_repair_form(window, cx);
        self.send(Task::ListDictionaries);
        self.repair.show_repair_customer_picker = false;
        self.repair.show_repair_device_picker = false;
        self.repair.show_repair = true;
        cx.notify();
    }

    pub(crate) fn find_model_idx(&self, display: &str) -> Option<usize> {
        let target = display.trim().to_lowercase();
        if target.is_empty() {
            return None;
        }
        self.data.models.iter().position(|m| {
            let full = format!("{} {}", m.brand.trim(), m.name.trim());
            let full = full.trim().to_lowercase();
            full == target
                || m.name.trim().to_lowercase() == target
                || m.id.trim().to_lowercase() == target
        })
    }

    /// 根据当前详情同步“完工应收”预填值：已完工用最终应收，否则用报价合计
    pub(crate) fn sync_repair_fee(&self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        let fee = self
            .repair.detail
            .as_ref()
            .map(|d| {
                if matches!(d.status, RepairStatus::Ready | RepairStatus::Done) || d.final_fee > 0 {
                    d.final_fee
                } else {
                    d.quoted_fee
                }
            })
            .unwrap_or(0);
        self.set_text("repair_fee", &format!("{:.2}", fee as f64 / 100.0), window, cx);
    }

    pub(crate) fn reload_selected_detail(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        let Some(id) = self.repair.selected_repair.clone() else {
            return;
        };
        self.with_auth(|a| Task::RepairDetail {
            auth: a.clone(),
            id,
        });
        let _ = (window, cx);
    }

    pub(crate) fn open_quote_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        let id = self.repair.selected_repair.clone();
        // 打开报价弹窗时先从数据库重新拉取工单详情，确保读取到已保存的报价明细
        if let Some(rid) = id.clone() {
            self.with_auth(|a| Task::RepairDetail {
                auth: a.clone(),
                id: rid,
            });
        }
        let existing: Vec<(String, i64, Cents, Option<String>, bool, Cents)> = self
            .repair.detail
            .as_ref()
            .filter(|d| id.as_ref().map_or(false, |rid| &d.id == rid))
            .map(|d| d.quote.clone())
            .unwrap_or_default();
        self.repair.show_quote_part_picker = false;
        self.repair.show_quote_project_picker = false;
        self.repair.show_quote_labor = false;
        self.repair.quote_rows.clear();
        self.inputs.retain(|k, _| !k.starts_with("quote_"));
        if existing.is_empty() {
            self.repair.quote_rows.push(QuoteRow {
                qty: 1,
                part_id: None,
                is_labor: false,
            });
            self.ensure_input("quote_name_0", "项目 / 工时", "", false, window, cx);
            self.ensure_input("quote_price_0", "0.00", "0", false, window, cx);
            self.ensure_input("quote_disc_0", "0.00", "0", false, window, cx);
            self.set_text("quote_name_0", "", window, cx);
            self.set_text("quote_price_0", "", window, cx);
            self.set_text("quote_disc_0", "0", window, cx);
        } else {
            for (i, (name, qty, unit_price, part_id, is_labor, discount)) in existing.iter().enumerate() {
                self.repair.quote_rows.push(QuoteRow {
                    qty: *qty,
                    part_id: part_id.clone(),
                    is_labor: *is_labor,
                });
                let name_key = format!("quote_name_{i}");
                let price_key = format!("quote_price_{i}");
                let disc_key = format!("quote_disc_{i}");
                self.ensure_input(&name_key, "项目 / 工时", "", false, window, cx);
                self.ensure_input(&price_key, "0.00", "0", false, window, cx);
                self.ensure_input(&disc_key, "0.00", "0", false, window, cx);
                self.set_text(&name_key, name, window, cx);
                self.set_text(
                    &price_key,
                    &format!("{:.2}", *unit_price as f64 / 100.0),
                    window,
                    cx,
                );
                if *discount > 0 {
                    self.set_text(&disc_key, &format!("{:.2}", *discount as f64 / 100.0), window, cx);
                } else {
                    self.set_text(&disc_key, "0", window, cx);
                }
            }
        }
        let warranty_free = self
            .repair
            .detail
            .as_ref()
            .filter(|d| id.as_ref().map_or(false, |rid| &d.id == rid))
            .map(|d| d.warranty_free)
            .unwrap_or(false);
        self.ensure_input("quote_order_discount", "0.00", "0", false, window, cx);
        self.set_text("quote_order_discount", "0", window, cx);
        self.repair.quote_discount_sub = None;
        if let Some(state) = self.inputs.get("quote_order_discount").cloned() {
            let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.repair.quote_discount_sub = Some(sub);
        }
        let _ = warranty_free;
        self.repair.show_quote = true;
        cx.notify();
    }

    fn prepare_consume_inputs(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        self.ensure_input("consume_qty", "1", "1", false, window, cx);
        self.ensure_input(
            "consume_part_kw",
            "搜索配件名称 / 编码 / 机型 / 品牌",
            "",
            false,
            window,
            cx,
        );
        self.set_text("consume_part_kw", "", window, cx);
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

    pub(crate) fn open_consume_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        self.prepare_consume_inputs(window, cx);
        self.set_text("consume_qty", "1", window, cx);
        self.repair.consume_part = self
            .data.parts
            .iter()
            .position(|p| p.qty > 0)
            .unwrap_or(0);
        self.repair.consume_charge = ChargeType::Normal;
        self.repair.consume_edit = None;
        self.repair.show_consume = true;
        cx.notify();
    }

    pub(crate) fn open_consume_edit_dialog(
        &mut self,
        usage_id: &str,
        part_id: &str,
        part_name: &str,
        remaining: i64,
        charge: ChargeType,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.prepare_consume_inputs(window, cx);
        self.set_text("consume_qty", &remaining.to_string(), window, cx);
        self.repair.consume_part = self
            .data.parts
            .iter()
            .position(|p| !part_id.is_empty() && p.id == part_id)
            .or_else(|| self.data.parts.iter().position(|p| p.name == part_name))
            .or_else(|| self.data.parts.iter().position(|p| p.qty > 0))
            .unwrap_or(0);
        self.repair.consume_charge = charge;
        self.repair.consume_edit = Some(ConsumeEdit {
            usage_id: usage_id.to_string(),
            part_id: part_id.to_string(),
            remaining,
        });
        self.repair.show_consume = true;
        cx.notify();
    }

    pub(crate) fn open_repair_payment(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
        prefill: &str,
    ) {
        self.ensure_input("pay_amount", "0.00", "", false, window, cx);
        self.ensure_input("pay_mix", "第二方式金额（可选）", "", false, window, cx);
        self.set_text("pay_amount", prefill, window, cx);
        self.set_text("pay_mix", "", window, cx);
        self.repair.show_payment = true;
        cx.notify();
    }

    pub(crate) fn repairs_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        if self.repair.repair_kw_sub.is_none() {
            if let Some(state) = self.inputs.get("repair_kw").cloned() {
                let sub = cx.subscribe(
                    &state,
                    |_this: &mut App, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    },
                );
                self.repair.repair_kw_sub = Some(sub);
            }
        }
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "维修工单", "全流程跟踪 · 检测 / 维修 / 取机"))
            .child(div().flex_1())
            .child(
                Button::new("rep-new")
                    .primary()
                    .label("＋ 新建维修单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_new_repair(window, cx);
                    })),
            )
            .child(
                Button::new("rep-refresh")
                    .secondary()
                    .label("刷新")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.refresh();
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );

        let tabs = ["全部", "待处理", "维修中", "待取机", "已完结"];
        let mut tab_row = h_flex().items_center().gap(px(4.));
        for (idx, label) in tabs.iter().enumerate() {
            let active = self.repair.repair_tab == idx;
            let i = idx;
            tab_row = tab_row.child(underline_tab(&p, label, active, cx.listener(move |this, _, _, cx| {
                this.repair.repair_tab = i;
                cx.notify();
            })));
        }

        let mut engineers: Vec<String> = self
            .data.repairs
            .iter()
            .map(|r| r.technician_name.clone())
            .filter(|n| !n.is_empty())
            .collect();
        engineers.sort();
        engineers.dedup();
        let engineer = self.repair.repair_engineer.clone();
        let filter_row = h_flex()
            .w_full()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            .child(tab_row)
            .child(div().flex_1())
            .child(div().w(px(180.)).child(self.input_el("repair_kw")))
            .child(cycle_button(
                &p,
                format!("日期:{}", ["全部", "今日", "近7天"][self.repair.repair_date]),
                cx.listener(move |this, _, _, cx| {
                    this.repair.repair_date = (this.repair.repair_date + 1) % 3;
                    cx.notify();
                }),
            ))
            .child(cycle_button(
                &p,
                if engineer.is_empty() { "工程师:全部".into() } else { format!("工程师:{}", engineer) },
                cx.listener(move |this, _, _, cx| {
                    let names: Vec<String> = {
                        let mut n: Vec<String> = this
                            .data.repairs
                            .iter()
                            .map(|r| r.technician_name.clone())
                            .filter(|x| !x.is_empty())
                            .collect();
                        n.sort();
                        n.dedup();
                        n
                    };
                    let current = this.repair.repair_engineer.clone();
                    this.repair.repair_engineer = match names.iter().position(|n| *n == current) {
                        Some(i) if i + 1 < names.len() => names[i + 1].clone(),
                        _ => String::new(),
                    };
                    cx.notify();
                }),
            ));

        let keyword = self.text("repair_kw", cx).trim().to_string();
        let selected = self.repair.selected_repair.clone();
        let repairs: Vec<RepairRow> = self
            .data.repairs
            .iter()
            .filter(|r| match self.repair.repair_tab {
                1 => matches!(r.status, RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted),
                2 => matches!(r.status, RepairStatus::Repairing | RepairStatus::Outsourced),
                3 => r.status == RepairStatus::Ready,
                4 => matches!(r.status, RepairStatus::Done | RepairStatus::Cancelled | RepairStatus::Unrepairable),
                _ => true,
            })
            .filter(|r| self.repair.repair_engineer.is_empty() || r.technician_name == self.repair.repair_engineer)
            .filter(|r| {
                keyword.is_empty()
                    || r.order_no.contains(&keyword)
                    || r.device.contains(&keyword)
                    || r.imei.contains(&keyword)
                    || r.fault_desc.contains(&keyword)
                    || r.customer_name.contains(&keyword)
                    || r.technician_name.contains(&keyword)
            })
            .filter(|r| self.in_date_range(&r.created_at))
            .cloned()
            .collect();

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["工单号", "机型/IMEI", "故障描述", "客户", "工程师", "状态", "金额", "操作"],
            &[84., 104., 0., 52., 48., 66., 62., 48.],
        ));
        for r in &repairs {
            let id = r.id.clone();
            let active = selected.as_deref() == Some(r.id.as_str());
            let cells = vec![
                text_cell(&p, r.order_no.clone(), 84., if active { p.primary } else { p.text }),
                text_cell(&p, r.device.clone(), 104., p.text),
                text_cell(&p, r.fault_desc.clone(), 0., p.muted),
                text_cell(&p, r.customer_name.clone(), 52., p.text),
                text_cell(&p, r.technician_name.clone(), 48., p.text),
                pill_cell(&p, r.status.label(), 66., p.status(r.status)),
                text_cell(&p, fmt_money(r.display_fee()), 62., p.text),
                div().w(px(48.)).flex_shrink_0().child(
                    Button::new(format!("view-{}", r.id))
                        .ghost()
                        .small()
                        .label(if active { "已选" } else { "查看" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.repair.selected_repair = Some(id.clone());
                            this.repair.detail_open = false;
                            let rid = id.clone();
                            this.with_auth(|a| Task::RepairDetail { auth: a.clone(), id: rid });
                            this.sync_repair_fee(window, cx);
                            cx.notify();
                        })),
                )
                .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, active));
        }
        if repairs.is_empty() {
            table = table.child(placeholder(&p, "暂无符合条件的工单"));
        }

        let detail = self.repair.detail.clone();
        let all_repairs = self.data.repairs.clone();
        let detail_panel = self.repair_detail_panel(window, cx, &all_repairs, detail.as_ref());

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(filter_row)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(16.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "工单列表", table_scroll_min(table, 690.))))
                    .child(div().w(px(360.)).flex_shrink_0().child(detail_panel)),
            )
    }

    pub(crate) fn repair_detail_panel(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
        repairs: &[RepairRow],
        detail: Option<&RepairDetail>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let id = self.repair.selected_repair.clone();
        let row = repairs.iter().find(|r| Some(r.id.as_str()) == id.as_deref());
        let mut body = v_flex().gap(px(8.));
        let Some(r) = row else {
            body = body.child(placeholder(&p, "请选择左侧工单查看详情"));
            return panel(&p, "工单详情", body);
        };
        let status = r.status;
        let detail = detail.filter(|d| d.id == r.id);
        let is_admin = self
            .session.auth
            .as_ref()
            .map_or(false, |a| a.role == AppRole::Admin);
        let can_maintain_trace = self
            .session
            .auth
            .as_ref()
            .map_or(false, |a| matches!(a.role, AppRole::Admin | AppRole::Technician));
        let mut header = h_flex()
            .w_full()
            .items_center()
            .gap(px(6.))
            .child(Label::new(r.order_no.clone()).text_size(px(TEXT_AUX)).text_color(p.primary))
            .child(Label::new(status.label()).text_size(px(TEXT_MICRO)).text_color(p.status(status)));
        if r.warranty_free {
            header = header.child(
                div()
                    .rounded(px(4.))
                    .px(px(5.))
                    .py(px(1.))
                    .bg(p.success.opacity(0.12))
                    .child(
                        Label::new("质保免单")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.success),
                    ),
            );
        }
        header = header
            .child(div().flex_1())
            .child(Label::new(r.customer_name.clone()).text_size(px(TEXT_MICRO)).text_color(p.muted));
        body = body
            .child(header)
            .child(Label::new("机型型号 · IMEI").text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(Label::new(r.device.clone()).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(Label::new("检测结论").text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(Label::new(r.fault_desc.clone()).text_size(px(TEXT_BODY)).text_color(p.text))
            .child(Label::new("维修配件清单").text_size(px(TEXT_MICRO)).text_color(p.muted));
        if let Some(d) = detail {
            let can_edit_consume = self
                .session
                .auth
                .as_ref()
                .map_or(false, |a| a.can(Permission::Consume) && a.can(Permission::ReturnParts));
            let editable_status = can_edit_consume
                && matches!(status, RepairStatus::Quoted | RepairStatus::Repairing);
            for u in &d.usage_details {
                let remaining = u.qty - u.returned_qty;
                let qty_text = if u.returned_qty > 0 {
                    format!(
                        "×{}（已退 {}）  成本 {} · {}",
                        remaining,
                        u.returned_qty,
                        fmt_money(u.cost),
                        u.charge_type.label()
                    )
                } else {
                    format!(
                        "×{}  成本 {} · {}",
                        u.qty,
                        fmt_money(u.cost),
                        u.charge_type.label()
                    )
                };
                let mut right = h_flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .child(Label::new(qty_text).text_size(px(TEXT_MICRO)).text_color(p.muted));
                if editable_status && remaining > 0 {
                    let usage_id = u.id.clone();
                    let part_id = u.part_id.clone().unwrap_or_default();
                    let part_name = u.name.clone();
                    let charge = u.charge_type;
                    right = right.child(
                        Button::new(format!("usage-edit-{}", u.id))
                            .ghost()
                            .small()
                            .label("修改")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_consume_edit_dialog(
                                    &usage_id, &part_id, &part_name, remaining, charge, window, cx,
                                );
                            })),
                    );
                }
                body = body.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            Label::new(u.name.clone())
                                .text_size(px(TEXT_AUX))
                                .text_color(p.text)
                                .flex_1()
                                .min_w(px(0.))
                                .truncate(),
                        )
                        .child(right),
                );
            }
            if d.usage_details.is_empty() {
                body = body.child(Label::new("暂未领料").text_size(px(TEXT_AUX)).text_color(p.muted));
            }
            body = body.child(Label::new("费用明细").text_size(px(TEXT_MICRO)).text_color(p.muted));
            if d.quote.is_empty() {
                body = body.child(Label::new("暂未报价").text_size(px(TEXT_AUX)).text_color(p.muted));
            }
            for (name, qty, price, _, _, discount) in &d.quote {
                let net = (*price * *qty - *discount).max(0);
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            Label::new(name.clone())
                                .text_size(px(TEXT_AUX))
                                .text_color(p.text)
                                .flex_1()
                                .min_w(px(0.))
                                .truncate(),
                        )
                        .child(
                            Label::new(if *discount > 0 {
                                format!("×{qty}  {} (优惠 -{})", fmt_money(net), fmt_money(*discount))
                            } else {
                                format!("×{qty}  {}", fmt_money(net))
                            })
                                .flex_shrink_0()
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        ),
                );
            }
            let line_discount_total: i64 = d.quote.iter().map(|(_, _, _, _, _, discount)| *discount).sum();
            let order_discount = if d.warranty_free {
                d.quote_discount
            } else {
                d.quote_discount.max(0)
            };
            if line_discount_total > 0 {
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(Label::new("明细优惠合计").text_size(px(TEXT_AUX)).text_color(p.muted))
                        .child(
                            Label::new(format!("-{}", fmt_money(line_discount_total)))
                                .text_size(px(TEXT_AUX))
                                .text_color(p.success),
                        ),
                );
            }
            if order_discount > 0 {
                let label = if d.warranty_free { "质保免单" } else { "整单优惠" };
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted))
                        .child(
                            Label::new(format!("-{}", fmt_money(order_discount)))
                                .text_size(px(TEXT_AUX))
                                .text_color(p.success),
                        ),
                );
            }
            if d.warranty_free {
                let parent = d
                    .parent_order_no
                    .as_ref()
                    .map(|no| format!("原工单 {no}"))
                    .unwrap_or_else(|| "历史质保期内返修".into());
                body = body.child(
                    Label::new(format!("{parent} · 应收已自动减免为 0"))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.success),
                );
            }
            let payable =
                if matches!(d.status, RepairStatus::Ready | RepairStatus::Done) || d.final_fee > 0 {
                    d.final_fee
                } else {
                    d.quoted_fee
                };
            body = body.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new("应收合计").text_size(px(TEXT_BODY)).text_color(p.text))
                    .child(
                        Label::new(fmt_money(payable))
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.primary),
                    ),
            );
            body = body.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new("已收净额").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(Label::new(fmt_money(d.paid)).text_size(px(TEXT_AUX)).text_color(p.success)),
            );
            if status == RepairStatus::Ready {
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(Label::new("待收余额").text_size(px(TEXT_AUX)).text_color(p.muted))
                        .child(
                            Label::new(fmt_money((d.final_fee - d.paid).max(0)))
                                .text_size(px(TEXT_AUX))
                                .text_color(p.warning),
                        ),
                );
            }
            if let Some(end) = &d.warranty_end {
                body = body.child(
                    Label::new(format!("质保有效期至 {}", end.chars().take(10).collect::<String>()))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.cyan),
                );
            }
            if !d.payments.is_empty() {
                body = body.child(Label::new("收退款记录").text_size(px(TEXT_MICRO)).text_color(p.muted));
                for pay in &d.payments {
                    body = body.child(
                        Label::new(format!(
                            "{} {} {} {}",
                            pay.kind,
                            pay.method,
                            fmt_money(pay.amount),
                            pay.note
                        ))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted)
                        .w_full()
                        .truncate(),
                    );
                }
            }
            body = body.child(Label::new("交机验机").text_size(px(TEXT_MICRO)).text_color(p.muted));
            match d.inspection.as_ref() {
                Some(insp) if insp.is_verified() => {
                    let inspector = if insp.inspector_name.trim().is_empty() { &insp.inspector } else { &insp.inspector_name };
                    body = body.child(
                        Label::new(format!(
                            "已验机 · 结论：{} · 验机人：{} · 时间：{}",
                            insp.result_label(),
                            inspector,
                            insp.inspected_at.chars().take(19).collect::<String>()
                        ))
                        .text_size(px(TEXT_MICRO))
                        .text_color(if insp.result == "fail" { p.warning } else { p.success }),
                    );
                    if !insp.remark.trim().is_empty() {
                        body = body.child(Label::new(format!("备注：{}", insp.remark)).text_size(px(TEXT_MICRO)).text_color(p.muted));
                    }
                    for it in &insp.items {
                        body = body.child(
                            Label::new(format!("{} · {}{}", it.label, it.result.label(), if it.note.trim().is_empty() { String::new() } else { format!("（{}）", it.note) }))
                                .text_size(px(TEXT_MICRO))
                                .text_color(if it.result == InspectionResult::Fail { p.warning } else { p.muted }),
                        );
                    }
                }
                Some(_) => {
                    body = body.child(Label::new("已保存验机草稿，取机时固化封存").text_size(px(TEXT_MICRO)).text_color(p.warning));
                }
                None => {
                    let text = if status == RepairStatus::Done { "未验机（历史工单）" } else { "尚未填写交机验机清单" };
                    body = body.child(Label::new(text).text_size(px(TEXT_MICRO)).text_color(p.muted));
                }
            }
            body = body.child(Label::new(format!("过程照片（{}）", d.attachments.len())).text_size(px(TEXT_MICRO)).text_color(p.muted));
            if d.attachments.is_empty() {
                body = body.child(Label::new("暂未上传过程照片").text_size(px(TEXT_MICRO)).text_color(p.muted));
            }
            for att in &d.attachments {
                let order_id_att = r.id.clone();
                let att_id = att.id.clone();
                let order_id_prev = r.id.clone();
                let att_id_prev = att.id.clone();
                let mut right = h_flex().items_center().gap(px(4.)).flex_shrink_0();
                right = right.child(
                    Button::new(format!("att-preview-{}", att.id))
                        .ghost()
                        .small()
                        .label("预览")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(auth) = this.session.auth.clone() {
                                this.send(Task::PreviewRepairAttachment { auth, id: order_id_prev.clone(), attachment_id: att_id_prev.clone() });
                            }
                            cx.notify();
                        })),
                );
                if is_admin {
                    right = right.child(
                        Button::new(format!("att-del-{}", att.id))
                            .ghost()
                            .small()
                            .label("删除")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(auth) = this.session.auth.clone() {
                                    this.send(Task::DeleteRepairAttachment { auth, id: order_id_att.clone(), attachment_id: att_id.clone() });
                                }
                                this.reload_selected_detail(window, cx);
                                cx.notify();
                            })),
                    );
                }
                body = body.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            Label::new(format!("[{}] {} {}", att.stage.label(), att.original_name, att.note))
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.text),
                        )
                        .child(right),
                );
            }
            body = body.child(Label::new("过程时间轴").text_size(px(TEXT_MICRO)).text_color(p.muted));
            if d.timeline.is_empty() {
                for (from, to, note) in d.logs.iter().rev().take(10) {
                    let from_label = if from.is_empty() { "新建".to_string() } else { RepairStatus::parse(from).label().to_string() };
                    let to_label = RepairStatus::parse(to).label();
                    body = body.child(
                        Label::new(format!("{from_label} → {to_label} · {note}"))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    );
                }
            } else {
                for e in d.timeline.iter().rev().take(30) {
                    let kind = match e.kind.as_str() {
                        "manual" => "手工",
                        "legacy" => "历史",
                        _ => "自动",
                    };
                    let voided = if e.voided { "（已作废）" } else { "" };
                    let mut row = h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(4.))
                        .child(
                        Label::new(format!(
                            "{} · {} · {} · {}{}",
                            e.created_at.chars().take(19).collect::<String>(),
                            kind,
                            e.operator,
                            e.content,
                            voided
                        ))
                        .text_size(px(TEXT_MICRO))
                        .text_color(if e.voided { p.muted } else { p.text })
                        .flex_1()
                        .min_w(px(0.)),
                    );
                    if is_admin && !e.voided {
                        let event_id = e.id.clone();
                        row = row.child(
                            Button::new(format!("void-event-{event_id}"))
                                .ghost()
                                .small()
                                .label("作废")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.repair.void_event_id = Some(event_id.clone());
                                    cx.notify();
                                })),
                        );
                    }
                    body = body.child(row);
                }
            }
        } else {
            body = body.child(
                Label::new("正在加载费用明细，请稍候或重新点击「查看」")
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            );
        }

        // 完工应收输入框（仅维修中显示）
        if status == RepairStatus::Repairing {
            let quoted_hint = detail
                .map(|d| format!("（报价合计 {}）", fmt_money(d.quoted_fee)))
                .unwrap_or_default();
            body = body.child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(
                        Label::new(format!("完工应收金额{}", quoted_hint))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    )
                    .child(div().w_full().child(self.input_el("repair_fee"))),
            );
        }

        let rid = r.id.clone();
        let has_returnable = detail.map_or(false, |d| {
            d.usages
                .iter()
                .any(|(_, _, _, ct)| *ct != ChargeType::SelfSupplied)
        });
        let paid = detail.map(|d| d.paid.max(0)).unwrap_or(0);
        let mut action_row = h_flex().w_full().items_center().gap(px(6.)).flex_wrap();

        let rid_detail = rid.clone();
        action_row = action_row.child(
            Button::new("act-detail")
                .ghost()
                .label("详情")
                .on_click(cx.listener(move |this, _, _, cx| {
                    let id = rid_detail.clone();
                    this.with_auth(|a| Task::RepairDetail { auth: a.clone(), id: id.clone() });
                    if this.repair.detail.as_ref().map_or(false, |d| d.id == rid_detail) {
                        this.repair.detail_open = true;
                    }
                    cx.notify();
                })),
        );
        if can_maintain_trace && matches!(status, RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted | RepairStatus::Repairing | RepairStatus::Ready) {
            action_row = action_row.child(
                Button::new("act-attachment")
                    .ghost()
                    .label("上传照片")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_attachment_dialog(window, cx);
                    })),
            );
            action_row = action_row.child(
                Button::new("act-manual-log")
                    .ghost()
                    .label("手工日志")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_manual_log_dialog(window, cx);
                    })),
            );
        }
        if can_maintain_trace && status == RepairStatus::Ready {
            action_row = action_row.child(
                Button::new("act-inspection")
                    .ghost()
                    .label("交机验机")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_inspection_dialog(window, cx);
                    })),
            );
        }
        let has_sealed_inspection = detail
            .and_then(|d| d.inspection.as_ref())
            .map_or(false, |i| i.sealed);
        if is_admin && status == RepairStatus::Done && has_sealed_inspection {
            action_row = action_row.child(
                Button::new("act-inspection-admin-edit")
                    .ghost()
                    .label("修正验机")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_inspection_dialog_ex(window, cx, true);
                    })),
            );
        }

        if status == RepairStatus::Pending {
            let rid_start = rid.clone();
            action_row = action_row.child(
                Button::new("act-start-inspect")
                    .primary()
                    .label("开始检测")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_start.clone();
                        this.with_auth(|a| Task::StartInspect { auth: a.clone(), id });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if matches!(status, RepairStatus::Inspect | RepairStatus::Quoted) {
            let label = if status == RepairStatus::Quoted { "修改报价" } else { "报价" };
            action_row = action_row.child(
                Button::new("act-quote")
                    .primary()
                    .label(label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_quote_dialog(window, cx);
                    })),
            );
        }

        if status == RepairStatus::Quoted {
            let rid_confirm = rid.clone();
            action_row = action_row.child(
                Button::new("act-confirm-quote")
                    .primary()
                    .label("客户确认")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_confirm.clone();
                        this.with_auth(|a| Task::ConfirmQuote { auth: a.clone(), id });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if matches!(status, RepairStatus::Quoted | RepairStatus::Repairing) {
            action_row = action_row.child(
                Button::new("act-consume")
                    .ghost()
                    .label("领料")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_consume_dialog(window, cx);
                    })),
            );
        }

        if has_returnable
            && matches!(
                status,
                RepairStatus::Quoted
                    | RepairStatus::Repairing
                    | RepairStatus::Ready
                    | RepairStatus::Outsourced
                    | RepairStatus::Unrepairable
            )
        {
            action_row = action_row.child(
                Button::new("act-return-parts")
                    .ghost()
                    .label("退料")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inputs.retain(|k, _| !k.starts_with("retqty_"));
                        this.inventory.show_return_parts = true;
                        cx.notify();
                    })),
            );
        }

        if matches!(
            status,
            RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted | RepairStatus::Repairing
        ) && !r.warranty_free
        {
            action_row = action_row.child(
                Button::new("act-deposit")
                    .ghost()
                    .label("收定金")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_repair_payment(window, cx, "");
                    })),
            );
        }

        if status == RepairStatus::Ready {
            let due = detail.map(|d| (d.final_fee - d.paid).max(0)).unwrap_or(0);
            if due > 0 {
                action_row = action_row.child(
                    Button::new("act-pay")
                        .ghost()
                        .label(format!("收款 {}", fmt_money(due)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let prefill = this
                                .repair.detail
                                .as_ref()
                                .map(|d| {
                                    format!("{:.2}", (d.final_fee - d.paid).max(0) as f64 / 100.0)
                                })
                                .unwrap_or_default();
                            this.open_repair_payment(window, cx, &prefill);
                        })),
                );
            }
            let rid_pickup = rid.clone();
            action_row = action_row.child(
                Button::new("act-pickup")
                    .primary()
                    .label("确认取机")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_pickup.clone();
                        if due > 0 {
                            this.toast.error(format!(
                                "尚有未收尾款 {}，请先收清后再确认取机",
                                fmt_money(due)
                            ));
                            cx.notify();
                            return;
                        }
                        let has_inspection = this
                            .repair
                            .detail
                            .as_ref()
                            .and_then(|d| d.inspection.as_ref())
                            .map(|i| i.items.len() == INSPECTION_ITEMS.len())
                            .unwrap_or(false);
                        if !has_inspection {
                            this.toast.error("取机前请先完成并保存交机验机清单");
                            cx.notify();
                            return;
                        }
                        this.with_auth(|a| Task::PickupRepair {
                            auth: a.clone(),
                            id,
                        });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if paid > 0 && (status != RepairStatus::Done || is_admin) {
            action_row = action_row.child(
                Button::new("act-refund")
                    .ghost()
                    .label("退款")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_repair_payment(window, cx, "");
                    })),
            );
        }

        if status == RepairStatus::Repairing {
            let rid_finish = rid.clone();
            action_row = action_row.child(
                Button::new("act-finish")
                    .primary()
                    .label("完成维修")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let fee_text = this.text("repair_fee", cx);
                        let Some(fee) = parse_money_cents(&fee_text) else {
                            this.toast.error("完工应收金额格式不正确");
                            cx.notify();
                            return;
                        };
                        if fee < 0 {
                            this.toast.error("完工应收金额不能为负");
                            cx.notify();
                            return;
                        }
                        let id = rid_finish.clone();
                        this.with_auth(|a| Task::Finish {
                            auth: a.clone(),
                            id,
                            final_fee: fee,
                        });
                        this.reload_selected_detail(window, cx);
                        this.sync_repair_fee(window, cx);
                        cx.notify();
                    })),
            );
        }

        if status == RepairStatus::Repairing {
            let rid_out = rid.clone();
            action_row = action_row.child(
                Button::new("act-outsource")
                    .ghost()
                    .label("转寄修")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_out.clone();
                        this.with_auth(|a| Task::MarkOutsourced {
                            auth: a.clone(),
                            id,
                            note: "转寄修".into(),
                        });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if status == RepairStatus::Outsourced {
            let rid_resume = rid.clone();
            action_row = action_row.child(
                Button::new("act-resume")
                    .primary()
                    .label("继续维修")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_resume.clone();
                        this.with_auth(|a| Task::ResumeRepair { auth: a.clone(), id });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if matches!(
            status,
            RepairStatus::Inspect | RepairStatus::Repairing | RepairStatus::Outsourced
        ) {
            let rid_bad = rid.clone();
            action_row = action_row.child(
                Button::new("act-unrepairable")
                    .ghost()
                    .label("无法修复")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_bad.clone();
                        this.with_auth(|a| Task::MarkUnrepairable {
                            auth: a.clone(),
                            id,
                            reason: "无法修复".into(),
                        });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        if status == RepairStatus::Ready
            || (is_admin && matches!(status, RepairStatus::Cancelled | RepairStatus::Unrepairable))
        {
            let rid_reopen = rid.clone();
            action_row = action_row.child(
                Button::new("act-reopen")
                    .ghost()
                    .label("重开")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_reopen.clone();
                        this.with_auth(|a| Task::ReopenRepair { auth: a.clone(), id });
                        this.reload_selected_detail(window, cx);
                        this.sync_repair_fee(window, cx);
                        cx.notify();
                    })),
            );
        }

        if status == RepairStatus::Ready {
            action_row = action_row.child(
                Button::new("act-notify-pickup")
                    .ghost()
                    .label("通知取机")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast.success("已通知客户取机");
                        cx.notify();
                    })),
            );
        }

        if matches!(
            status,
            RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted | RepairStatus::Repairing
        ) {
            let rid_cancel = rid.clone();
            action_row = action_row.child(
                Button::new("act-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = rid_cancel.clone();
                        this.with_auth(|a| Task::CancelRepair {
                            auth: a.clone(),
                            id,
                            reason: "门店取消".into(),
                        });
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        }

        body = body.child(action_row);
        panel(&p, "工单详情", body)
    }
}
