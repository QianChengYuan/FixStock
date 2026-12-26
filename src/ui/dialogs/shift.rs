use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::Window;

use crate::task::Task;
use crate::ui::App;
use crate::ui::*;

impl App {
    fn shift_summary_lines(&self, p: &Palette, s: &ShiftSummary) -> AnyElement {
        let y = |c: Cents| format!("¥{:.2}", c as f64 / 100.0);
        let opened = s.opened_at.chars().take(16).collect::<String>().replace('T', " ");
        let mut col = v_flex().w_full().gap(px(8.));
        col = col
            .child(Label::new(format!("班次 {} · {} · 开班 {}", s.shift_no, if s.status == "open" { "营业中" } else { "已日结" }, opened)).text_size(px(TEXT_BODY)).text_color(p.text))
            .child(Label::new(format!("操作人 {}  备用金 {}  收款 {}  退款 {}  应存现金 {}  实点 {}  差异 {}", s.opened_by, y(s.opening_cash), y(s.total_inflow), y(s.total_refund), y(s.expected_cash), if s.status == "closed" { y(s.counted_cash) } else { "—".into() }, if s.status == "closed" { format!("{}{}", if s.cash_diff >= 0 { "+" } else { "" }, y(s.cash_diff)) } else { "—".into() })).text_size(px(TEXT_AUX)).text_color(p.muted));
        for m in &s.methods {
            col = col.child(Label::new(format!("{}：收款 {} · 退款 {} · {} 笔", crate::domain::PaymentMethod::parse(&m.method).label(), y(m.inflow), y(m.refund), m.count)).text_size(px(TEXT_AUX)).text_color(p.text));
        }
        if s.status == "closed" && !s.note.is_empty() {
            col = col.child(Label::new(format!("交接备注：{}", s.note)).text_size(px(TEXT_AUX)).text_color(p.muted));
        }
        col.into_any_element()
    }

    pub(crate) fn shift_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("shift_open_cash", "0.00", "0.00", false, window, cx);
        self.ensure_input("shift_counted", "0.00", "0.00", false, window, cx);
        self.ensure_input("shift_note", "交接备注（至少 2 个字）", "", false, window, cx);
        let current = self.shift.current.clone();
        let closed = self.shift.closed.clone();
        let header = h_flex().w_full().items_start()
            .child(v_flex().gap(px(4.))
                .child(Label::new("交接班 / 日结").text_size(px(TEXT_MODAL_TITLE)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
                .child(Label::new("收款自动归入当前班次；日结核对各支付方式并盘点备用金").text_size(px(TEXT_AUX)).text_color(p.muted)))
            .child(div().flex_1())
            .child(Button::new("shift-close-x").ghost().label("×").on_click(cx.listener(|this: &mut App, _, _, cx| { this.shift.show = false; cx.notify(); })));

        let mut body = v_flex().w_full().gap(px(12.));
        if let Some(s) = closed.or_else(|| current.clone().filter(|s| s.status == "closed")) {
            body = body
                .child(div().w_full().p(px(14.)).rounded(px(RADIUS_CARD)).bg(p.success.opacity(0.08)).border_1().border_color(p.success.opacity(0.3))
                    .child(self.shift_summary_lines(&p, &s)))
                .child(Label::new("本班已封账，可开始下一班。").text_size(px(TEXT_AUX)).text_color(p.muted));
            let footer = h_flex().w_full().justify_end()
                .child(Button::new("shift-next").primary().label("开始新班次").on_click(cx.listener(|this: &mut App, _, window, cx| {
                    this.shift.closed = None;
                    this.set_text("shift_open_cash", "0.00", window, cx);
                    this.send(Task::ShiftCurrent);
                    cx.notify();
                })));
            let mut card = dialog_card(&p, 700., 720.)
                .child(header)
                .child(div().h(px(1.)).w_full().bg(p.border))
                .child(body);
            if self.toast.message.is_some() {
                card = card.child(self.toast_banner(&p, cx));
            }
            return card.child(div().h(px(1.)).w_full().bg(p.border)).child(footer).into_any_element();
        }
        if let Some(s) = current {
            body = body
                .child(self.shift_summary_lines(&p, &s))
                .child(div().h(px(1.)).w_full().bg(p.border))
                .child(Label::new("实点现金（元）").text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(self.input_el("shift_counted"))
                .child(Label::new("交接备注（必填，至少 2 个字）").text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(self.input_el("shift_note"));
            let footer = h_flex().w_full().justify_end().gap(px(8.))
                .child(Button::new("shift-cancel").secondary().label("暂不日结").on_click(cx.listener(|this: &mut App, _, _, cx| { this.shift.show = false; cx.notify(); })))
                .child(Button::new("shift-do-close").primary().label("确认日结并交班").on_click(cx.listener(|this: &mut App, _, _, cx| {
                    let Some(auth) = this.session.auth.clone() else { return; };
                    let counted = match this.text("shift_counted", cx).trim().parse::<f64>() { Ok(v) if v >= 0.0 => (v * 100.0).round() as Cents, _ => { this.toast.error("请输入正确的实点现金"); cx.notify(); return; } };
                    let note = this.text("shift_note", cx).trim().to_string();
                    if note.chars().count() < 2 { this.toast.error("请输入交接备注（至少 2 个字）"); cx.notify(); return; }
                    this.send(Task::CloseShift { auth, counted_cash: counted, note });
                })));
            let mut card = dialog_card(&p, 700., 720.)
                .child(header)
                .child(div().h(px(1.)).w_full().bg(p.border))
                .child(body);
            if self.toast.message.is_some() {
                card = card.child(self.toast_banner(&p, cx));
            }
            return card.child(div().h(px(1.)).w_full().bg(p.border)).child(footer).into_any_element();
        }
        body = body
            .child(Label::new("当前还没有进行中的班次。输入开班备用金后开始营业。").text_size(px(TEXT_BODY)).text_color(p.text))
            .child(Label::new("开班备用金（元）").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(self.input_el("shift_open_cash"));
        let footer = h_flex().w_full().justify_end().gap(px(8.))
            .child(Button::new("shift-cancel").secondary().label("取消").on_click(cx.listener(|this: &mut App, _, _, cx| { this.shift.show = false; cx.notify(); })))
            .child(Button::new("shift-do-open").primary().label("确认开班").on_click(cx.listener(|this: &mut App, _, _, cx| {
                let Some(auth) = this.session.auth.clone() else { return; };
                let opening = match this.text("shift_open_cash", cx).trim().parse::<f64>() { Ok(v) if v >= 0.0 => (v * 100.0).round() as Cents, _ => { this.toast.error("请输入正确的备用金"); cx.notify(); return; } };
                this.send(Task::OpenShift { auth, opening_cash: opening });
            })));
        let mut card = dialog_card(&p, 700., 720.)
            .child(header)
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(body);
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(div().h(px(1.)).w_full().bg(p.border)).child(footer).into_any_element()
    }
}
