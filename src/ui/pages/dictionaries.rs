use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- dictionaries -------------------------------------------------------

    pub(crate) fn dictionary_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let d = self.dictionary.dicts.clone();
        let sections = dict_sections(&d);

        if let Some(group_idx) = self.dictionary.dict_section {
            if group_idx >= DICT_GROUPS.len() {
                return v_flex().into_any_element();
            }
            let (group_title, group_sub, sec_ids) = DICT_GROUPS[group_idx];
            let total: usize = sec_ids
                .iter()
                .map(|s| dict_section_count(&d, &sections[*s].1, *s))
                .sum();
            let head = h_flex()
                .w_full()
                .items_center()
                .gap(px(12.))
                .child(
                    Button::new("dict-back")
                        .ghost()
                        .label("← 返回基础资料")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dictionary.dict_section = None;
                            cx.notify();
                        })),
                )
                .child(page_title(
                    &p,
                    group_title,
                    &format!("{} · 共 {} 项", group_sub, total),
                ));

            let mut content = v_flex().w_full().gap(px(16.));
            for sec in sec_ids.iter().copied() {
                let (sec_title, names) = &sections[sec];
                let count = dict_section_count(&d, names, sec);
                let mut sec_head = h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Label::new(*sec_title)
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new(format!("{} 项", count))
                            .text_size(px(11.))
                            .text_color(p.muted),
                    )
                    .child(div().flex_1());
                if sec != 15 {
                    sec_head = sec_head.child(
                        Button::new(format!("dict-add-{}", sec))
                            .success()
                            .small()
                            .label("＋ 添加")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.dictionary.dict_add_section = sec;
                                this.set_text("dict_name", "", window, cx);
                                this.set_text("dict_value", "", window, cx);
                                this.dictionary.dict_add_type_idx = 0;
                                this.dictionary.dict_edit_id = None;
                                this.dictionary.show_dict_add = true;
                                cx.notify();
                            })),
                    );
                }
                let table = dict_section_table(&p, sec, &d, cx);
                content = content.child(
                    v_flex()
                        .w_full()
                        .rounded(px(14.))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .shadow_sm()
                        .p(px(16.))
                        .gap(px(12.))
                        .child(sec_head)
                        .child(table_scroll(table)),
                );
            }

            return v_flex()
                .w_full()
                .gap(px(16.))
                .child(head)
                .child(content)
                .into_any_element();
        }

        let head = page_title(&p, "基础资料", "选择分类查看并维护字典与记录");
        let mut grid = v_flex().w_full().gap(px(16.));
        for chunk_start in (0..DICT_GROUPS.len()).step_by(2) {
            let mut row = h_flex().w_full().gap(px(16.)).items_start();
            let end = (chunk_start + 2).min(DICT_GROUPS.len());
            for (gi, (title, _sub, sec_ids)) in DICT_GROUPS
                .iter()
                .enumerate()
                .skip(chunk_start)
                .take(end - chunk_start)
            {
                let total: usize = sec_ids
                    .iter()
                    .map(|s| dict_section_count(&d, &sections[*s].1, *s))
                    .sum();
                let mut preview = v_flex().w_full().gap(px(6.));
                for sec in sec_ids.iter().copied() {
                    let (sec_title, names) = &sections[sec];
                    let count = dict_section_count(&d, names, sec);
                    preview = preview.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Label::new(*sec_title)
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate(),
                            )
                            .child(
                                Label::new(format!("{} 项", count))
                                    .text_size(px(11.))
                                    .text_color(p.muted),
                            ),
                    );
                }
                let card = v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(172.))
                    .overflow_hidden()
                    .rounded(px(14.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .shadow_sm()
                    .p(px(16.))
                    .gap(px(10.))
                    .cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.dictionary.dict_section = Some(gi);
                        cx.notify();
                    }))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Label::new(*title)
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate(),
                            )
                            .child(
                                Label::new(format!("{} 项", total))
                                    .text_size(px(11.))
                                    .text_color(p.muted),
                            )
                            .child(Label::new("→").text_size(px(12.)).text_color(p.primary)),
                    )
                    .child(preview);
                row = row.child(card);
            }
            for _ in end..(chunk_start + 2) {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            grid = grid.child(row);
        }

        v_flex().w_full().gap(px(16.)).child(head).child(grid).into_any_element()
    }
}
