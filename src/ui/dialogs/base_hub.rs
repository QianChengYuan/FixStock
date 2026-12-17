use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

fn cell_text(value: &str) -> String {
    if value.trim().is_empty() {
        "—".to_string()
    } else {
        value.to_string()
    }
}

/// 维修项目 / 维修机型的弹窗表格：分类已在左侧导航筛选，这里只保留业务列与操作列。
fn dict_hub_category_table(
    p: &Palette,
    sec: usize,
    rows: &[DictRow],
    show_category: bool,
    filtered: bool,
    cx: &mut gpui_kit::Context<App>,
) -> AnyElement {
    let mut body = v_flex().w_full().gap(px(2.));
    match sec {
        8 => {
            body = body.child(table_header(
                p,
                &["序号", "维修机型", "操作"],
                &[48., 0., 116.],
            ));
            for (i, row) in rows.iter().enumerate() {
                let name_cell = if show_category {
                    let brand = if row.category_name.trim().is_empty() {
                        "其他".to_string()
                    } else {
                        row.category_name.clone()
                    };
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(1.))
                        .child(
                            Label::new(row.name.clone())
                                .text_size(px(TEXT_BODY))
                                .text_color(p.text)
                                .w_full()
                                .truncate(),
                        )
                        .child(
                            Label::new(format!("品牌：{}", brand))
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .w_full()
                                .truncate(),
                        )
                        .into_any_element()
                } else {
                    text_cell(p, row.name.clone(), 0., p.text)
                };
                let cells = vec![
                    text_cell(p, (i + 1).to_string(), 48., p.muted),
                    name_cell,
                    dict_action_cell(p, sec, &row.id, &row.name, &row.value, row.type_idx, cx),
                ];
                body = body.child(table_row(p, cells, false));
            }
            if rows.is_empty() {
                let message = if filtered {
                    "该分类下暂无匹配的维修机型"
                } else {
                    "该分类下暂无维修机型，可点击左下角「＋ 新增维修机型」添加"
                };
                body = body.child(placeholder(p, message));
            }
        }
        11 => {
            body = body.child(table_header(
                p,
                &["序号", "维修项目", "工时费", "操作"],
                &[48., 0., 84., 116.],
            ));
            for (i, row) in rows.iter().enumerate() {
                let money = fmt_money(parse_money_cents(&row.value).unwrap_or(0));
                let name_cell = if show_category {
                    let category = if row.category_name.trim().is_empty() {
                        "未分类".to_string()
                    } else {
                        row.category_name.clone()
                    };
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(1.))
                        .child(
                            Label::new(row.name.clone())
                                .text_size(px(TEXT_BODY))
                                .text_color(p.text)
                                .w_full()
                                .truncate(),
                        )
                        .child(
                            Label::new(format!("分类：{}", category))
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .w_full()
                                .truncate(),
                        )
                        .into_any_element()
                } else {
                    text_cell(p, row.name.clone(), 0., p.text)
                };
                let cells = vec![
                    text_cell(p, (i + 1).to_string(), 48., p.muted),
                    name_cell,
                    text_cell(p, money, 84., p.text),
                    dict_action_cell(p, sec, &row.id, &row.name, &row.value, row.type_idx, cx),
                ];
                body = body.child(table_row(p, cells, false));
            }
            if rows.is_empty() {
                let message = if filtered {
                    "该分类下暂无匹配的维修项目"
                } else {
                    "该分类下暂无维修项目，可点击左下角「＋ 新增维修项目」添加"
                };
                body = body.child(placeholder(p, message));
            }
        }
        _ => {}
    }
    body.into_any_element()
}

impl App {
    /// 维修项目（11）/ 维修机型（8）的分类导航弹窗正文：左侧分类，右侧关键词筛选后的表格。
    fn base_hub_category_body(
        &mut self,
        sec: usize,
        keyword: &str,
        p: &Palette,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        const MAX_ROWS: usize = 200;
        let (cats, matched, rows, cat_idx) = {
            let d = &self.dictionary.dicts;
            let recent = self
                .dictionary
                .dict_recent_category
                .as_ref()
                .filter(|(s, _)| *s == sec)
                .map(|(_, name)| name.as_str());
            let cats = dict_categories(sec, d, recent);
            let cat_idx = self
                .dictionary
                .dict_category
                .min(cats.len().saturating_sub(1));
            self.dictionary.dict_category = cat_idx;
            // 只构造当前预览需要的行，其余记录仅参与计数，避免克隆全部机型。
            let (matched, rows) =
                dict_detail_rows_window(sec, d, keyword, cat_idx, &cats, 0, MAX_ROWS);
            (cats, matched, rows, cat_idx)
        };
        let shown = rows.len();
        let current = if cat_idx == 0 {
            "全部".to_string()
        } else {
            cats.get(cat_idx)
                .map(|(n, _)| n.clone())
                .unwrap_or_default()
        };

        let mut tree = v_flex().w_full().gap(px(2.));
        for (i, (name, count)) in cats.iter().enumerate() {
            let active = i == cat_idx;
            let display = if i == 0 {
                "全部".to_string()
            } else {
                name.clone()
            };
            tree = tree.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_1))
                    .h(px(30.))
                    .px(px(SPACE_2))
                    .rounded(px(RADIUS_CONTROL))
                    .bg(if active { p.soft } else { p.bg })
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.dictionary.dict_category = i;
                            this.dictionary.dict_page = 0;
                            this.dictionary.dict_selected_id = None;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().flex_1().min_w(px(0.)).overflow_hidden().child(
                            Label::new(display)
                                .text_size(px(TEXT_AUX))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active { p.primary } else { p.text })
                                .truncate(),
                        ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Label::new(count.to_string())
                                .text_size(px(TEXT_MICRO))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active { p.primary } else { p.muted }),
                        ),
                    ),
            );
        }
        let mut sidebar = v_flex()
            .w(px(168.))
            .h_full()
            .flex_shrink_0()
            .rounded(px(12.))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .p(px(SPACE_2))
            .gap(px(SPACE_1))
            .child(
                h_flex()
                    .w_full()
                    .h(px(26.))
                    .px(px(SPACE_2))
                    .items_center()
                    .justify_between()
                    .child(
                        Label::new(if sec == 8 { "品牌" } else { "分类" })
                            .text_size(px(TEXT_MICRO))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted),
                    )
                    .child(
                        Label::new(format!(
                            "{} {}",
                            cats.len().saturating_sub(1),
                            if sec == 8 { "个" } else { "类" }
                        ))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_scrollbar()
                    .child(tree),
            );
        if sec == 8 || sec == 11 {
            let (button_id, label, add_section) = if sec == 8 {
                ("hub-new-model-brand", "＋ 新建品牌", 16)
            } else {
                ("hub-new-rp-cat", "＋ 新建分类", 10)
            };
            sidebar = sidebar.child(
                Button::new(button_id)
                    .secondary()
                    .small()
                    .w_full()
                    .label(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.prepare_dict_add_form(add_section, window, cx);
                        cx.notify();
                    })),
            );
        }

        let search = div().w(px(220.)).child(self.input_el("dict_kw"));
        let summary = Label::new(format!("{} · {} 项", current, matched))
            .text_size(px(TEXT_AUX))
            .text_color(p.muted);
        let mut right = v_flex()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .gap(px(SPACE_2))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(SPACE_2))
                    .child(search)
                    .child(summary),
            );
        if matched > shown {
            right = right.child(
                Label::new(format!("当前显示前 {} 项，请输入关键词缩小范围", shown))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        }
        right = right.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_scrollbar()
                .child(dict_hub_category_table(
                    p,
                    sec,
                    &rows,
                    cat_idx == 0,
                    !keyword.trim().is_empty(),
                    cx,
                )),
        );

        h_flex()
            .w_full()
            .h(px(420.))
            .items_stretch()
            .gap(px(SPACE_3))
            .child(sidebar)
            .child(right)
            .into_any_element()
    }

    /// 基础资料首页分类弹窗：在对话框内完成该类资料的查询、新增、修改与删除。
    pub(crate) fn base_hub_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(hub) = self.dictionary.dict_hub else {
            return div().into_any_element();
        };
        let title = hub.title();
        let subtitle = hub.subtitle();

        if let Some(sec) = hub.dict_section() {
            let kw = self.text("dict_kw", cx);
            let count = dict_count(&self.dictionary.dicts, sec);
            let add_label = if hub == DictHub::FundsAccount {
                "＋ 新增收付款方式".to_string()
            } else {
                format!("＋ 新增{}", dict_section_title(sec))
            };
            let body = if sec == 8 || sec == 11 {
                self.base_hub_category_body(sec, &kw, &p, cx)
            } else {
                let search = div().w(px(240.)).child(self.input_el("dict_kw"));
                let table = dict_section_table(&p, sec, &self.dictionary.dicts, &kw, 200, cx);
                v_flex()
                    .w_full()
                    .gap(px(SPACE_3))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(search)
                            .child(
                                Label::new(if hub == DictHub::FundsAccount {
                                    format!("共 {} 个收付款方式", count)
                                } else {
                                    format!("共 {} 项", count)
                                })
                                .text_size(px(TEXT_AUX))
                                .text_color(p.muted),
                            ),
                    )
                    .child(table)
                    .into_any_element()
            };

            let footer = h_flex()
                .w_full()
                .items_center()
                .gap(px(SPACE_2))
                .child(
                    Button::new(format!("hub-add-{}", sec))
                        .primary()
                        .label(add_label)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.prepare_dict_add_form(sec, window, cx);
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    Button::new("hub-close")
                        .secondary()
                        .label("关闭")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dictionary.dict_hub = None;
                            cx.notify();
                        })),
                );
            return self.modal_frame(cx, title, subtitle, body, footer).into_any_element();
        }

        if hub == DictHub::Customers {
            let total = self.data.customers.len();
            let mut table = v_flex().w_full().gap(px(2.));
            table = table.child(table_header(
                &p,
                &["姓名", "手机号", "类别", "等级", "操作"],
                &[0., 110., 80., 80., 116.],
            ));
            for c in &self.data.customers {
                let edit_id = c.id.clone();
                let edit_name = c.name.clone();
                let edit_phone = c.phone.clone();
                let edit_category = c.category.clone();
                let edit_level = c.level.clone();
                let edit_contact = c.contact_person.clone();
                let edit_email = c.email.clone();
                let edit_address = c.address.clone();
                let edit_note = c.note.clone();
                let del_id = c.id.clone();
                let del_name = c.name.clone();
                table = table.child(table_row(
                    &p,
                    vec![
                        text_cell(&p, cell_text(&c.name), 0., p.text),
                        text_cell(
                            &p,
                            cell_text(&c.phone),
                            110.,
                            if c.phone.trim().is_empty() { p.muted } else { p.primary },
                        ),
                        text_cell(&p, cell_text(&c.category), 80., p.muted),
                        text_cell(&p, cell_text(&c.level), 80., p.muted),
                        div()
                            .w(px(116.))
                            .flex_shrink_0()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        Button::new(format!("hub-cust-edit-{}", c.id))
                                            .info()
                                            .small()
                                            .label("编辑")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.partner.customer_edit_id = Some(edit_id.clone());
                                                this.set_text("cust_name", &edit_name, window, cx);
                                                this.set_text("cust_phone", &edit_phone, window, cx);
                                                this.set_text(
                                                    "cust_type",
                                                    if edit_category.trim().is_empty() {
                                                        "个人客户"
                                                    } else {
                                                        &edit_category
                                                    },
                                                    window,
                                                    cx,
                                                );
                                                this.set_text(
                                                    "cust_level",
                                                    if edit_level.trim().is_empty() {
                                                        "普通客户"
                                                    } else {
                                                        &edit_level
                                                    },
                                                    window,
                                                    cx,
                                                );
                                                this.set_text("cust_contact", &edit_contact, window, cx);
                                                this.set_text("cust_email", &edit_email, window, cx);
                                                this.set_text("cust_address", &edit_address, window, cx);
                                                this.set_text("cust_note", &edit_note, window, cx);
                                                this.partner.show_customer = true;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new(format!("hub-cust-del-{}", c.id))
                                            .danger()
                                            .small()
                                            .label("删除")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.partner.customer_delete =
                                                    Some((del_id.clone(), del_name.clone()));
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .into_any_element(),
                    ],
                    false,
                ));
            }
            if total == 0 {
                table = table.child(placeholder(&p, "暂无客户资料，点击左下角「＋ 新增客户」添加"));
            }
            let body = v_flex()
                .w_full()
                .gap(px(SPACE_3))
                .child(
                    Label::new(format!("共 {} 位客户", total))
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted),
                )
                .child(table)
                .into_any_element();
            let footer = h_flex()
                .w_full()
                .items_center()
                .gap(px(SPACE_2))
                .child(
                    Button::new("hub-add-customer")
                        .primary()
                        .label("＋ 新增客户")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.partner.customer_edit_id = None;
                            this.set_text("cust_name", "", window, cx);
                            this.set_text("cust_phone", "", window, cx);
                            this.set_text("cust_type", "个人客户", window, cx);
                            this.set_text("cust_level", "普通客户", window, cx);
                            this.set_text("cust_contact", "", window, cx);
                            this.set_text("cust_email", "", window, cx);
                            this.set_text("cust_address", "", window, cx);
                            this.set_text("cust_note", "", window, cx);
                            this.partner.show_customer = true;
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    Button::new("hub-close")
                        .secondary()
                        .label("关闭")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dictionary.dict_hub = None;
                            cx.notify();
                        })),
                );
            return self.modal_frame(cx, title, subtitle, body, footer).into_any_element();
        }

        // 供应商列表
        let total = self.data.suppliers.len();
        let mut table = v_flex().w_full().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["供应商名称", "类别", "联系人", "电话", "操作"],
            &[0., 90., 90., 120., 116.],
        ));
        for s in &self.data.suppliers {
            let edit_id = s.id.clone();
            let edit_name = s.name.clone();
            let edit_cat = s.category.clone();
            let edit_contact = s.contact_person.clone();
            let edit_phone = s.phone.clone();
            let edit_address = s.address.clone();
            let edit_note = s.note.clone();
            let del_id = s.id.clone();
            let del_name = s.name.clone();
            table = table.child(table_row(
                &p,
                vec![
                    text_cell(&p, cell_text(&s.name), 0., p.text),
                    text_cell(&p, cell_text(&s.category), 90., p.muted),
                    text_cell(&p, cell_text(&s.contact_person), 90., p.muted),
                    text_cell(
                        &p,
                        cell_text(&s.phone),
                        120.,
                        if s.phone.trim().is_empty() { p.muted } else { p.primary },
                    ),
                    div()
                        .w(px(116.))
                        .flex_shrink_0()
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    Button::new(format!("hub-sup-edit-{}", s.id))
                                        .info()
                                        .small()
                                        .label("编辑")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.partner.supplier_edit_id = Some(edit_id.clone());
                                            this.partner.supplier_category = if edit_cat.trim().is_empty() {
                                                "其他".to_string()
                                            } else {
                                                edit_cat.clone()
                                            };
                                            this.partner.supplier_cat_open = false;
                                            this.set_text("sup_name", &edit_name, window, cx);
                                            this.set_text("sup_contact", &edit_contact, window, cx);
                                            this.set_text("sup_phone", &edit_phone, window, cx);
                                            this.set_text("sup_address", &edit_address, window, cx);
                                            this.set_text("sup_note", &edit_note, window, cx);
                                            this.partner.show_supplier_form = true;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new(format!("hub-sup-del-{}", s.id))
                                        .danger()
                                        .small()
                                        .label("删除")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.partner.supplier_delete =
                                                Some((del_id.clone(), del_name.clone()));
                                            cx.notify();
                                        })),
                                ),
                        )
                        .into_any_element(),
                ],
                false,
            ));
        }
        if total == 0 {
            table = table.child(placeholder(&p, "暂无供应商资料，点击左下角「＋ 新增供应商」添加"));
        }
        let body = v_flex()
            .w_full()
            .gap(px(SPACE_3))
            .child(
                Label::new(format!("共 {} 家供应商", total))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(table)
            .into_any_element();
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(SPACE_2))
            .child(
                Button::new("hub-add-supplier")
                    .primary()
                    .label("＋ 新增供应商")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.partner.supplier_edit_id = None;
                        this.partner.supplier_category = "其他".into();
                        this.partner.supplier_cat_open = false;
                        this.set_text("sup_name", "", window, cx);
                        this.set_text("sup_contact", "", window, cx);
                        this.set_text("sup_phone", "", window, cx);
                        this.set_text("sup_address", "", window, cx);
                        this.set_text("sup_note", "", window, cx);
                        this.partner.show_supplier_form = true;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("hub-close")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.dict_hub = None;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, title, subtitle, body, footer).into_any_element()
    }
}
