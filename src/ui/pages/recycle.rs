use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- recycle ------------------------------------------------------------

    pub(crate) fn recycle_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let can = self
            .session.auth
            .as_ref()
            .map(|a| a.can(Permission::Inventory))
            .unwrap_or(false);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "回收单", "旧机与配件回收入库"))
            .child(div().flex_1())
            .child(
                Button::new("recycle-new")
                    .primary()
                    .label("＋ 新建回收")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finance.recycle_part_idx = 0;
                        this.set_text("rec_customer", "", window, cx);
                        this.set_text("rec_phone", "", window, cx);
                        this.set_text("rec_serial", "", window, cx);
                        this.set_text("rec_qty", "1", window, cx);
                        this.set_text("rec_price", "0.00", window, cx);
                        this.set_text("rec_remarks", "", window, cx);
                        this.finance.show_recycle = true;
                        cx.notify();
                    })),
            );
        let qty_total: i64 = self.data.recycles.iter().map(|r| r.quantity).sum();
        let amount_total: i64 = self.data.recycles.iter().map(|r| r.price * r.quantity).sum();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "回收单数", &self.data.recycles.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "回收数量", &qty_total.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "回收金额", &fmt_money(amount_total), p.warning, &[]))
            .child(kpi_card(&p, "配件种类", &self.data.parts.len().to_string(), p.success, &[]));

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["回收单号", "客户", "序列号", "配件", "数量", "回收单价", "回收人", "时间", "备注"],
            &[110., 80., 110., 0., 40., 78., 64., 110., 0.],
        ));
        for r in &self.data.recycles {
            let cells = vec![
                text_cell(&p, r.recycle_no.clone(), 110., p.primary),
                text_cell(&p, r.customer.clone(), 80., p.text),
                text_cell(&p, r.serial_number.clone(), 110., p.muted),
                text_cell(&p, r.part_name.clone(), 0., p.text),
                text_cell(&p, r.quantity.to_string(), 40., p.muted),
                text_cell(&p, fmt_money(r.price), 78., p.text),
                text_cell(&p, r.recycler.clone(), 64., p.muted),
                text_cell(&p, r.recycle_time.chars().take(16).collect(), 110., p.muted),
                text_cell(&p, r.remarks.clone(), 0., p.muted),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if self.data.recycles.is_empty() {
            table = table.child(placeholder(
                &p,
                if can {
                    "暂无回收单"
                } else {
                    "当前账号无回收单查看权限（需要库存权限）"
                },
            ));
        }

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(panel(&p, "回收单列表", table_scroll(table)))
    }
}
