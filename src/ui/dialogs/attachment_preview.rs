use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{img, ObjectFit};

use crate::ui::*;
use crate::ui::App;

impl App {
    /// 应用内照片预览：直接从受管数据目录读取已通过服务层校验的图片。
    pub(crate) fn attachment_preview_dialog(
        &mut self,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(preview) = self.attachment_preview.clone() else {
            return div().into_any_element();
        };
        let size = if preview.size_bytes >= 1024 * 1024 {
            format!("{:.1} MB", preview.size_bytes as f64 / 1024.0 / 1024.0)
        } else {
            format!("{:.1} KB", preview.size_bytes as f64 / 1024.0)
        };
        let path = std::path::PathBuf::from(&preview.path);
        let image_box = if path.is_file() {
            div()
                .w_full()
                .h(px(320.))
                .rounded(px(10.))
                .overflow_hidden()
                .border_1()
                .border_color(p.border)
                .bg(p.soft)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    img(path)
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Contain),
                )
        } else {
            div()
                .w_full()
                .h(px(180.))
                .rounded(px(10.))
                .border_1()
                .border_color(p.border)
                .bg(p.soft)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Label::new("图片文件不存在或已被移除，请核对数据目录")
                        .text_size(px(TEXT_AUX))
                        .text_color(p.danger),
                )
        };
        let uploaded = preview.uploaded_at.chars().take(19).collect::<String>();
        let note = if preview.note.trim().is_empty() {
            "无备注".to_string()
        } else {
            preview.note.clone()
        };
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(image_box)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Label::new(format!(
                            "[{}] {}",
                            preview.stage.label(),
                            preview.original_name
                        ))
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(TEXT_AUX))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text),
                    )
                    .child(
                        Label::new(size)
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    ),
            )
            .child(
                Label::new(format!(
                    "工单 {} · 上传人 {} · {} · {}",
                    preview.order_no, preview.uploaded_by_name, uploaded, preview.mime_type
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
            )
            .child(
                Label::new(format!("备注：{note}"))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.text),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("att-preview-close")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.attachment_preview = None;
                        cx.notify();
                    })),
            );
        self.modal_frame(
            cx,
            "查看过程照片",
            "在应用内核对照片内容，不离开工单，也不启动外部程序",
            body,
            footer,
        )
        .into_any_element()
    }
}
