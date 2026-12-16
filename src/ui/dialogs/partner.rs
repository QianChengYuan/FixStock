use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    pub(crate) fn customer_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let is_edit = self.partner.customer_edit_id.is_some();
        let title = if is_edit { "编辑客户" } else { "新建客户" };
        let subtitle = if is_edit { "修改客户资料" } else { "登记客户资料" };
        let mut body = v_flex().gap(px(10.));
        let fields = [
            ("姓名", "cust_name"),
            ("手机", "cust_phone"),
            ("客户类别", "cust_type"),
            ("客户等级", "cust_level"),
            ("联系人", "cust_contact"),
            ("邮箱", "cust_email"),
            ("地址", "cust_address"),
            ("备注", "cust_note"),
        ];
        for (label, key) in fields {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(70.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("cust-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.show_customer = false;
                        this.partner.customer_edit_id = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("cust-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let name = this.text("cust_name", cx).trim().to_string();
                        let phone = this.text("cust_phone", cx).trim().to_string();
                        if name.is_empty() || phone.is_empty() {
                            this.toast.message = Some("姓名与手机号必填".into());
                            cx.notify();
                            return;
                        }
                        if this
                            .data.customers
                            .iter()
                            .any(|c| c.phone.trim() == phone && Some(&c.id) != this.partner.customer_edit_id.as_ref())
                        {
                            this.toast.message = Some("该手机号已存在客户".into());
                            cx.notify();
                            return;
                        }
                        let draft = CustomerDraft {
                            name,
                            phone,
                            note: this.text("cust_note", cx),
                            category: this.text("cust_type", cx),
                            level: this.text("cust_level", cx),
                            contact_person: this.text("cust_contact", cx),
                            email: this.text("cust_email", cx),
                            address: this.text("cust_address", cx),
                        };
                        let edit_id = this.partner.customer_edit_id.clone();
                        this.partner.show_customer = false;
                        this.partner.customer_edit_id = None;
                        this.with_auth(|a| match edit_id {
                            Some(id) => Task::UpdateCustomer {
                                auth: a.clone(),
                                id,
                                draft,
                            },
                            None => Task::CreateCustomer {
                                auth: a.clone(),
                                draft,
                            },
                        });
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, title, subtitle, body, footer)
            .into_any_element()
    }

    pub(crate) fn customer_delete_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some((id, name)) = self.partner.customer_delete.clone() else {
            return div().into_any_element();
        };
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                Label::new(format!("确认删除客户「{}」？", name))
                    .text_size(px(14.))
                    .text_color(p.text),
            )
            .child(
                Label::new("删除后不可恢复；若该客户已有工单、销售单或回收单记录，将无法删除。")
                    .text_size(px(12.))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("cust-del-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.customer_delete = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("cust-del-confirm")
                    .danger()
                    .label("确认删除")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_auth(|a| Task::DeleteCustomer {
                            auth: a.clone(),
                            id: id.clone(),
                        });
                        this.partner.customer_delete = None;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "删除客户", "此操作不可撤销", body, footer)
            .into_any_element()
    }

    pub(crate) fn expense_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let kind = if self.finance.expense_kind { "income" } else { "expense" };
        let items: Vec<(String, String)> = self
            .dictionary.dicts
            .income_expense_items
            .iter()
            .filter(|(_, _, t)| t.as_str() == kind || t == "both")
            .map(|(id, name, _)| (id.clone(), name.clone()))
            .collect();
        let item_idx = if items.is_empty() {
            0
        } else {
            self.finance.expense_item_idx % items.len()
        };
        let item_label = items
            .get(item_idx)
            .map(|x| x.1.clone())
            .unwrap_or_else(|| "请选择项目".into());
        let methods = self.dictionary.dicts.payment_methods.clone();
        let method_idx = if methods.is_empty() {
            0
        } else {
            self.finance.expense_method_idx % methods.len()
        };
        let method_label = methods
            .get(method_idx)
            .map(|x| x.1.clone())
            .unwrap_or_else(|| "请选择方式".into());
        let stores = self.dictionary.dicts.stores.clone();
        let store_idx = if stores.is_empty() {
            0
        } else {
            self.finance.expense_store_idx % stores.len()
        };
        let store_label = stores
            .get(store_idx)
            .map(|x| x.1.clone())
            .unwrap_or_else(|| "请选择门店".into());
        let items_len = items.len();
        let methods_len = methods.len();
        let stores_len = stores.len();

        let mut body = v_flex().w_full().gap(px(10.));
        body = body
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("类型").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(cycle_button(
                        &p,
                        if self.finance.expense_kind { "收入" } else { "支出" },
                        cx.listener(|this, _, _, cx| {
                            this.finance.expense_kind = !this.finance.expense_kind;
                            this.finance.expense_item_idx = 0;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("收支项目").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(cycle_button(
                        &p,
                        item_label,
                        cx.listener(move |this, _, _, cx| {
                            if items_len > 0 {
                                let cur = this.finance.expense_item_idx % items_len;
                                this.finance.expense_item_idx = (cur + 1) % items_len;
                            }
                            cx.notify();
                        }),
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("收付款方式").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(cycle_button(
                        &p,
                        method_label,
                        cx.listener(move |this, _, _, cx| {
                            if methods_len > 0 {
                                let cur = this.finance.expense_method_idx % methods_len;
                                this.finance.expense_method_idx = (cur + 1) % methods_len;
                            }
                            cx.notify();
                        }),
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("门店").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(cycle_button(
                        &p,
                        store_label,
                        cx.listener(move |this, _, _, cx| {
                            if stores_len > 0 {
                                let cur = this.finance.expense_store_idx % stores_len;
                                this.finance.expense_store_idx = (cur + 1) % stores_len;
                            }
                            cx.notify();
                        }),
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("金额（元）").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el("exp_amount"))),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("备注").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el("exp_remarks"))),
            );

        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("expense-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_expense = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("expense-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let kind = if this.finance.expense_kind { "income" } else { "expense" }.to_string();
                        let items: Vec<(String, String)> = this
                            .dictionary.dicts
                            .income_expense_items
                            .iter()
                            .filter(|(_, _, t)| t.as_str() == kind.as_str() || t == "both")
                            .map(|(id, name, _)| (id.clone(), name.clone()))
                            .collect();
                        let item_id = if items.is_empty() {
                            String::new()
                        } else {
                            items[this.finance.expense_item_idx % items.len()].0.clone()
                        };
                        let method_id = if this.dictionary.dicts.payment_methods.is_empty() {
                            String::new()
                        } else {
                            this.dictionary.dicts.payment_methods
                                [this.finance.expense_method_idx % this.dictionary.dicts.payment_methods.len()]
                            .0
                            .clone()
                        };
                        let store_id = if this.dictionary.dicts.stores.is_empty() {
                            String::new()
                        } else {
                            this.dictionary.dicts.stores[this.finance.expense_store_idx % this.dictionary.dicts.stores.len()]
                                .0
                                .clone()
                        };
                        let amount = parse_money_cents(&this.text("exp_amount", cx)).unwrap_or(0);
                        let remarks = this.text("exp_remarks", cx);
                        if item_id.is_empty() {
                            this.toast.message = Some("请先配置收支项目".into());
                        } else if method_id.is_empty() {
                            this.toast.message = Some("请先配置收付款方式".into());
                        } else if store_id.is_empty() {
                            this.toast.message = Some("请先配置门店".into());
                        } else if amount <= 0 {
                            this.toast.message = Some("请输入大于 0 的金额".into());
                        } else {
                            this.with_auth(|a| Task::CreateIncomeExpense {
                                auth: a.clone(),
                                kind,
                                item_id,
                                amount,
                                method_id,
                                store_id,
                                remarks,
                            });
                            this.finance.show_expense = false;
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "登记收支", "记录日常收入或支出", body, footer)
            .into_any_element()
    }

    pub(crate) fn recycle_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let parts_len = self.data.parts.len();
        let part_idx = if parts_len == 0 {
            0
        } else {
            self.finance.recycle_part_idx % parts_len
        };
        let part_label = self
            .data.parts
            .get(part_idx)
            .map(|x| format!("{} {}", x.sku, x.name))
            .unwrap_or_else(|| "请选择回收配件".into());
        let mut body = v_flex().w_full().gap(px(10.));
        body = body.child(
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(Label::new("回收配件").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                .child(cycle_button(
                    &p,
                    part_label,
                    cx.listener(move |this, _, _, cx| {
                        if parts_len > 0 {
                            let cur = this.finance.recycle_part_idx % parts_len;
                            this.finance.recycle_part_idx = (cur + 1) % parts_len;
                        }
                        cx.notify();
                    }),
                )),
        );
        for (label, key) in [
            ("客户姓名", "rec_customer"),
            ("手机号", "rec_phone"),
            ("序列号 / IMEI", "rec_serial"),
            ("回收数量", "rec_qty"),
            ("回收单价（元）", "rec_price"),
            ("备注", "rec_remarks"),
        ] {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("recycle-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.finance.show_recycle = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("recycle-save")
                    .primary()
                    .label("保存并入库")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let part = if this.data.parts.is_empty() {
                            None
                        } else {
                            this.data.parts
                                .get(this.finance.recycle_part_idx % this.data.parts.len())
                                .cloned()
                        };
                        let customer_name = this.text("rec_customer", cx);
                        let phone = this.text("rec_phone", cx);
                        let serial_number = this.text("rec_serial", cx);
                        let qty = this.text("rec_qty", cx).parse::<i64>().unwrap_or(0);
                        let price = parse_money_cents(&this.text("rec_price", cx)).unwrap_or(0);
                        let remarks = this.text("rec_remarks", cx);
                        if let Some(part) = part {
                            if customer_name.trim().is_empty() || phone.trim().is_empty() {
                                this.toast.message = Some("回收客户姓名与手机号必填".into());
                            } else if qty <= 0 {
                                this.toast.message = Some("回收数量必须大于 0".into());
                            } else {
                                let part_id = part.id;
                                this.with_auth(|a| Task::CreateRecycleOrder {
                                    auth: a.clone(),
                                    customer_name,
                                    phone,
                                    serial_number,
                                    part_id,
                                    qty,
                                    price,
                                    remarks,
                                });
                                this.finance.show_recycle = false;
                            }
                        } else {
                            this.toast.message = Some("请先选择回收配件".into());
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "新建回收单", "回收旧机或配件并自动入库", body, footer)
            .into_any_element()
    }

    pub(crate) fn dictionary_add_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let sec = self.dictionary.dict_add_section;
        let editing = self.dictionary.dict_edit_id.is_some();
        let title = if editing {
            format!("编辑{}", dict_section_title(sec))
        } else {
            format!("添加{}", dict_section_title(sec))
        };
        let mut body = v_flex().w_full().gap(px(10.));
        body = body.child(
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(Label::new("名称").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                .child(div().flex_1().child(self.input_el("dict_name"))),
        );
        match sec {
            11 => {
                body = body.child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .child(Label::new("工时费（元）").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                        .child(div().flex_1().child(self.input_el("dict_value"))),
                );
            }
            13 => {
                let labels = ["收入", "支出", "通用"];
                let cur = labels[self.dictionary.dict_add_type_idx % labels.len()];
                body = body.child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .child(Label::new("类型").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                        .child(cycle_button(
                            &p,
                            cur,
                            cx.listener(|this, _, _, cx| {
                                this.dictionary.dict_add_type_idx = (this.dictionary.dict_add_type_idx + 1) % 3;
                                cx.notify();
                            }),
                        )),
                );
            }
            14 => {
                body = body.child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .child(Label::new("模板内容").text_size(px(12.)).text_color(p.muted).w(px(90.)))
                        .child(div().flex_1().child(self.input_el("dict_value"))),
                );
            }
            _ => {}
        }
        let edit_id = self.dictionary.dict_edit_id.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("dict-add-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.show_dict_add = false;
                        this.dictionary.dict_edit_id = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("dict-add-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let name = this.text("dict_name", cx).trim().to_string();
                        if name.is_empty() {
                            this.toast.message = Some("名称不能为空".into());
                            cx.notify();
                            return;
                        }
                        let value = match sec {
                            11 | 14 => this.text("dict_value", cx),
                            13 => match this.dictionary.dict_add_type_idx % 3 {
                                0 => "income",
                                1 => "expense",
                                _ => "both",
                            }
                            .to_string(),
                            _ => String::new(),
                        };
                        if sec == 11 && !value.trim().is_empty() {
                            let ok = parse_money_cents(&value).map(|v| v >= 0).unwrap_or(false);
                            if !ok {
                                this.toast.message = Some("工时费格式不正确".into());
                                cx.notify();
                                return;
                            }
                        }
                        if sec == 14 && value.trim().is_empty() {
                            this.toast.message = Some("请输入模板内容".into());
                            cx.notify();
                            return;
                        }
                        if let Some(id) = edit_id.clone() {
                            this.with_auth(|a| Task::UpdateDictionaryItem {
                                auth: a.clone(),
                                section: sec,
                                id: id.clone(),
                                name,
                                value,
                            });
                        } else {
                            this.with_auth(|a| Task::AddDictionaryItem {
                                auth: a.clone(),
                                section: sec,
                                name,
                                value,
                            });
                        }
                        this.dictionary.show_dict_add = false;
                        this.dictionary.dict_edit_id = None;
                        cx.notify();
                    })),
            );
        let subtitle = if editing {
            "修改内容将立即保存并刷新列表"
        } else {
            "新增内容将立即保存并刷新列表"
        };
        self.modal_frame(cx, &title, subtitle, body, footer)
            .into_any_element()
    }

    pub(crate) fn dictionary_delete_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some((sec, id, name)) = self.dictionary.dict_delete.clone() else {
            return div().into_any_element();
        };
        let label = dict_section_title(sec);
        let title = format!("删除{}", label);
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                Label::new(format!("确认删除{}「{}」？", label, name))
                    .text_size(px(14.))
                    .text_color(p.text),
            )
            .child(
                Label::new("删除后不可恢复；若该记录已被业务数据引用，将无法删除。")
                    .text_size(px(12.))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("dict-del-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.dict_delete = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("dict-del-confirm")
                    .danger()
                    .label("确认删除")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_auth(|a| Task::DeleteDictionaryItem {
                            auth: a.clone(),
                            section: sec,
                            id: id.clone(),
                        });
                        this.dictionary.dict_delete = None;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, &title, "此操作不可撤销", body, footer)
            .into_any_element()
    }
}
