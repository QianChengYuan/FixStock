use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- reports ------------------------------------------------------------

    pub(crate) fn reports_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "数据报表", "今日经营 · 近 30 天营收趋势"))
            .child(div().flex_1())
            .child(
                Button::new("report-export")
                    .ghost()
                    .label("导出 CSV")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::ExportReport { auth: a.clone() });
                        cx.notify();
                    })),
            )
            .child(
                Button::new("report-refresh")
                    .ghost()
                    .label("刷新报表")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::Reports { auth: a.clone() });
                        cx.notify();
                    })),
            );
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "今日营收", &fmt_money(self.data.reports.revenue), p.primary, &[]))
            .child(kpi_card(&p, "今日实收", &fmt_money(self.data.reports.cash_in), p.cyan, &[]))
            .child(kpi_card(&p, "今日毛利", &fmt_money(self.data.reports.gross_profit), p.success, &[]))
            .child(kpi_card(&p, "库存金额", &fmt_money(self.data.reports.stock_amount), p.warning, &[]));

        let (series, labels) = self.revenue_series(30);
        let trend = trend_chart(&p, &series, &labels, p.primary);
        let tech = self.data.reports.tech_perf.clone();
        let colors = [p.primary, p.cyan, p.success, p.warning, p.muted, p.primary];
        let share_items: Vec<(String, f32, Hsla)> = tech
            .iter()
            .zip(colors.iter().cycle())
            .map(|(t, c)| (t.name.clone(), t.commission as f32, *c))
            .collect();
        let share = share_chart(&p, &share_items);

        let mut ranked: Vec<_> = self.data.parts.iter().collect();
        ranked.sort_by_key(|x| std::cmp::Reverse(x.sale_price));
        let max_price = ranked.first().map(|x| x.sale_price).unwrap_or(0).max(1);
        let mut top = v_flex().w_full().gap(px(10.));
        for (i, part) in ranked.iter().take(5).enumerate() {
            let ratio = (part.sale_price as f32 / max_price as f32).clamp(0.02, 1.0);
            top = top.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Label::new(format!("{:>2}", i + 1))
                            .text_size(px(12.))
                            .text_color(p.primary)
                            .w(px(18.)),
                    )
                    .child(
                        Label::new(part.name.clone())
                            .text_size(px(12.))
                            .text_color(p.text)
                            .w(px(110.))
                            .truncate(),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(8.))
                            .rounded_full()
                            .bg(p.soft)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(linear_gradient(
                                        90.,
                                        linear_color_stop(p.primary, 0.0),
                                        linear_color_stop(p.cyan, 1.0),
                                    )),
                            ),
                    )
                    .child(
                        Label::new(fmt_money(part.sale_price))
                            .text_size(px(11.))
                            .text_color(p.muted),
                    ),
            );
        }
        if ranked.is_empty() {
            top = top.child(placeholder(&p, "暂无配件销售明细"));
        }

        let mut perf = v_flex().w_full().gap(px(2.));
        perf = perf.child(table_header(&p, &["姓名", "单数", "工时费", "毛利", "提成"], &[0., 34., 78., 74., 74.]));
        for t in tech.iter().take(8) {
            perf = perf.child(table_row(
                &p,
                vec![
                    text_cell(&p, t.name.clone(), 0., p.text),
                    text_cell(&p, t.orders.to_string(), 34., p.muted),
                    text_cell(&p, fmt_money(t.labor_fee), 78., p.muted),
                    text_cell(&p, fmt_money(t.profit), 74., p.text),
                    text_cell(&p, fmt_money(t.commission), 74., p.primary),
                ],
                false,
            ));
        }
        if tech.is_empty() {
            perf = perf.child(placeholder(&p, "暂无业绩记录"));
        }

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(16.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "营收趋势 · 近 30 天", trend)))
                    .child(div().w(px(420.)).flex_shrink_0().child(panel(&p, "技师提成占比", share))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(16.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "配件售价 TOP5", top)))
                    .child(div().w(px(420.)).flex_shrink_0().child(panel(&p, "工程师业绩", table_scroll(perf)))),
            )
    }
}
