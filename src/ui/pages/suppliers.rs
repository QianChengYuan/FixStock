use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- suppliers ----------------------------------------------------------

    pub(crate) fn suppliers_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        if self.partner.sup_kw_sub.is_none() {
            if let Some(state) = self.inputs.get("sup_kw").cloned() {
                let sub = cx.subscribe(
                    &state,
                    |_this: &mut App, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    },
                );
                self.partner.sup_kw_sub = Some(sub);
            }
        }
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "供应商管理", "供应商资料、联系人与分类"))
            .child(div().flex_1())
            .child(
                Button::new("sup-new")
                    .primary()
                    .label("＋ 新建供应商")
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
            );

        let total = self.data.suppliers.len();
        let manufacturer = self
            .data.suppliers
            .iter()
            .filter(|s| s.category.contains("厂商"))
            .count();
        let wholesale = self
            .data.suppliers
            .iter()
            .filter(|s| s.category.contains("批发"))
            .count();
        let other = total.saturating_sub(manufacturer + wholesale);
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "供应商总数", &total.to_string(), p.primary, &[]))
            .child(kpi_card(&p, "配件厂商", &manufacturer.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "配件批发商", &wholesale.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "其他供应商", &other.to_string(), p.success, &[]));

        let keyword = self.text("sup_kw", cx).trim().to_lowercase();
        let filtered: Vec<&SupplierRow> = self
            .data.suppliers
            .iter()
            .filter(|s| {
                keyword.is_empty()
                    || s.name.to_lowercase().contains(&keyword)
                    || s.phone.to_lowercase().contains(&keyword)
                    || s.contact_person.to_lowercase().contains(&keyword)
                    || s.category.to_lowercase().contains(&keyword)
                    || s.address.to_lowercase().contains(&keyword)
                    || s.note.to_lowercase().contains(&keyword)
            })
            .collect();

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["供应商名称", "类别", "联系人", "电话", "地址", "备注", "操作"],
            &[0., 82., 88., 110., 0., 0., 120.],
        ));
        for s in &filtered {
            let edit_id = s.id.clone();
            let del_id = s.id.clone();
            let del_name = s.name.clone();
            let edit_name = s.name.clone();
            let edit_cat = s.category.clone();
            let edit_contact = s.contact_person.clone();
            let edit_phone = s.phone.clone();
            let edit_address = s.address.clone();
            let edit_note = s.note.clone();
            let cells = vec![
                text_cell(&p, s.name.clone(), 0., p.text),
                text_cell(
                    &p,
                    if s.category.trim().is_empty() { "—".into() } else { s.category.clone() },
                    82.,
                    p.muted,
                ),
                text_cell(
                    &p,
                    if s.contact_person.trim().is_empty() { "—".into() } else { s.contact_person.clone() },
                    88.,
                    p.muted,
                ),
                text_cell(
                    &p,
                    if s.phone.trim().is_empty() { "—".into() } else { s.phone.clone() },
                    110.,
                    p.primary,
                ),
                text_cell(
                    &p,
                    if s.address.trim().is_empty() { "—".into() } else { s.address.clone() },
                    0.,
                    p.muted,
                ),
                text_cell(
                    &p,
                    if s.note.trim().is_empty() { "—".into() } else { s.note.clone() },
                    0.,
                    p.muted,
                ),
                div()
                    .w(px(120.))
                    .flex_shrink_0()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                Button::new(format!("edit-sup-{}", s.id))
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
                                Button::new(format!("del-sup-{}", s.id))
                                    .danger()
                                    .small()
                                    .label("删除")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.partner.supplier_delete = Some((del_id.clone(), del_name.clone()));
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if filtered.is_empty() {
            table = table.child(placeholder(
                &p,
                if self.data.suppliers.is_empty() {
                    "暂无供应商资料，点击右上角「＋ 新建供应商」添加"
                } else {
                    "暂无符合条件的供应商"
                },
            ));
        }

        let table_panel = panel(
            &p,
            "供应商列表",
            v_flex()
                .w_full()
                .gap(px(8.))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .child(div().w(px(260.)).child(self.input_el("sup_kw")))
                        .child(
                            Label::new(format!("共 {} 家", filtered.len()))
                                .text_size(px(12.))
                                .text_color(p.muted),
                        ),
                )
                .child(table_scroll(table)),
        );

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(table_panel)
    }

    pub(crate) fn supplier_form_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let is_edit = self.partner.supplier_edit_id.is_some();
        let title = if is_edit { "编辑供应商" } else { "新建供应商" };
        let field_row = |label: &str, control: AnyElement| -> AnyElement {
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(80.)))
                .child(div().flex_1().min_w(px(0.)).child(control))
                .into_any_element()
        };
        let mut body = v_flex().w_full().gap(px(10.));
        body = body.child(field_row("名称", self.input_el("sup_name")));
        let options: Vec<String> = self
            .dictionary.dicts
            .supplier_categories
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let cat_value = self.partner.supplier_category.clone();
        let cat_open = self.partner.supplier_cat_open;
        let cat_control = self.dict_select_field(
            &p,
            "supplier",
            &cat_value,
            "请选择类别",
            options,
            cat_open,
            cx,
        );
        body = body.child(field_row("类别", cat_control));
        for (label, key) in [
            ("联系人", "sup_contact"),
            ("电话", "sup_phone"),
            ("地址", "sup_address"),
            ("备注", "sup_note"),
        ] {
            body = body.child(field_row(label, self.input_el(key)));
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("supplier-form-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.show_supplier_form = false;
                        this.partner.supplier_cat_open = false;
                        this.partner.supplier_edit_id = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("supplier-form-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let name = this.text("sup_name", cx).trim().to_string();
                        if name.is_empty() {
                            this.toast.message = Some("供应商名称必填".into());
                            cx.notify();
                            return;
                        }
                        if this
                            .data.suppliers
                            .iter()
                            .any(|s| s.name.trim() == name && Some(&s.id) != this.partner.supplier_edit_id.as_ref())
                        {
                            this.toast.message = Some("供应商名称已存在".into());
                            cx.notify();
                            return;
                        }
                        let category = if this.partner.supplier_category.trim().is_empty() {
                            "其他".to_string()
                        } else {
                            this.partner.supplier_category.clone()
                        };
                        let draft = SupplierDraft {
                            name,
                            phone: this.text("sup_phone", cx),
                            contact_person: this.text("sup_contact", cx),
                            category,
                            address: this.text("sup_address", cx),
                            note: this.text("sup_note", cx),
                        };
                        let id = this.partner.supplier_edit_id.clone();
                        this.partner.show_supplier_form = false;
                        this.partner.supplier_cat_open = false;
                        this.partner.supplier_edit_id = None;
                        this.with_auth(|a| Task::SaveSupplier {
                            auth: a.clone(),
                            draft,
                            supplier_id: id,
                        });
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, title, "登记供应商名称、类别与联系方式", body, footer)
            .into_any_element()
    }

    pub(crate) fn supplier_delete_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some((id, name)) = self.partner.supplier_delete.clone() else {
            return div().into_any_element();
        };
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                Label::new(format!("确认删除供应商「{}」？", name))
                    .text_size(px(14.))
                    .text_color(p.text),
            )
            .child(
                Label::new("删除后不可恢复；若该供应商已被采购单引用，将无法删除。")
                    .text_size(px(12.))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("supplier-del-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.supplier_delete = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("supplier-del-confirm")
                    .danger()
                    .label("确认删除")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_auth(|a| Task::DeleteSupplier {
                            auth: a.clone(),
                            id: id.clone(),
                        });
                        this.partner.supplier_delete = None;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "删除供应商", "此操作不可撤销", body, footer)
            .into_any_element()
    }
}
