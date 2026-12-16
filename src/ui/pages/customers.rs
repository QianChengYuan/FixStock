use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- customers ----------------------------------------------------------

    pub(crate) fn customers_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "客户管理", "客户资料与联系方式"))
            .child(div().flex_1())
            .child(
                Button::new("cust-new")
                    .primary()
                    .label("＋ 新建客户")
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
            );
        let mut repair_customers: Vec<String> = self
            .data.repairs
            .iter()
            .map(|r| r.customer_name.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();
        repair_customers.sort();
        repair_customers.dedup();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "客户总数", &self.data.customers.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "工单客户", &repair_customers.len().to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "维修工单", &self.data.repairs.len().to_string(), p.warning, &[]))
            .child(kpi_card(&p, "零售单数", &self.data.reports.sale_count.to_string(), p.success, &[]));

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["姓名", "手机号", "类别", "等级", "联系人", "邮箱", "地址", "备注", "操作"],
            &[100., 110., 70., 70., 70., 0., 0., 0., 120.],
        ));
        for c in &self.data.customers {
            let edit_id = c.id.clone();
            let del_id = c.id.clone();
            let del_name = c.name.clone();
            let edit_name = c.name.clone();
            let edit_phone = c.phone.clone();
            let edit_category = c.category.clone();
            let edit_level = c.level.clone();
            let edit_contact = c.contact_person.clone();
            let edit_email = c.email.clone();
            let edit_address = c.address.clone();
            let edit_note = c.note.clone();
            table = table.child(table_row(
                &p,
                vec![
                    text_cell(&p, c.name.clone(), 100., p.text),
                    text_cell(&p, c.phone.clone(), 110., p.primary),
                    text_cell(&p, c.category.clone(), 70., p.muted),
                    text_cell(&p, c.level.clone(), 70., p.muted),
                    text_cell(&p, c.contact_person.clone(), 70., p.muted),
                    text_cell(&p, c.email.clone(), 0., p.muted),
                    text_cell(&p, c.address.clone(), 0., p.muted),
                    text_cell(&p, c.note.clone(), 0., p.muted),
                    div()
                        .w(px(120.))
                        .flex_shrink_0()
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    Button::new(format!("edit-cust-{}", c.id))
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
                                    Button::new(format!("del-cust-{}", c.id))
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
        if self.data.customers.is_empty() {
            table = table.child(placeholder(&p, "暂无客户资料"));
        }

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(panel(&p, "客户列表", table_scroll(table)))
    }
}
