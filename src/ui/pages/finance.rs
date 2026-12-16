use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- finance ------------------------------------------------------------

    pub(crate) fn finance_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let can = self
            .session.auth
            .as_ref()
            .map(|a| a.can(Permission::ReportAll))
            .unwrap_or(false);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "收支管理", "日常收入与支出流水"))
            .child(div().flex_1())
            .child(
                Button::new("expense-new")
                    .primary()
                    .label("＋ 登记收支")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finance.expense_kind = true;
                        this.finance.expense_item_idx = 0;
                        this.finance.expense_method_idx = 0;
                        this.finance.expense_store_idx = 0;
                        this.set_text("exp_amount", "0.00", window, cx);
                        this.set_text("exp_remarks", "", window, cx);
                        this.finance.show_expense = true;
                        cx.notify();
                    })),
            );
        let income_total: i64 = self
            .data.expenses
            .iter()
            .filter(|e| e.kind == "income")
            .map(|e| e.amount)
            .sum();
        let expense_total: i64 = self
            .data.expenses
            .iter()
            .filter(|e| e.kind == "expense")
            .map(|e| e.amount)
            .sum();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "收入合计", &fmt_money(income_total), p.success, &[]))
            .child(kpi_card(&p, "支出合计", &fmt_money(expense_total), p.danger, &[]))
            .child(kpi_card(&p, "净收支", &fmt_money(income_total - expense_total), p.primary, &[]))
            .child(kpi_card(&p, "流水笔数", &self.data.expenses.len().to_string(), p.cyan, &[]));

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["时间", "类型", "项目", "门店", "方式", "金额", "经办人", "备注"],
            &[130., 50., 0., 90., 70., 90., 70., 0.],
        ));
        for e in &self.data.expenses {
            let is_income = e.kind == "income";
            let cells = vec![
                text_cell(&p, e.occurred_at.chars().take(16).collect(), 130., p.muted),
                pill_cell(
                    &p,
                    if is_income { "收入" } else { "支出" },
                    50.,
                    if is_income { p.success } else { p.danger },
                ),
                text_cell(&p, e.item_name.clone(), 0., p.text),
                text_cell(&p, e.store_name.clone(), 90., p.muted),
                text_cell(&p, e.method_name.clone(), 70., p.muted),
                text_cell(
                    &p,
                    fmt_money(e.amount),
                    90.,
                    if is_income { p.success } else { p.danger },
                ),
                text_cell(&p, e.operator.clone(), 70., p.muted),
                text_cell(&p, e.remarks.clone(), 0., p.muted),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if self.data.expenses.is_empty() {
            table = table.child(placeholder(
                &p,
                if can {
                    "暂无收支记录"
                } else {
                    "当前账号无收支查看权限（需要报表权限）"
                },
            ));
        }

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(panel(&p, "收支流水", table_scroll(table)))
    }
}
