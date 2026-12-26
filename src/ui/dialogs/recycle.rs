use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::task::Task;
use crate::ui::*;
use crate::ui::App;

impl App {
    // -- recycle pickers / form / detail -------------------------------------

    pub(crate) fn open_recycle_part_picker(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input(
            "rec_part_kw",
            "搜索配件名称 / 编码 / 适用机型",
            "",
            false,
            window,
            cx,
        );
        self.set_text("rec_part_kw", "", window, cx);
        if let Some(state) = self.inputs.get("rec_part_kw").cloned() {
            let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.finance.recycle_part_kw_sub = Some(sub);
        }
        self.finance.show_recycle_part_picker = true;
        cx.notify();
    }

    pub(crate) fn open_recycle_customer_picker(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input(
            "rec_cust_kw",
            "搜索客户姓名 / 电话",
            "",
            false,
            window,
            cx,
        );
        self.set_text("rec_cust_kw", "", window, cx);
        if let Some(state) = self.inputs.get("rec_cust_kw").cloned() {
            let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.finance.recycle_cust_kw_sub = Some(sub);
        }
        self.finance.show_recycle_customer_picker = true;
        cx.notify();
    }

    pub(crate) fn recycle_part_picker_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let kw = self.text("rec_part_kw", cx).trim().to_lowercase();
        const PART_LIMIT: usize = 200;
        let total_parts = self.data.parts.len();
        let mut matched_total = 0usize;
        let mut rows: Vec<PartRow> = Vec::new();
        for part in &self.data.parts {
            if !kw.is_empty() {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    part.sku, part.name, part.compat, part.brand, part.category, part.specification
                )
                .to_lowercase();
                if !hay.contains(&kw) {
                    continue;
                }
            }
            matched_total += 1;
            if rows.len() < PART_LIMIT {
                rows.push(part.clone());
            }
        }
        let shown = rows.len();
        let selected_id = self.finance.recycle_part_id.clone();
        let mut list = v_flex().w_full().gap(px(2.));
        for part in rows {
            let selected = part.id == selected_id;
            let pid = part.id.clone();
            let sub = format!(
                "{} · {}",
                part.sku,
                if part.compat.trim().is_empty() {
                    "未匹配机型"
                } else {
                    part.compat.as_str()
                }
            );
            list = list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(if selected { p.soft } else { p.surface })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.finance.recycle_part_id = pid.clone();
                            this.finance.show_recycle_part_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(16.)).child(
                            Label::new(if selected { "✓" } else { "＋" })
                                .text_size(px(TEXT_AUX))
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
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if selected { p.primary } else { p.text }),
                            )
                            .child(
                                Label::new(sub)
                                    .text_size(px(TEXT_MICRO))
                                    .text_color(p.muted),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap(px(2.))
                            .child(
                                Label::new(fmt_money(part.sale_price))
                                    .text_size(px(TEXT_AUX))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text),
                            )
                            .child(
                                Label::new(format!("库存 {}", part.qty))
                                    .text_size(px(TEXT_MICRO))
                                    .text_color(if part.qty > 0 { p.muted } else { p.danger }),
                            ),
                    )
                    .child(pill(
                        &p,
                        if selected { "已选" } else { "选择" },
                        if selected { p.primary } else { p.muted },
                    )),
            );
        }
        if shown == 0 {
            list = list.child(
                div().px(px(10.)).py(px(16.)).child(
                    Label::new("暂无匹配配件，可先到「配件库存 → 配件入库」新增配件档案")
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted),
                ),
            );
        }
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("选择回收配件")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("列表来自「配件库存」在用档案，点击后带入回收单")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-part-picker-x")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle_part_picker = false;
                        cx.notify();
                    })),
            );
        let count_text = if matched_total > shown {
            format!(
                "共 {} 个可选配件，匹配 {} 个，显示前 {} 个（可输入关键词缩小范围）",
                total_parts, matched_total, shown
            )
        } else {
            format!("共 {} 个可选配件，匹配 {} 个", total_parts, matched_total)
        };
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(count_text)
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-part-picker-back")
                    .primary()
                    .label("返回回收单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle_part_picker = false;
                        cx.notify();
                    })),
            );
        let mut card = dialog_card(&p, 580., 620.)
            .child(header)
            .child(div().w_full().child(self.input_el("rec_part_kw")));
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(
            div()
                .w_full()
                .max_h(px(330.))
                .overflow_scrollbar()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border)
                .p(px(4.))
                .child(list),
        )
        .child(footer)
        .into_any_element()
    }

    pub(crate) fn recycle_customer_picker_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let kw = self.text("rec_cust_kw", cx).trim().to_lowercase();
        let total = self.data.customers.len();
        let mut matched = 0usize;
        let mut rows: Vec<CustomerRow> = Vec::new();
        for customer in &self.data.customers {
            if !kw.is_empty() {
                let hay = format!(
                    "{} {} {}",
                    customer.name, customer.phone, customer.contact_person
                )
                .to_lowercase();
                if !hay.contains(&kw) {
                    continue;
                }
            }
            matched += 1;
            if rows.len() < 200 {
                rows.push(customer.clone());
            }
        }
        let shown = rows.len();
        let current_name = self.text("rec_customer", cx);
        let current_phone = self.text("rec_phone", cx);
        let mut list = v_flex().w_full().gap(px(2.));
        for customer in rows {
            let selected =
                customer.name == current_name && customer.phone == current_phone;
            let cname = customer.name.clone();
            let cphone = customer.phone.clone();
            list = list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(if selected { p.soft } else { p.surface })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            let name = cname.clone();
                            let phone = cphone.clone();
                            this.set_text("rec_customer", &name, window, cx);
                            this.set_text("rec_phone", &phone, window, cx);
                            this.finance.show_recycle_customer_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(16.)).child(
                            Label::new(if selected { "✓" } else { "＋" })
                                .text_size(px(TEXT_AUX))
                                .text_color(if selected { p.primary } else { p.muted }),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                Label::new(customer.name.clone())
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if selected { p.primary } else { p.text }),
                            )
                            .child(
                                Label::new(if customer.phone.trim().is_empty() {
                                    "未登记手机号".to_string()
                                } else {
                                    customer.phone.clone()
                                })
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                            ),
                    )
                    .child(
                        Label::new(format!(
                            "{} · {}",
                            if customer.category.trim().is_empty() {
                                "未分类"
                            } else {
                                customer.category.as_str()
                            },
                            if customer.level.trim().is_empty() {
                                "普通客户"
                            } else {
                                customer.level.as_str()
                            }
                        ))
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                    ),
            );
        }
        if shown == 0 {
            list = list.child(
                div().px(px(10.)).py(px(16.)).child(
                    Label::new("暂无客户，可直接在回收单填写姓名与手机号")
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted),
                ),
            );
        }
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("选择回收客户")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("列表来自「客户管理」，点击后带入姓名与手机号")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-cust-picker-x")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle_customer_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("共 {} 位客户，匹配 {} 位", total, matched))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-cust-picker-back")
                    .primary()
                    .label("返回回收单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle_customer_picker = false;
                        cx.notify();
                    })),
            );
        let mut card = dialog_card(&p, 560., 600.)
            .child(header)
            .child(div().w_full().child(self.input_el("rec_cust_kw")));
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(
            div()
                .w_full()
                .max_h(px(330.))
                .overflow_scrollbar()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border)
                .p(px(4.))
                .child(list),
        )
        .child(footer)
        .into_any_element()
    }

    pub(crate) fn recycle_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        for (key, placeholder, default) in [
            ("rec_customer", "回收客户姓名", ""),
            ("rec_phone", "手机号", ""),
            ("rec_serial", "设备序列号 / IMEI", ""),
            ("rec_price", "回收单价（元）", "0.00"),
            ("rec_remarks", "备注", ""),
        ] {
            self.ensure_input(key, placeholder, default, false, window, cx);
        }
        let part = self
            .data
            .parts
            .iter()
            .find(|p| p.id == self.finance.recycle_part_id)
            .cloned();
        let methods_len = self.dictionary.dicts.payment_methods.len();
        let stores_len = self.dictionary.dicts.stores.len();
        let method_idx = if methods_len == 0 {
            0
        } else {
            self.finance.recycle_method_idx % methods_len
        };
        let store_idx = if stores_len == 0 {
            0
        } else {
            self.finance.recycle_store_idx % stores_len
        };
        let method_name = self
            .dictionary
            .dicts
            .payment_methods
            .get(method_idx)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| "请选择付款方式".to_string());
        let store_name = self
            .dictionary
            .dicts
            .stores
            .get(store_idx)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| "请选择门店".to_string());
        let qty = self.text("rec_qty", cx).trim().parse::<i64>().unwrap_or(0);
        let price = parse_money_cents(&self.text("rec_price", cx)).unwrap_or(0);
        let total = if qty > 0 && price > 0 {
            price.saturating_mul(qty)
        } else {
            0
        };
        let field_label = |text: &str| {
            Label::new(text.to_string())
                .text_size(px(TEXT_AUX))
                .text_color(p.muted)
        };
        let customer_header = h_flex()
            .w_full()
            .items_center()
            .child(field_label("回收客户"))
            .child(div().flex_1())
            .child(
                Button::new("rec-pick-customer")
                    .secondary()
                    .small()
                    .label("从已有客户选择")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_recycle_customer_picker(window, cx);
                    })),
            );
        let customer_row = h_flex()
            .w_full()
            .items_end()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("客户姓名"))
                            .child(self.input_el("rec_customer")),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("手机号"))
                            .child(self.input_el("rec_phone")),
                    ),
            );
        let mut part_card = h_flex()
            .w_full()
            .items_center()
            .gap(px(10.))
            .p(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(p.border)
            .bg(p.surface);
        if let Some(part) = &part {
            let sub = format!(
                "{} · 当前库存 {} · 售价 {}",
                part.sku,
                part.qty,
                fmt_money(part.sale_price)
            );
            part_card = part_card
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new(part.name.clone())
                                .text_size(px(TEXT_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text),
                        )
                        .child(
                            Label::new(sub)
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        ),
                )
                .child(
                    Button::new("rec-pick-part")
                        .secondary()
                        .small()
                        .label("更换配件")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_recycle_part_picker(window, cx);
                        })),
                );
        } else {
            part_card = part_card
                .child(
                    Label::new("尚未选择回收配件，请选择后再保存")
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted)
                        .flex_1(),
                )
                .child(
                    Button::new("rec-pick-part")
                        .primary()
                        .small()
                        .label("选择配件")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_recycle_part_picker(window, cx);
                        })),
                );
        }
        let qty_row = h_flex()
            .w_full()
            .items_end()
            .gap(px(10.))
            .child(
                div()
                    .w(px(112.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("回收数量"))
                            .child(self.input_el("rec_qty")),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("回收单价（元）"))
                            .child(self.input_el("rec_price")),
                    ),
            )
            .child(
                v_flex()
                    .gap(px(4.))
                    .items_end()
                    .child(field_label("预计回收支出"))
                    .child(
                        Label::new(fmt_money(total))
                            .text_size(px(TEXT_CARD_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if total > 0 { p.warning } else { p.muted }),
                    ),
            );
        let method_ctl = cycle_button(
            &p,
            method_name,
            cx.listener(move |this, _, _, cx| {
                if methods_len > 0 {
                    this.finance.recycle_method_idx =
                        (this.finance.recycle_method_idx + 1) % methods_len;
                }
                cx.notify();
            }),
        );
        let store_ctl = cycle_button(
            &p,
            store_name,
            cx.listener(move |this, _, _, cx| {
                if stores_len > 0 {
                    this.finance.recycle_store_idx =
                        (this.finance.recycle_store_idx + 1) % stores_len;
                }
                cx.notify();
            }),
        );
        let method_store_row = h_flex()
            .w_full()
            .items_end()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("回收门店"))
                            .child(store_ctl),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(4.))
                            .child(field_label("付款方式"))
                            .child(method_ctl),
                    ),
            );
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(customer_header)
            .child(customer_row)
            .child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(field_label("回收配件"))
                    .child(part_card),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(field_label("设备序列号 / IMEI（选填）"))
                    .child(self.input_el("rec_serial")),
            )
            .child(qty_row)
            .child(method_store_row)
            .child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(field_label("备注（选填）"))
                    .child(self.input_el("rec_remarks")),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new("入库后自动同步回收支出")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle = false;
                        this.finance.show_recycle_part_picker = false;
                        this.finance.show_recycle_customer_picker = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("rec-save")
                    .primary()
                    .label("保存并入库")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let part = this
                            .data
                            .parts
                            .iter()
                            .find(|p| p.id == this.finance.recycle_part_id)
                            .cloned();
                        let Some(part) = part else {
                            this.toast.error("请选择回收配件");
                            cx.notify();
                            return;
                        };
                        let customer_name = this.text("rec_customer", cx).trim().to_string();
                        let phone = this.text("rec_phone", cx).trim().to_string();
                        if customer_name.is_empty() || phone.is_empty() {
                            this.toast.error("回收客户姓名与手机号必填");
                            cx.notify();
                            return;
                        }
                        let qty = match this.text("rec_qty", cx).trim().parse::<i64>() {
                            Ok(v) if v > 0 => v,
                            _ => {
                                this.toast.error("回收数量必须为大于 0 的整数");
                                cx.notify();
                                return;
                            }
                        };
                        let price = match parse_money_cents(&this.text("rec_price", cx)) {
                            Some(v) if v >= 0 => v,
                            Some(_) => {
                                this.toast.error("回收单价不能为负");
                                cx.notify();
                                return;
                            }
                            None => {
                                this.toast.error("请输入正确的回收单价");
                                cx.notify();
                                return;
                            }
                        };
                        let methods = this.dictionary.dicts.payment_methods.clone();
                        if methods.is_empty() {
                            this.toast.error("请先到基础资料维护付款方式");
                            cx.notify();
                            return;
                        }
                        let stores = this.dictionary.dicts.stores.clone();
                        if stores.is_empty() {
                            this.toast.error("请先到基础资料维护门店");
                            cx.notify();
                            return;
                        }
                        let method_id = methods[this.finance.recycle_method_idx % methods.len()]
                            .0
                            .clone();
                        let store_id =
                            stores[this.finance.recycle_store_idx % stores.len()].0.clone();
                        let serial_number = this.text("rec_serial", cx).trim().to_string();
                        let remarks = this.text("rec_remarks", cx).trim().to_string();
                        let part_id = part.id.clone();
                        this.with_auth(|a| Task::CreateRecycleOrder {
                            auth: a.clone(),
                            customer_name,
                            phone,
                            serial_number,
                            part_id,
                            qty,
                            price,
                            method_id,
                            store_id,
                            remarks,
                        });
                        this.finance.show_recycle = false;
                        this.finance.show_recycle_part_picker = false;
                        this.finance.show_recycle_customer_picker = false;
                        cx.notify();
                    })),
            );
        self.modal_frame(
            cx,
            "新建回收单",
            "登记回收客户、配件与金额，保存后自动入库并记回收支出",
            body.into_any_element(),
            footer.into_any_element(),
        )
        .into_any_element()
    }

    pub(crate) fn recycle_detail_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let id = self.finance.recycle_detail_id.clone().unwrap_or_default();
        let row = self
            .data
            .recycles
            .iter()
            .find(|r| r.id == id)
            .cloned();
        let Some(row) = row else {
            let footer = h_flex().w_full().items_center().child(div().flex_1()).child(
                Button::new("rec-detail-missing-close")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.recycle_detail_id = None;
                        cx.notify();
                    })),
            );
            return dialog_card(&p, 420., 240.)
                .child(
                    Label::new("回收单不存在或已被删除")
                        .text_size(px(TEXT_BODY))
                        .text_color(p.muted),
                )
                .child(footer)
                .into_any_element();
        };
        let fmt_time = |s: &str| s.chars().take(16).collect::<String>().replace('T', " ");
        let info_row = |label: &str, value: String| -> AnyElement {
            h_flex()
                .w_full()
                .items_start()
                .gap(px(8.))
                .child(
                    div().w(px(88.)).child(
                        Label::new(label.to_string())
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
                )
                .child(
                    Label::new(if value.trim().is_empty() {
                        "—".to_string()
                    } else {
                        value
                    })
                    .text_size(px(TEXT_BODY))
                    .text_color(p.text)
                    .flex_1()
                    .min_w(px(0.)),
                )
                .into_any_element()
        };
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Label::new(format!("回收单 {}", row.recycle_no))
                                    .text_size(px(TEXT_MODAL_TITLE))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text),
                            )
                            .child(pill(
                                &p,
                                row.status_label(),
                                if row.is_void() { p.muted } else { p.success },
                            )),
                    )
                    .child(
                        Label::new("回收单保存后生成入库流水与回收支出，撤销会同步冲回")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-detail-x")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.recycle_detail_id = None;
                        cx.notify();
                    })),
            );
        let mut body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(info_row(
                "回收客户",
                if row.phone.trim().is_empty() {
                    row.customer.clone()
                } else {
                    format!("{} · {}", row.customer, row.phone)
                },
            ))
            .child(info_row(
                "回收配件",
                format!("{} · {}", row.part_sku, row.part_name),
            ))
            .child(info_row(
                "序列号/IMEI",
                row.serial_number.clone(),
            ))
            .child(info_row(
                "回收数量",
                format!("{} 件", row.quantity),
            ))
            .child(info_row(
                "回收单价",
                fmt_money(row.price),
            ))
            .child(info_row(
                "回收金额",
                fmt_money(row.total()),
            ))
            .child(info_row(
                "回收门店",
                if row.store_name.trim().is_empty() {
                    "未记录（历史单据）".to_string()
                } else {
                    row.store_name.clone()
                },
            ))
            .child(info_row(
                "付款方式",
                if row.method_name.trim().is_empty() {
                    "未记录（历史单据）".to_string()
                } else {
                    row.method_name.clone()
                },
            ))
            .child(info_row(
                "回收人",
                row.recycler.clone(),
            ))
            .child(info_row(
                "回收时间",
                fmt_time(&row.recycle_time),
            ))
            .child(info_row(
                "备注",
                row.remarks.clone(),
            ));
        if row.is_void() {
            body = body
                .child(
                    div()
                        .w_full()
                        .h(px(1.))
                        .bg(p.border)
                        .my(px(2.)),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            div().w(px(88.)).child(
                                Label::new("撤销时间")
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.danger),
                            ),
                        )
                        .child(
                            Label::new(fmt_time(&row.reversed_at))
                                .text_size(px(TEXT_BODY))
                                .text_color(p.danger),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            div().w(px(88.)).child(
                                Label::new("撤销原因")
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.danger),
                            ),
                        )
                        .child(
                            Label::new(if row.reverse_reason.trim().is_empty() {
                                "—".to_string()
                            } else {
                                row.reverse_reason.clone()
                            })
                            .text_size(px(TEXT_BODY))
                            .text_color(p.danger)
                            .flex_1()
                            .min_w(px(0.)),
                        ),
                );
        }
        let mut footer = h_flex().w_full().items_center().gap(px(8.));
        if !row.is_void() {
            let void_id = row.id.clone();
            footer = footer.child(
                Button::new("rec-detail-void")
                    .danger()
                    .label("撤销回收")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_recycle_void(&void_id, window, cx);
                    })),
            );
        }
        footer = footer.child(div().flex_1()).child(
            Button::new("rec-detail-close")
                .secondary()
                .label("关闭")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.finance.recycle_detail_id = None;
                    cx.notify();
                })),
        );
        let mut card = dialog_card(&p, 620., 720.).child(header);
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(
            div()
                .w_full()
                .max_h(px(440.))
                .overflow_scrollbar()
                .child(body),
        )
        .child(footer)
        .into_any_element()
    }

    pub(crate) fn recycle_void_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input(
            "rec_void_reason",
            "请输入撤销原因（必填）",
            "",
            false,
            window,
            cx,
        );
        let id = self.finance.recycle_void.clone().unwrap_or_default();
        let row = self
            .data
            .recycles
            .iter()
            .find(|r| r.id == id)
            .cloned();
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("撤销回收单")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("撤销会冲回库存并删除关联的回收支出")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-void-x")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.recycle_void = None;
                        cx.notify();
                    })),
            );
        let Some(row) = row else {
            let footer = h_flex().w_full().items_center().child(div().flex_1()).child(
                Button::new("rec-void-missing")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.recycle_void = None;
                        cx.notify();
                    })),
            );
            return dialog_card(&p, 460., 260.)
                .child(header)
                .child(
                    Label::new("回收单不存在或已被删除")
                        .text_size(px(TEXT_BODY))
                        .text_color(p.muted),
                )
                .child(footer)
                .into_any_element();
        };
        let warning = v_flex()
            .w_full()
            .gap(px(6.))
            .p(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(p.danger.opacity(0.25))
            .bg(p.danger.opacity(0.06))
            .child(
                Label::new(format!("确认撤销回收单 {}？", row.recycle_no))
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.danger),
            )
            .child(
                Label::new(format!(
                    "{} ×{} · 回收金额 {}",
                    row.part_name,
                    row.quantity,
                    fmt_money(row.total())
                ))
                .text_size(px(TEXT_AUX))
                .text_color(p.text),
            )
            .child(
                Label::new(
                    "撤销后将自动扣回入库数量、冲回库存金额，并删除对应的回收支出；原回收单保留并标记为「已撤销」。",
                )
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
            )
            .child(
                Label::new("若配件已被领用或销售导致库存不足，将无法撤销。")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(warning)
            .child(
                v_flex()
                    .w_full()
                    .gap(px(4.))
                    .child(
                        Label::new("撤销原因（必填）")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    )
                    .child(self.input_el("rec_void_reason")),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("rec-void-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.recycle_void = None;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("rec-void-confirm")
                    .danger()
                    .label("确认撤销")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let reason = this.text("rec_void_reason", cx).trim().to_string();
                        if reason.is_empty() {
                            this.toast.error("请填写撤销原因");
                            cx.notify();
                            return;
                        }
                        let recycle_id = id.clone();
                        this.with_auth(|a| Task::VoidRecycleOrder {
                            auth: a.clone(),
                            recycle_id,
                            reason,
                        });
                        this.finance.recycle_void = None;
                        cx.notify();
                    })),
            );
        let mut card = dialog_card(&p, 540., 620.).child(header);
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(body).child(footer).into_any_element()
    }
}
