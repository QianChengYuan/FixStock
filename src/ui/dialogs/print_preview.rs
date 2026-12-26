use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex};

use crate::ui::App;
use crate::ui::*;

fn paper_color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn preview_col_width(header: &str) -> f32 {
    match header {
        "数量" => 40.,
        "单价" => 72.,
        "优惠" => 66.,
        "小计" => 76.,
        "金额" => 78.,
        "方式" => 54.,
        "时间" => 108.,
        _ => 70.,
    }
}

impl App {
    /// 应用内轻量打印预览：仅用原生控件绘制纸张、字段、明细与合计。
    /// 只有用户明确点击「打开系统打印 / 另存 PDF」时才启动外部浏览器/打印。
    pub(crate) fn print_preview_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(ready) = self.print_preview.clone() else {
            return div().into_any_element();
        };
        let preview = ready.preview.clone();
        let ink = paper_color(0x111827);
        let muted = paper_color(0x64748b);
        let accent = paper_color(0x2563eb);
        let paper_border = paper_color(0xe2e8f0);
        let paper_soft = paper_color(0xf1f5f9);
        let paper_bg = paper_color(0xffffff);

        let card_w = if preview.thermal { 580. } else { 780. };
        let mut card = dialog_card(&p, card_w, 780.)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                Label::new(format!("打印预览 · {}", preview.title))
                                    .text_size(px(TEXT_MODAL_TITLE))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(p.text),
                            )
                            .child(
                                Label::new("应用内轻量预览 · 无需打开浏览器即可核对内容")
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted),
                            ),
                    )
                    .child(
                        Button::new("close-print-preview")
                            .ghost()
                            .label("×")
                            .on_click(cx.listener(|this: &mut App, _, _, cx| {
                                this.print_preview = None;
                                this.toast.clear();
                                cx.notify();
                            })),
                    ),
            );
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }

        // ---- paper header ----
        let mut paper = v_flex()
            .gap(px(8.))
            .p(px(SPACE_4))
            .rounded(px(8.))
            .bg(paper_bg)
            .border_1()
            .border_color(paper_border);
        // 固定纸张宽度：仅用 w_full 时外层横向 flex 会按最长文本撑宽纸张，
        // 导致长备注/地址变成单行并被卡片裁掉，而不是换行。
        paper = if preview.thermal {
            paper.w(px(360.))
        } else {
            // A4 纸宽 = 卡片内容宽 - 纸张左右内边距(16×2) - 边框(1×2)。
            paper.w(px(card_w - 34.)).min_w(px(card_w - 34.))
        };

        let mut store_head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(preview.store_name.clone())
                    .text_size(px(TEXT_BODY))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(ink),
            )
            .child(div().flex_1());
        store_head = store_head.child(
            Label::new(if preview.thermal { "热敏小票" } else { "A4 单据" })
                .text_size(px(TEXT_MICRO))
                .text_color(muted),
        );
        paper = paper.child(store_head);

        let mut contact = String::new();
        if !preview.store_phone.is_empty() {
            contact.push_str(&format!("电话：{}", preview.store_phone));
        }
        if !preview.store_address.is_empty() {
            if !contact.is_empty() {
                contact.push_str("  ·  ");
            }
            contact.push_str(&format!("地址：{}", preview.store_address));
        }
        if !contact.is_empty() {
            paper = paper.child(
                div()
                    .w_full()
                    .text_size(px(TEXT_MICRO))
                    .text_color(muted)
                    .whitespace_normal()
                    .child(contact),
            );
        }
        paper = paper.child(
            v_flex()
                .w_full()
                .items_center()
                .gap(px(2.))
                .pt(px(2.))
                .child(
                    Label::new(preview.title.clone())
                        .text_size(px(20.))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(ink),
                )
                .child(
                    Label::new(preview.subtitle.clone())
                        .text_size(px(TEXT_MICRO))
                        .text_color(muted),
                ),
        );
        paper = paper.child(div().w_full().h(px(1.)).bg(paper_border));

        // ---- fields ----
        if !preview.fields.is_empty() {
            let mut fields = v_flex().w_full().gap(px(4.));
            for (label, value) in &preview.fields {
                fields = fields.child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            Label::new(label.clone())
                                .flex_shrink_0()
                                .w(px(92.))
                                .text_size(px(TEXT_MICRO))
                                .text_color(muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .w_full()
                                        .text_size(px(TEXT_AUX))
                                        .text_color(ink)
                                        .whitespace_normal()
                                        .child(value.clone()),
                                ),
                        ),
                );
            }
            paper = paper.child(fields);
        }

        // ---- tables ----
        for table in &preview.tables {
            if table.columns.is_empty() {
                continue;
            }
            let mut block = v_flex()
                .w_full()
                .rounded(px(6.))
                .border_1()
                .border_color(paper_border)
                .overflow_hidden();
            let mut header = h_flex()
                .w_full()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(5.))
                .bg(paper_soft);
            for (i, col) in table.columns.iter().enumerate() {
                let cell = Label::new(col.clone())
                    .text_size(px(TEXT_MICRO))
                    .text_color(muted);
                header = if i == 0 {
                    header.child(div().flex_1().min_w(px(0.)).child(cell))
                } else {
                    header.child(div().w(px(preview_col_width(col))).flex_shrink_0().child(cell))
                };
            }
            block = block.child(header);
            for row in &table.rows {
                let mut line = h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .border_t_1()
                    .border_color(paper_border);
                for (i, value) in row.iter().enumerate() {
                    let col = table.columns.get(i).map(String::as_str).unwrap_or("");
                    let cell = Label::new(value.clone())
                        .text_size(px(TEXT_AUX))
                        .text_color(ink);
                    line = if i == 0 {
                        line.child(div().flex_1().min_w(px(0.)).child(cell))
                    } else {
                        line.child(div().w(px(preview_col_width(col))).flex_shrink_0().child(cell))
                    };
                }
                block = block.child(line);
            }
            paper = paper.child(block);
        }

        // ---- totals ----
        if !preview.summary.is_empty() {
            let mut totals = v_flex().w_full().gap(px(4.)).pt(px(2.));
            for (label, value, strong) in &preview.summary {
                totals = totals.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            Label::new(label.clone())
                                .text_size(px(if *strong { TEXT_BODY } else { TEXT_AUX }))
                                .font_weight(if *strong { gpui_kit::FontWeight::BOLD } else { gpui_kit::FontWeight::NORMAL })
                                .text_color(if *strong { ink } else { muted }),
                        )
                        .child(
                            Label::new(value.clone())
                                .flex_shrink_0()
                                .text_size(px(if *strong { 16. } else { TEXT_AUX }))
                                .font_weight(if *strong { gpui_kit::FontWeight::BOLD } else { gpui_kit::FontWeight::NORMAL })
                                .text_color(if *strong { accent } else { ink }),
                        ),
                );
            }
            paper = paper.child(totals);
        }

        // ---- notes ----
        if !preview.notes.is_empty() {
            let mut notes = v_flex().w_full().gap(px(3.)).pt(px(2.));
            for note in &preview.notes {
                notes = notes.child(
                    div()
                        .w_full()
                        .text_size(px(TEXT_MICRO))
                        .text_color(muted)
                        .whitespace_normal()
                        .child(note.clone()),
                );
            }
            paper = paper.child(notes);
        }

        // ---- signatures ----
        if !preview.signatures.is_empty() {
            let mut signs = h_flex().w_full().items_center().justify_between().gap(px(8.)).pt(px(4.));
            for signature in &preview.signatures {
                signs = signs.child(
                    Label::new(format!("{signature}：__________"))
                        .text_size(px(TEXT_MICRO))
                        .text_color(ink),
                );
            }
            paper = paper.child(signs);
        }

        let paper_row = if preview.thermal {
            h_flex().w_full().justify_center().child(paper)
        } else {
            h_flex().w_full().child(paper)
        };

        let scroll = div()
            .w_full()
            // 留出足够高度，常规 A4 报价单连同签字栏可一屏看完；明细更多时再滚动。
            .max_h(px(540.))
            .overflow_scrollbar()
            .child(paper_row);
        card = card.child(scroll);

        let path_for_open = ready.path.clone();
        card.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new("仅需实际打印或另存 PDF 时，才调用系统浏览器")
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        )
                        .child(
                            Label::new(format!("预览文件：{}", ready.path))
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        ),
                )
                .child(
                    Button::new("print-preview-close")
                        .secondary()
                        .label("关闭")
                        .on_click(cx.listener(|this: &mut App, _, _, cx| {
                            this.print_preview = None;
                            this.toast.clear();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("print-preview-open")
                        .primary()
                        .label("打开系统打印 / 另存 PDF")
                        .on_click(cx.listener(move |this: &mut App, _, _, cx| {
                            match crate::print::launch_print_preview(&path_for_open) {
                                Ok(()) => {
                                    this.toast.success("已打开系统打印预览，可另存为 PDF");
                                }
                                Err(e) => {
                                    this.toast.error(e.to_string());
                                }
                            }
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
    }
}
