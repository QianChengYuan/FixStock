use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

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
                    .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted).w(px(70.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("cust-cancel")
                    .secondary()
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
                            this.toast.error("姓名与手机号必填");
                            cx.notify();
                            return;
                        }
                        if this
                            .data.customers
                            .iter()
                            .any(|c| c.phone.trim() == phone && Some(&c.id) != this.partner.customer_edit_id.as_ref())
                        {
                            this.toast.error("该手机号已存在客户");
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
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("cust-del-cancel")
                    .secondary()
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
                    .child(Label::new("类型").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .child(Label::new("收支项目").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .child(Label::new("收付款方式").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .child(Label::new("门店").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .child(Label::new("金额（元）").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el("exp_amount"))),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new("备注").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el("exp_remarks"))),
            );

        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("expense-cancel")
                    .secondary()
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
                            this.toast.error("请先配置收支项目");
                        } else if method_id.is_empty() {
                            this.toast.error("请先配置收付款方式");
                        } else if store_id.is_empty() {
                            this.toast.error("请先配置门店");
                        } else if amount <= 0 {
                            this.toast.error("请输入大于 0 的金额");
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
                .child(Label::new("回收配件").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("recycle-cancel")
                    .secondary()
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
                                this.toast.error("回收客户姓名与手机号必填");
                            } else if qty <= 0 {
                                this.toast.error("回收数量必须大于 0");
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
                            this.toast.error("请先选择回收配件");
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "新建回收单", "回收旧机或配件并自动入库", body, footer)
            .into_any_element()
    }

    /// 打开基础资料的新增表单：清空旧输入；在分类弹窗内新增时自动带入当前分类 / 品牌。
    pub(crate) fn prepare_dict_add_form(
        &mut self,
        sec: usize,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.dictionary.dict_add_section = sec;
        self.dictionary.dict_edit_id = None;
        self.dictionary.dict_add_type_idx = 0;
        self.dictionary.dict_rp_cat_open = false;
        self.dictionary.dict_new_cat_open = false;
        self.dictionary.dict_rp_category.clear();
        self.set_text("dict_new_cat", "", window, cx);
        self.set_text("dict_name", "", window, cx);
        self.set_text("dict_value", "", window, cx);
        if sec == 11 {
            let recent = self
                .dictionary
                .dict_recent_category
                .as_ref()
                .filter(|(s, _)| *s == 11)
                .map(|(_, name)| name.clone());
            let cats = dict_categories(11, &self.dictionary.dicts, recent.as_deref());
            let idx = self.dictionary.dict_category.min(cats.len().saturating_sub(1));
            if idx > 0 {
                if let Some((name, _)) = cats.get(idx) {
                    if self
                        .dictionary
                        .dicts
                        .repair_project_categories
                        .iter()
                        .any(|(_, n)| n == name)
                    {
                        self.dictionary.dict_rp_category = name.clone();
                    }
                }
            }
        } else if sec == 8 {
            let recent = self
                .dictionary
                .dict_recent_category
                .as_ref()
                .filter(|(s, _)| *s == 8)
                .map(|(_, name)| name.clone());
            let cats = dict_categories(8, &self.dictionary.dicts, recent.as_deref());
            let idx = self.dictionary.dict_category.min(cats.len().saturating_sub(1));
            if idx > 0 {
                if let Some((name, _)) = cats.get(idx) {
                    let exists = self
                        .dictionary
                        .dicts
                        .repair_model_brands
                        .iter()
                        .any(|(_, n)| n == name)
                        || self
                            .dictionary
                            .dicts
                            .product_model_brands
                            .iter()
                            .any(|(_, b)| b == name);
                    if exists {
                        self.dictionary.dict_rp_category = name.clone();
                    }
                }
            }
        }
        self.dictionary.show_dict_add = true;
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
                .child(Label::new("名称").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                .child(div().flex_1().child(self.input_el("dict_name"))),
        );
        match sec {
            8 | 11 => {
                let is_model = sec == 8;
                let rp_cat_value = self.dictionary.dict_rp_category.clone();
                let recent_brand = self
                    .dictionary
                    .dict_recent_category
                    .as_ref()
                    .filter(|(s, _)| *s == 8)
                    .map(|(_, name)| name.clone());
                let rp_options: Vec<String> = if is_model {
                    dict_categories(8, &self.dictionary.dicts, recent_brand.as_deref())
                        .into_iter()
                        .skip(1)
                        .map(|(n, _)| n)
                        .collect()
                } else {
                    self.dictionary
                        .dicts
                        .repair_project_categories
                        .iter()
                        .map(|(_, n)| n.clone())
                        .collect()
                };
                let rp_open = self.dictionary.dict_rp_cat_open;
                let selector = self.dict_select_field(
                    &p,
                    "rp_cat",
                    &rp_cat_value,
                    if is_model {
                        "请选择机型品牌"
                    } else {
                        "请选择维修项目分类"
                    },
                    rp_options,
                    rp_open,
                    cx,
                );
                body = body.child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            h_flex()
                                .h(px(36.))
                                .items_center()
                                .child(
                                    Label::new(if is_model { "机型品牌" } else { "项目分类" })
                                        .text_size(px(TEXT_AUX))
                                        .text_color(p.muted)
                                        .w(px(90.)),
                                ),
                        )
                        .child(div().flex_1().min_w(px(0.)).child(selector))
                        .child(
                            h_flex().h(px(36.)).items_center().child(
                                Button::new("dict-new-cat-toggle")
                                    .secondary()
                                    .small()
                                    .label(if is_model { "＋ 新建品牌" } else { "＋ 新建分类" })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let opening = !this.dictionary.dict_new_cat_open;
                                        this.dictionary.dict_new_cat_open = opening;
                                        this.dictionary.dict_rp_cat_open = false;
                                        if opening {
                                            this.set_text("dict_new_cat", "", window, cx);
                                            this.set_input_placeholder(
                                                "dict_new_cat",
                                                if is_model { "输入新品牌名称" } else { "输入新分类名称" },
                                                window,
                                                cx,
                                            );
                                        }
                                        cx.notify();
                                    })),
                            ),
                        ),
                );
                if self.dictionary.dict_new_cat_open {
                    body = body.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                Label::new(if is_model { "新建品牌" } else { "新建分类" })
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted)
                                    .w(px(90.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(self.input_el("dict_new_cat")),
                            )
                            .child(
                                Button::new("dict-new-cat-create")
                                    .info()
                                    .small()
                                    .label("创建并使用")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let name = this.text("dict_new_cat", cx).trim().to_string();
                                        if name.is_empty() {
                                            this.toast.error(if is_model {
                                                "请输入品牌名称"
                                            } else {
                                                "请输入分类名称"
                                            });
                                            cx.notify();
                                            return;
                                        }
                                        let duplicate = if is_model {
                                            this.dictionary
                                                .dicts
                                                .repair_model_brands
                                                .iter()
                                                .any(|(_, n)| n == &name)
                                                || this
                                                    .dictionary
                                                    .dicts
                                                    .product_model_brands
                                                    .iter()
                                                    .any(|(_, b)| b == &name)
                                        } else {
                                            this.dictionary
                                                .dicts
                                                .repair_project_categories
                                                .iter()
                                                .any(|(_, n)| n == &name)
                                        };
                                        if duplicate {
                                            this.toast.error(if is_model {
                                                "该品牌已存在"
                                            } else {
                                                "该分类已存在"
                                            });
                                            cx.notify();
                                            return;
                                        }
                                        this.with_auth(|a| Task::AddDictionaryItem {
                                            auth: a.clone(),
                                            section: if is_model { 16 } else { 10 },
                                            name: name.clone(),
                                            value: String::new(),
                                            category_id: String::new(),
                                        });
                                        let created = if is_model {
                                            this.dictionary
                                                .dicts
                                                .repair_model_brands
                                                .iter()
                                                .any(|(_, n)| n == &name)
                                                || this
                                                    .dictionary
                                                    .dicts
                                                    .product_model_brands
                                                    .iter()
                                                    .any(|(_, b)| b == &name)
                                        } else {
                                            this.dictionary
                                                .dicts
                                                .repair_project_categories
                                                .iter()
                                                .any(|(_, n)| n == &name)
                                        };
                                        if created {
                                            this.dictionary.dict_recent_category = Some((
                                                if is_model { 8 } else { 11 },
                                                name.clone(),
                                            ));
                                            this.dictionary.dict_rp_category = name;
                                            this.dictionary.dict_new_cat_open = false;
                                            this.set_text("dict_new_cat", "", window, cx);
                                            this.toast.success(if is_model {
                                                "品牌已创建并选中"
                                            } else {
                                                "分类已创建并选中"
                                            });
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("dict-new-cat-cancel")
                                    .secondary()
                                    .small()
                                    .label("取消")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.dictionary.dict_new_cat_open = false;
                                        this.set_text("dict_new_cat", "", window, cx);
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                if !is_model {
                    body = body.child(
                        h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(Label::new("工时费（元）").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                            .child(div().flex_1().child(self.input_el("dict_value"))),
                    );
                }
            }
            13 => {
                let labels = ["收入", "支出", "通用"];
                let cur = labels[self.dictionary.dict_add_type_idx % labels.len()];
                body = body.child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .child(Label::new("类型").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                        .child(Label::new("模板内容").text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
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
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.show_dict_add = false;
                        this.dictionary.dict_edit_id = None;
                        this.dictionary.dict_rp_cat_open = false;
                        this.dictionary.dict_new_cat_open = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("dict-add-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let name = this.text("dict_name", cx).trim().to_string();
                        if name.is_empty() {
                            this.toast.error("名称不能为空");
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
                                this.toast.error("工时费格式不正确");
                                cx.notify();
                                return;
                            }
                        }
                        if sec == 14 && value.trim().is_empty() {
                            this.toast.error("请输入模板内容");
                            cx.notify();
                            return;
                        }
                        if sec == 10
                            && !editing
                            && this
                                .dictionary
                                .dicts
                                .repair_project_categories
                                .iter()
                                .any(|(_, n)| n == &name)
                        {
                            this.toast.error("该分类已存在");
                            cx.notify();
                            return;
                        }
                        let category_id = if sec == 11 {
                            let selected = this.dictionary.dict_rp_category.trim().to_string();
                            if selected.is_empty() {
                                this.toast.error("请选择维修项目分类");
                                cx.notify();
                                return;
                            }
                            let found = this
                                .dictionary
                                .dicts
                                .repair_project_categories
                                .iter()
                                .find(|(_, n)| n == &selected)
                                .map(|(id, _)| id.clone());
                            match found {
                                Some(id) => id,
                                None => {
                                    this.toast.error("所选维修项目分类不存在，请重新选择");
                                    cx.notify();
                                    return;
                                }
                            }
                        } else if sec == 8 {
                            let selected = this.dictionary.dict_rp_category.trim().to_string();
                            if selected.is_empty() {
                                this.toast.error("请选择机型品牌");
                                cx.notify();
                                return;
                            }
                            let available = selected == "其他"
                                || this
                                    .dictionary
                                    .dicts
                                    .repair_model_brands
                                    .iter()
                                    .any(|(_, n)| n == &selected)
                                || this
                                    .dictionary
                                    .dicts
                                    .product_model_brands
                                    .iter()
                                    .any(|(_, b)| b == &selected);
                            if !available {
                                this.toast.error("所选机型品牌不存在，请重新选择");
                                cx.notify();
                                return;
                            }
                            selected
                        } else {
                            String::new()
                        };
                        if let Some(id) = edit_id.clone() {
                            this.with_auth(|a| Task::UpdateDictionaryItem {
                                auth: a.clone(),
                                section: sec,
                                id: id.clone(),
                                name: name.clone(),
                                value,
                                category_id: category_id.clone(),
                            });
                        } else {
                            this.with_auth(|a| Task::AddDictionaryItem {
                                auth: a.clone(),
                                section: sec,
                                name: name.clone(),
                                value,
                                category_id: category_id.clone(),
                            });
                        }
                        if !editing && sec == 16 {
                            this.dictionary.dict_recent_category = Some((8, name.clone()));
                        } else if !editing && sec == 10 {
                            this.dictionary.dict_recent_category = Some((11, name.clone()));
                        }
                        let recent_pin = this.dictionary.dict_recent_category.clone();
                        if sec == 10 {
                            let recent = recent_pin
                                .as_ref()
                                .filter(|(s, _)| *s == 11)
                                .map(|(_, n)| n.as_str());
                            let target = dict_categories(11, &this.dictionary.dicts, recent)
                                .iter()
                                .position(|(n, _)| n == &name);
                            if let Some(idx) = target {
                                this.dictionary.dict_category = idx;
                                this.dictionary.dict_page = 0;
                                this.dictionary.dict_selected_id = None;
                            }
                        } else if sec == 11 {
                            let cat_name = this
                                .dictionary
                                .dicts
                                .repair_project_categories
                                .iter()
                                .find(|(id, _)| id == &category_id)
                                        .map(|(_, n)| n.clone())
                                        .unwrap_or_default();
                            let recent = recent_pin
                                .as_ref()
                                .filter(|(s, _)| *s == 11)
                                .map(|(_, n)| n.as_str());
                            let target = dict_categories(11, &this.dictionary.dicts, recent)
                                .iter()
                                .position(|(n, _)| n == &cat_name);
                            if let Some(idx) = target {
                                this.dictionary.dict_category = idx;
                            }
                            this.dictionary.dict_page = 0;
                            this.dictionary.dict_selected_id = None;
                            this.set_text("dict_kw", "", window, cx);
                        } else if sec == 8 || sec == 16 {
                            let brand_name = if sec == 16 {
                                name.clone()
                            } else {
                                category_id.clone()
                            };
                            let recent = recent_pin
                                .as_ref()
                                .filter(|(s, _)| *s == 8)
                                .map(|(_, n)| n.as_str());
                            let target = dict_categories(8, &this.dictionary.dicts, recent)
                                .iter()
                                .position(|(n, _)| n == &brand_name);
                            if let Some(idx) = target {
                                this.dictionary.dict_category = idx;
                            }
                            this.dictionary.dict_page = 0;
                            this.dictionary.dict_selected_id = None;
                            this.set_text("dict_kw", "", window, cx);
                        }
                        this.dictionary.show_dict_add = false;
                        this.dictionary.dict_edit_id = None;
                        this.dictionary.dict_rp_cat_open = false;
                        this.dictionary.dict_new_cat_open = false;
                        cx.notify();
                    })),
            );
        let subtitle = if sec == 11 && !editing {
            "新增项目会归入所选分类，保存后立即刷新列表"
        } else if sec == 8 && !editing {
            "新增机型会归入所选品牌，保存后立即刷新列表"
        } else if sec == 16 && !editing {
            "创建后即可在新增机型时选择该品牌"
        } else if editing {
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
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("dict-del-cancel")
                    .secondary()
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
