use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- dashboard ----------------------------------------------------------

    pub(crate) fn dashboard_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let (series, _labels) = self.revenue_series(7);
        let repairing = self.data.repairs.iter().filter(|r| r.status == RepairStatus::Repairing).count();

        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "经营总览", "手机维修 · 进销存一体化"))
            .child(div().flex_1())
            .child(
                Button::new("dash-new-repair")
                    .primary()
                    .label("＋ 新建维修单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_new_repair(window, cx);
                    })),
            )
            .child(
                Button::new("dash-filter")
                    .secondary()
                    .label("新单筛选")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Repairs;
                        cx.notify();
                    })),
            );

        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "今日维修单", &self.data.dashboard.today_repair_count.to_string(), p.primary, &[]))
            .child(kpi_card(&p, "维修中工单", &repairing.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "库存预警配件", &self.data.dashboard.low_stock_count.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "今日营收", &fmt_money(self.data.dashboard.today_revenue), p.success, &series));

        // kanban
        let mut kanban = v_flex().gap(px(8.));
        // 看板列色与工单胶囊共用同一套语义：待处理灰、维修中蓝、待取机绿、已完结绿。
        let columns_meta = [
            ("待检测", Tone::Neutral),
            ("维修中", Tone::Info),
            ("待取机", Tone::Success),
            ("已完结", Tone::Success),
        ];
        let tones = columns_meta.map(|(_, tone)| p.tone(tone));
        let mut columns = h_flex().w_full().gap(px(10.));
        for (col, (title, _)) in columns_meta.iter().enumerate() {
            let mut cell = v_flex().flex_1().min_w(px(0.)).gap(px(6.));
            cell = cell.child(pill(&p, title, tones[col]));
            let items: Vec<_> = self
                .data.repairs
                .iter()
                .filter(|r| Self::kanban_column(r.status) == col)
                .take(4)
                .collect();
            if items.is_empty() {
                cell = cell.child(placeholder(&p, "暂无工单"));
            }
            for r in items {
                cell = cell.child(
                    v_flex()
                        .w_full()
                        .min_w(px(0.))
                        .rounded(px(10.))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .p(px(10.))
                        .gap(px(4.))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(6.))
                                .child(Label::new("▤").text_size(px(TEXT_AUX)).text_color(p.primary))
                                .child(Label::new("●").text_size(px(9.)).text_color(tones[col])),
                        )
                        .child(
                            Label::new(r.device.clone())
                                .text_size(px(TEXT_AUX))
                                .text_color(p.text)
                                .w_full()
                                .truncate(),
                        )
                        .child(
                            Label::new(r.customer_name.clone())
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .w_full()
                                .truncate(),
                        )
                        .child(
                            Label::new(r.order_no.clone())
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .w_full()
                                .truncate(),
                        ),
                );
            }
            columns = columns.child(cell);
        }
        kanban = kanban.child(columns);

        // parts glance table
        let mut part_rows = self.data.parts.clone();
        part_rows.sort_by_key(|part| (part.qty > part.min_qty, part.qty));
        let mut glance = v_flex().w_full().gap(px(6.));
        glance = glance.child(table_header(
            &p,
            &["配件名称", "适用机型", "库存", "在途", "状态"],
            &[0., 0., 44., 40., 52.],
        ));
        for part in part_rows.into_iter().take(6) {
            let cells = vec![
                text_cell(&p, part.name, 0., p.text),
                text_cell(&p, part.compat, 0., p.muted),
                text_cell(&p, part.qty.to_string(), 44., p.text),
                text_cell(&p, "—".into(), 40., p.muted),
                pill_cell(&p, if part.qty <= part.min_qty { "预警" } else { "正常" }, 52.,
                    if part.qty <= part.min_qty { p.warning } else { p.success }),
            ];
            glance = glance.child(table_row(&p, cells, false));
        }

        let (chart_values, chart_labels) = self.revenue_series(7);
        let trend = trend_chart(&p, &chart_values, &chart_labels, p.cyan);

        let status_counts = self.data.dashboard.status_counts.clone();
        let share_items: Vec<(String, f32, Hsla)> = status_counts
            .iter()
            .map(|(s, c)| (RepairStatus::parse(s).label().to_string(), *c as f32, self_palette_status(&p, s)))
            .collect();
        let donut = share_chart(&p, &share_items);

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
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "维修工单进度", kanban)))
                    .child(div().w(px(380.)).flex_shrink_0().child(panel(&p, "配件进销存", glance))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(16.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "近 7 天营收趋势（元）", trend)))
                    .child(div().w(px(380.)).flex_shrink_0().child(panel(&p, "工单状态占比", donut))),
            )
    }
}
