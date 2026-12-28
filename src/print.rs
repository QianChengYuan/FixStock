//! 打印底座：生成可离线打开、自动适配 A4 / 热敏纸的 HTML 单据，
//! 并通过系统默认浏览器调起打印预览。

use std::fmt::Write as _;
use std::path::PathBuf;

use rusqlite::Connection;
use crate::db::SqlitePool;
use crate::domain::{
    fmt_money, new_id, AuthContext, Cents, PaymentRow, PrintDocument, PrintPreview, PrintPreviewTable,
    PrintReady, RepairDetail, SaleDetail, StoreSettings,
};
use crate::error::{ensure, AppError, Result};
use crate::service;

struct RepairPrintMeta {
    phone: String,
    imei: String,
    created_at: String,
}

fn esc(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fmt_time(value: &str) -> String {
    let text: String = value.chars().take(16).collect();
    if text.is_empty() {
        "—".into()
    } else {
        text.replace('T', " ")
    }
}

fn money(cents: i64) -> String {
    fmt_money(cents)
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// 读取 Logo 并内嵌为 data URI，生成的 HTML 文件可脱离原图片独立打印。
fn logo_data_uri(path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let path = std::path::Path::new(path);
    if !path.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > 2_500_000 {
        return None;
    }
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => return None,
    };
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

fn prints_dir(pool: &SqlitePool) -> Result<PathBuf> {
    let conn = pool.get()?;
    let dir = db_dir_from_conn(&conn);
    Ok(dir.join("prints"))
}

fn db_dir_from_conn(conn: &Connection) -> PathBuf {
    let mut stmt = match conn.prepare("PRAGMA database_list") {
        Ok(stmt) => stmt,
        Err(_) => return crate::db::data_dir(),
    };
    let mut rows = match stmt.query([]) {
        Ok(rows) => rows,
        Err(_) => return crate::db::data_dir(),
    };
    while let Ok(Some(row)) = rows.next() {
        let name: String = row.get(1).unwrap_or_default();
        if name == "main" {
            let file: String = row.get(2).unwrap_or_default();
            if !file.is_empty() {
                if let Some(parent) = std::path::Path::new(&file).parent() {
                    return parent.to_path_buf();
                }
            }
            break;
        }
    }
    crate::db::data_dir()
}

fn doc_styles(settings: &StoreSettings, thermal: bool) -> String {
    let page = if thermal {
        let width = if settings.paper_width == 58 { 58 } else { 80 };
        format!("@page {{ size: {width}mm auto; margin: 3mm; }}")
    } else {
        "@page { size: A4; margin: 14mm; }".to_string()
    };
    let body_width = if thermal {
        if settings.paper_width == 58 {
            "width: 52mm;"
        } else {
            "width: 74mm;"
        }
    } else {
        "width: 182mm; margin: 0 auto;"
    };
    let font = if thermal { "12px" } else { "14px" };
    let base = format!(
        r#"
{page}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; padding: 0; background: #fff; color: #111; }}
body {{ {body_width} font-size: {font}; line-height: 1.55; font-family: "Microsoft YaHei", "PingFang SC", Arial, sans-serif; }}
.brand {{ display: flex; align-items: center; gap: 10px; margin-bottom: 6px; }}
.brand img {{ max-height: 54px; max-width: 130px; object-fit: contain; }}
.store {{ font-size: 1.35em; font-weight: 700; letter-spacing: .02em; }}
.store-meta {{ color: #333; font-size: .92em; }}
.title {{ font-size: 1.65em; font-weight: 700; text-align: center; margin: 8px 0 2px; letter-spacing: .08em; }}
.subtitle {{ text-align: center; color: #444; font-size: .9em; margin-bottom: 10px; }}
.rule {{ border-top: 1px dashed #555; margin: 8px 0; }}
table {{ width: 100%; border-collapse: collapse; }}
th, td {{ text-align: left; padding: 5px 4px; border-bottom: 1px solid #ccc; vertical-align: top; word-break: break-word; }}
th {{ font-weight: 600; background: #f5f5f5; }}
.num {{ text-align: right; white-space: nowrap; }}
.kv td {{ border-bottom: 0; padding: 2px 4px; }}
.kv td:first-child {{ color: #555; width: 96px; }}
.totals {{ margin-top: 8px; }}
.totals .row {{ display: flex; justify-content: space-between; padding: 2px 2px; }}
.totals .grand {{ font-size: 1.18em; font-weight: 700; border-top: 1px solid #222; margin-top: 4px; padding-top: 6px; }}
.note {{ margin-top: 10px; font-size: .92em; color: #333; white-space: pre-wrap; }}
.sign {{ display: flex; justify-content: space-between; gap: 18px; margin-top: 30px; font-size: .95em; }}
.sign span {{ flex: 1; border-top: 1px solid #444; padding-top: 4px; }}
.print-btn {{ margin: 16px 0; padding: 8px 18px; border: 0; border-radius: 6px; background: #2563eb; color: #fff; font-size: 14px; cursor: pointer; }}
.foot-center {{ text-align: center; color: #444; font-size: .88em; margin-top: 10px; }}
@media print {{ .no-print {{ display: none !important; }} body {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }} }}
"#
    );
    if !thermal {
        return base;
    }
    // 热敏纸可用宽度很窄（58mm 约 196px），单独压缩抬头与明细列宽，
    // 避免商品名被挤成逐字换行、门店名被 Logo 挤断。
    format!(
        r#"{base}
.brand {{ gap: 6px; }}
.brand img {{ max-height: 34px; max-width: 80px; }}
.store {{ font-size: 1.08em; line-height: 1.3; }}
.title {{ font-size: 1.38em; margin-top: 6px; letter-spacing: .04em; }}
.subtitle {{ font-size: .82em; margin-bottom: 6px; }}
.kv td {{ padding: 1px 2px; }}
.kv td:first-child {{ width: 58px; }}
.thermal-meta {{ margin: 2px 0 4px; font-size: .8em; line-height: 1.45; }}
.sale-items {{ margin-top: 2px; }}
.sale-item {{ padding: 5px 0; border-bottom: 1px solid #ccc; }}
.sale-item .item-name {{ font-weight: 600; line-height: 1.4; word-break: break-word; }}
.sale-item .item-calc {{ display: flex; justify-content: space-between; gap: 6px; font-size: .95em; line-height: 1.45; }}
.sale-item .item-calc span {{ white-space: nowrap; }}
.sale-item .code {{ color: #555; font-size: .78em; margin-top: 1px; }}
.foot-center {{ font-size: .8em; line-height: 1.45; margin-top: 7px; }}
.totals {{ font-size: .95em; }}
.sign {{ gap: 8px; }}
"#
    )
}

fn header_html(settings: &StoreSettings, thermal: bool) -> String {
    let mut html = String::new();
    let mut meta = Vec::new();
    if !settings.store_phone.trim().is_empty() {
        meta.push(format!("电话：{}", settings.store_phone.trim()));
    }
    if !settings.store_address.trim().is_empty() {
        meta.push(format!("地址：{}", settings.store_address.trim()));
    }
    html.push_str("<div class=\"brand\">");
    if let Some(uri) = logo_data_uri(&settings.store_logo) {
        let _ = write!(
            html,
            "<img alt=\"门店 Logo\" src=\"{}\" />",
            esc(&uri)
        );
    }
    html.push_str("<div>");
    let _ = write!(html, "<div class=\"store\">{}</div>", esc(&settings.store_name));
    if !thermal && !meta.is_empty() {
        let _ = write!(html, "<div class=\"store-meta\">{}</div>", esc(&meta.join("　")));
    }
    html.push_str("</div></div>");
    // 热敏纸（尤其 58mm）宽度有限：电话与地址放到门店名下方占用整行，避免在标签中间折行。
    if thermal && !meta.is_empty() {
        let lines: Vec<String> = meta.iter().map(|line| esc(line)).collect();
        let _ = write!(html, "<div class=\"store-meta thermal-meta\">{}</div>", lines.join("<br/>"));
    }
    html
}

fn page_shell(
    settings: &StoreSettings,
    title: &str,
    subtitle: &str,
    body: &str,
    thermal: bool,
) -> String {
    format!(
        r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{title} · {store}</title>
<style>{css}</style>
</head>
<body>
<button class="print-btn no-print" type="button" onclick="window.print()">打印 / 另存为 PDF</button>
{header}
<div class="title">{title}</div>
<div class="subtitle">{subtitle}</div>
{body}
<script>window.addEventListener('load', function () {{ setTimeout(function () {{ try {{ window.print(); }} catch (e) {{}} }}, 350); }});</script>
</body>
</html>"#,
        title = esc(title),
        store = esc(&settings.store_name),
        css = doc_styles(settings, thermal),
        header = header_html(settings, thermal),
        subtitle = esc(subtitle),
        body = body,
    )
}

fn repair_meta(pool: &SqlitePool, repair_id: &str) -> RepairPrintMeta {
    let Ok(conn) = pool.get() else {
        return RepairPrintMeta {
            phone: String::new(),
            imei: String::new(),
            created_at: String::new(),
        };
    };
    conn.query_row(
        "SELECT COALESCE(c.phone, ''), COALESCE(d.imei, ''), COALESCE(r.created_at, '') \
         FROM repair_orders r LEFT JOIN customers c ON c.id = r.customer_id \
         LEFT JOIN devices d ON d.id = r.device_id WHERE r.id = ?1",
        [repair_id],
        |row| {
            Ok(RepairPrintMeta {
                phone: row.get(0)?,
                imei: row.get(1)?,
                created_at: row.get(2)?,
            })
        },
    )
    .unwrap_or(RepairPrintMeta {
        phone: String::new(),
        imei: String::new(),
        created_at: String::new(),
    })
}

fn kv_html(rows: &[(&str, String)]) -> String {
    let mut html = String::from("<table class=\"kv\">");
    for (label, value) in rows {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td></tr>",
            esc(label),
            esc(value)
        );
    }
    html.push_str("</table>");
    html
}

fn quote_rows_html(detail: &RepairDetail) -> String {
    let mut html = String::from(
        "<table><thead><tr><th>维修 / 配件项目</th><th class=\"num\">数量</th><th class=\"num\">单价</th><th class=\"num\">小计</th><th class=\"num\">优惠</th></tr></thead><tbody>",
    );
    if detail.quote.is_empty() {
        html.push_str("<tr><td colspan=\"5\">暂未报价，费用以实际检测后确认为准。</td></tr>");
    } else {
        for (name, qty, price, _, _, discount) in &detail.quote {
            let amount = price.saturating_mul(*qty);
            let net = (amount - discount).max(0);
            let _ = write!(
                html,
                "<tr><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                esc(name),
                qty,
                money(*price),
                money(net),
                if *discount > 0 { format!("-{}", money(*discount)) } else { "—".to_string() }
            );
        }
    }
    html.push_str("</tbody></table>");
    html
}

/// 组装报价汇总行：项目原价、明细/整单优惠与最终应收。
fn quote_totals_html(detail: &RepairDetail) -> String {
    let gross: Cents = detail.quote.iter().map(|(_, qty, price, _, _, _)| price.saturating_mul(*qty)).sum();
    let line_discount: Cents = detail.quote.iter().map(|(_, _, _, _, _, discount)| *discount).sum();
    let after_lines = (gross - line_discount).max(0);
    let order_discount = (after_lines - detail.quoted_fee).max(0);
    let mut html = String::new();
    if line_discount > 0 || order_discount > 0 || detail.warranty_free {
        let _ = write!(
            html,
            "<div class=\"row\"><span>项目小计</span><span>{}</span></div>",
            money(gross)
        );
        if line_discount > 0 {
            let _ = write!(
                html,
                "<div class=\"row\"><span>明细优惠</span><span>-{}</span></div>",
                money(line_discount)
            );
        }
        if detail.warranty_free || order_discount > 0 {
            let _ = write!(
                html,
                "<div class=\"row\"><span>{}</span><span>-{}</span></div>",
                if detail.warranty_free { "质保免单" } else { "整单优惠" },
                money(order_discount)
            );
        }
        let _ = write!(
            html,
            "<div class=\"row grand\"><span>应收合计</span><span>{}</span></div>",
            money(detail.quoted_fee)
        );
    } else {
        let _ = write!(
            html,
            "<div class=\"row grand\"><span>报价合计</span><span>{}</span></div>",
            money(detail.quoted_fee)
        );
    }
    html
}

fn repair_intake_body(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> String {
    let device = if detail.device.trim().is_empty() { "—".to_string() } else { detail.device.clone() };
    let kv = kv_html(&[
        ("接机单号", detail.order_no.clone()),
        ("登记时间", fmt_time(&meta.created_at)),
        ("客户姓名", detail.customer.clone()),
        ("联系电话", if meta.phone.trim().is_empty() { "—".into() } else { meta.phone.clone() }),
        ("送修设备", device),
        ("IMEI / 序列号", if meta.imei.trim().is_empty() { "—".into() } else { meta.imei.clone() }),
        ("故障描述", if detail.fault_desc.trim().is_empty() { "—".into() } else { detail.fault_desc.clone() }),
        ("当前状态", detail.status.label().to_string()),
        ("送修渠道", "到店".to_string()),
        ("服务条款", settings.warranty_terms.clone()),
    ]);
    format!(
        "{kv}\
         <div class=\"note\">1. 请妥善保管本接机单，取机时凭单号或本凭证办理。<br/>2. 设备内数据请自行提前备份，维修过程可能涉及恢复出厂或清空数据。<br/>3. 检测报价经您确认后再行维修；不维修时请及时取回设备。</div>\
         <div class=\"sign\"><span>客户签字：</span><span>接机人：</span><span>日期：　　-　　-　　</span></div>"
    )
}

fn repair_quote_body(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> String {
    let device = if detail.device.trim().is_empty() { "—".to_string() } else { detail.device.clone() };
    let kv = kv_html(&[
        ("报价单号", detail.order_no.clone()),
        ("登记时间", fmt_time(&meta.created_at)),
        ("客户姓名", detail.customer.clone()),
        ("联系电话", if meta.phone.trim().is_empty() { "—".into() } else { meta.phone.clone() }),
        ("送修设备", device),
        ("IMEI / 序列号", if meta.imei.trim().is_empty() { "—".into() } else { meta.imei.clone() }),
        ("故障描述", if detail.fault_desc.trim().is_empty() { "—".into() } else { detail.fault_desc.clone() }),
        ("状态", detail.status.label().to_string()),
    ]);
    let warranty_note = if detail.warranty_free {
        format!(
            "<div class=\"note\"><strong>质保期内返修免单</strong>{}</div>",
            detail
                .parent_order_no
                .as_ref()
                .map(|no| format!(" · 原工单 {}", esc(no)))
                .unwrap_or_default()
        )
    } else {
        String::new()
    };
    format!(
        "{kv}\
         <div class=\"rule\"></div>\
         {rows}\
         <div class=\"totals\">{totals}</div>\
         {warranty_note}\
         <div class=\"note\">质保条款：{terms}<br/>说明：本报价单为检测后确认的维修项目与费用；维修中如发现其他故障，将另行与您确认后再处理。客户确认报价并同意维修后，方开始领料与维修。</div>\
         <div class=\"sign\"><span>客户确认签字：</span><span>门店经办人：</span><span>确认日期：　　-　　-　　</span></div>",
        totals = quote_totals_html(detail),
        warranty_note = warranty_note,
        rows = quote_rows_html(detail),
        terms = esc(&settings.warranty_terms),
    )
}

fn repair_pickup_body(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> String {
    let device = if detail.device.trim().is_empty() { "—".to_string() } else { detail.device.clone() };
    let kv = kv_html(&[
        ("取机单号", detail.order_no.clone()),
        ("登记时间", fmt_time(&meta.created_at)),
        ("客户姓名", detail.customer.clone()),
        ("联系电话", if meta.phone.trim().is_empty() { "—".into() } else { meta.phone.clone() }),
        ("送修设备", device),
        ("IMEI / 序列号", if meta.imei.trim().is_empty() { "—".into() } else { meta.imei.clone() }),
        ("故障描述", if detail.fault_desc.trim().is_empty() { "—".into() } else { detail.fault_desc.clone() }),
        ("当前状态", detail.status.label().to_string()),
    ]);
    let receivable = if detail.final_fee > 0 { detail.final_fee } else { detail.quoted_fee };
    let due = (receivable - detail.paid).max(0);
    let mut payments_html = String::new();
    if !detail.payments.is_empty() {
        payments_html.push_str("<div class=\"rule\"></div><table><thead><tr><th>收退款记录</th><th>方式</th><th class=\"num\">金额</th><th>时间</th></tr></thead><tbody>");
        for p in &detail.payments {
            let kind = if p.amount < 0 || p.kind == "refund" { "退款" } else if p.kind == "deposit" { "定金" } else { "收款" };
            let _ = write!(
                payments_html,
                "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                kind,
                esc(&payment_method_label(&p.method)),
                money(p.amount),
                esc(&fmt_time(&p.created_at))
            );
        }
        payments_html.push_str("</tbody></table>");
    }
    let warranty = match &detail.warranty_end {
        Some(end) if !end.trim().is_empty() => format!(
            "<div class=\"note\"><strong>质保有效期至：{}</strong><br/>质保条款：{}</div>",
            esc(&fmt_time(end)),
            esc(&settings.warranty_terms)
        ),
        _ => format!(
            "<div class=\"note\"><strong>质保说明</strong><br/>质保条款：{}；质保起止时间以确认取机后的系统记录为准。</div>",
            esc(&settings.warranty_terms)
        ),
    };
    let inspection = repair_inspection_html(detail);
    format!(
        "{kv}\
         <div class=\"rule\"></div>\
         {rows}\
         <div class=\"totals\">\
           {quote_totals}\
           <div class=\"row\"><span>已收净额</span><span>{paid}</span></div>\
           <div class=\"row grand\"><span>待收余额</span><span>{due}</span></div>\
         </div>\
         {payments}\
         {inspection}\
         {warranty}\
         <div class=\"note\">请在取机时当面检查设备外观、功能及配件；确认无误后签字。质保范围以门店质保条款为准，人为损坏、进水、私自拆修不在质保范围内。</div>\
         <div class=\"sign\"><span>客户签字：</span><span>取机日期：　　-　　-　　</span><span>门店经办人：</span></div>",
        paid = money(detail.paid),
        due = money(due),
        quote_totals = quote_totals_html(detail),
        rows = quote_rows_html(detail),
        payments = payments_html,
        inspection = inspection,
        warranty = warranty,
    )
}

fn repair_inspection_html(detail: &RepairDetail) -> String {
    let Some(insp) = detail.inspection.as_ref() else {
        return "<div class=\"note\"><strong>交机验机</strong><br/>未验机：历史工单未强制补录交机验机清单。</div>".to_string();
    };
    if !insp.is_verified() {
        return "<div class=\"note\"><strong>交机验机</strong><br/>尚未确认交机验机清单（待验机）。</div>".to_string();
    }
    let inspector = if insp.inspector_name.trim().is_empty() {
        insp.inspector.as_str()
    } else {
        insp.inspector_name.as_str()
    };
    let remark = if insp.remark.trim().is_empty() {
        String::new()
    } else {
        format!(" · 备注：{}", esc(insp.remark.trim()))
    };
    let mut out = format!(
        "<div class=\"rule\"></div><div class=\"note\"><strong>交机验机结论：{}</strong> · 验机人：{} · 时间：{}{}</div>",
        esc(insp.result_label()),
        esc(inspector),
        esc(&fmt_time(&insp.inspected_at)),
        remark
    );
    out.push_str("<table><thead><tr><th>验机项</th><th>结果</th><th>说明</th></tr></thead><tbody>");
    for it in &insp.items {
        let _ = write!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&it.label),
            esc(it.result.label()),
            esc(&it.note)
        );
    }
    out.push_str("</tbody></table>");
    out
}

fn sale_status_label(status: &str) -> &'static str {
    match status {
        "paid" => "已收清",
        "partial" => "部分收款",
        "credit" => "赊账",
        "refunded" => "已退货",
        "void" => "已作废",
        _ => "已开单",
    }
}

fn payment_method_label(method: &str) -> String {
    match method {
        "cash" => "现金".into(),
        "wechat" => "微信".into(),
        "alipay" => "支付宝".into(),
        "card" => "银行卡".into(),
        _ => method.to_string(),
    }
}

fn sale_receipt_body(detail: &SaleDetail, settings: &StoreSettings) -> String {
    let mut html = String::new();
    let kv = kv_html(&[
        ("单号", detail.order_no.clone()),
        ("时间", fmt_time(&detail.created_at)),
        ("客户", detail.customer.clone()),
        ("状态", sale_status_label(&detail.status).to_string()),
    ]);
    html.push_str(&kv);
    html.push_str("<div class=\"rule\"></div><div class=\"sale-items\">");
    for item in &detail.items {
        let returned = if item.returned_qty > 0 {
            format!(" 已退{}", item.returned_qty)
        } else {
            String::new()
        };
        let _ = write!(
            html,
            "<div class=\"sale-item\"><div class=\"item-name\">{}</div>\
             <div class=\"item-calc\"><span>{}</span><span>×{}{}</span><span class=\"num\">{}</span></div>\
             <div class=\"code\">{} 编码</div></div>",
            esc(&item.name),
            money(item.unit_price),
            item.qty,
            returned,
            money(item.unit_price.saturating_mul(item.qty.saturating_sub(item.returned_qty))),
            esc(&item.part_id.chars().take(8).collect::<String>()),
        );
    }
    html.push_str("</div>");
    let _ = write!(
        html,
        "<div class=\"totals\">\
           <div class=\"row\"><span>商品合计</span><span>{subtotal}</span></div>\
           <div class=\"row\"><span>优惠</span><span>-{discount}</span></div>\
           <div class=\"row grand\"><span>应收合计</span><span>{total}</span></div>\
           <div class=\"row\"><span>已收净额</span><span>{paid}</span></div>\
         </div>",
        subtotal = money(detail.items.iter().map(|i| i.unit_price.saturating_mul(i.qty)).sum()),
        discount = money(detail.discount),
        total = money(detail.total),
        paid = money(detail.paid),
    );
    if !detail.payments.is_empty() {
        html.push_str("<div class=\"rule\"></div><table><thead><tr><th>收退款记录</th><th>方式</th><th class=\"num\">金额</th></tr></thead><tbody>");
        for p in &detail.payments {
            let kind = if p.amount < 0 || p.kind == "refund" { "退款" } else { "收款" };
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
                kind,
                esc(&payment_method_label(&p.method)),
                money(p.amount)
            );
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("<div class=\"foot-center\">感谢惠顾，请妥善保管本收据作为售后凭证。</div>");
    if !settings.store_phone.trim().is_empty() {
        let _ = write!(
            html,
            "<div class=\"foot-center\">门店电话：{}</div>",
            esc(settings.store_phone.trim())
        );
    }
    html
}

fn preview_optional(value: &str) -> String {
    if value.trim().is_empty() { "—".into() } else { value.to_string() }
}

fn preview_store(settings: &StoreSettings, thermal: bool, title: &str, subtitle: String) -> PrintPreview {
    PrintPreview {
        title: title.to_string(),
        subtitle,
        thermal,
        store_name: if settings.store_name.trim().is_empty() { "FixStock 手机维修".into() } else { settings.store_name.clone() },
        store_phone: settings.store_phone.trim().to_string(),
        store_address: settings.store_address.trim().to_string(),
        ..Default::default()
    }
}

fn preview_repair_fields(detail: &RepairDetail, meta: &RepairPrintMeta, with_status: bool) -> Vec<(String, String)> {
    let mut fields = vec![
        ("登记时间".to_string(), fmt_time(&meta.created_at)),
        ("客户姓名".to_string(), detail.customer.clone()),
        ("联系电话".to_string(), preview_optional(&meta.phone)),
        ("送修设备".to_string(), preview_optional(&detail.device)),
        ("IMEI / 序列号".to_string(), preview_optional(&meta.imei)),
        ("故障描述".to_string(), preview_optional(&detail.fault_desc)),
    ];
    if with_status {
        fields.push(("状态".to_string(), detail.status.label().to_string()));
    }
    fields
}

fn preview_repair_table(detail: &RepairDetail) -> PrintPreviewTable {
    let columns = vec!["项目".into(), "数量".into(), "单价".into(), "优惠".into(), "小计".into()];
    let rows = if detail.quote.is_empty() {
        vec![vec!["暂未报价，费用以实际检测后确认为准。".into(), String::new(), String::new(), String::new(), String::new()]]
    } else {
        detail.quote.iter().map(|(name, qty, price, _, _, discount)| {
            let gross = price.saturating_mul(*qty);
            let net = (gross - *discount).max(0);
            vec![
                name.clone(),
                qty.to_string(),
                money(*price),
                if *discount > 0 { format!("-{}", money(*discount)) } else { "—".into() },
                money(net),
            ]
        }).collect()
    };
    PrintPreviewTable { columns, rows }
}

fn preview_quote_summary(detail: &RepairDetail) -> Vec<(String, String, bool)> {
    let gross: Cents = detail.quote.iter().map(|(_, qty, price, _, _, _)| price.saturating_mul(*qty)).sum();
    let line_discount: Cents = detail.quote.iter().map(|(_, _, _, _, _, discount)| *discount).sum();
    let after_lines = (gross - line_discount).max(0);
    let order_discount = (after_lines - detail.quoted_fee).max(0);
    if line_discount > 0 || order_discount > 0 || detail.warranty_free {
        let mut rows = vec![("项目小计".to_string(), money(gross), false)];
        if line_discount > 0 {
            rows.push(("明细优惠".into(), format!("-{}", money(line_discount)), false));
        }
        if detail.warranty_free || order_discount > 0 {
            rows.push((
                if detail.warranty_free { "质保免单" } else { "整单优惠" }.into(),
                format!("-{}", money(order_discount)),
                false,
            ));
        }
        rows.push(("应收合计".into(), money(detail.quoted_fee), true));
        rows
    } else {
        vec![("报价合计".into(), money(detail.quoted_fee), true)]
    }
}

fn preview_payments(payments: &[PaymentRow], with_time: bool) -> Option<PrintPreviewTable> {
    if payments.is_empty() {
        return None;
    }
    let mut columns = vec!["收退款记录".to_string(), "方式".to_string(), "金额".to_string()];
    if with_time {
        columns.push("时间".into());
    }
    let rows = payments.iter().map(|p| {
        let kind = if p.amount < 0 || p.kind == "refund" { "退款" } else if p.kind == "deposit" { "定金" } else { "收款" };
        let mut row = vec![kind.to_string(), payment_method_label(&p.method), money(p.amount)];
        if with_time {
            row.push(fmt_time(&p.created_at));
        }
        row
    }).collect();
    Some(PrintPreviewTable { columns, rows })
}

fn preview_intake(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> PrintPreview {
    let mut preview = preview_store(
        settings,
        false,
        "维修接机单",
        format!("单号 {} · 请妥善保管", detail.order_no),
    );
    preview.fields = preview_repair_fields(detail, meta, true);
    preview.fields.push(("送修渠道".into(), "到店".into()));
    preview.fields.push(("服务条款".into(), settings.warranty_terms.clone()));
    preview.notes = vec![
        "1. 请妥善保管本接机单，取机时凭单号或本凭证办理。".into(),
        "2. 设备内数据请自行提前备份，维修过程可能涉及恢复出厂或清空数据。".into(),
        "3. 检测报价经您确认后再行维修；不维修时请及时取回设备。".into(),
    ];
    preview.signatures = vec!["客户签字".into(), "接机人".into(), "日期".into()];
    preview
}

fn preview_quote(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> PrintPreview {
    let mut preview = preview_store(
        settings,
        false,
        "维修报价单",
        format!("单号 {} · 客户确认后开始维修", detail.order_no),
    );
    preview.fields = preview_repair_fields(detail, meta, true);
    preview.tables.push(preview_repair_table(detail));
    preview.summary = preview_quote_summary(detail);
    if detail.warranty_free {
        let linked = detail.parent_order_no.as_ref().map(|no| format!("原工单 {no} · ")).unwrap_or_default();
        preview.notes.push(format!("{linked}质保期内返修免单，本单应收为 0 元。"));
    }
    preview.notes.push(format!("质保条款：{}", settings.warranty_terms));
    preview.notes.push("说明：本报价单为检测后确认的维修项目与费用；维修中如发现其他故障，将另行与您确认后再处理。客户确认报价并同意维修后，方开始领料与维修。".into());
    preview.signatures = vec!["客户确认签字".into(), "门店经办人".into(), "确认日期".into()];
    preview
}

fn preview_pickup(detail: &RepairDetail, meta: &RepairPrintMeta, settings: &StoreSettings) -> PrintPreview {
    let mut preview = preview_store(
        settings,
        false,
        "维修取机单 / 质保凭证",
        format!("单号 {} · 请签字确认取机", detail.order_no),
    );
    preview.fields = preview_repair_fields(detail, meta, true);
    preview.tables.push(preview_repair_table(detail));
    let mut summary = preview_quote_summary(detail);
    summary.push(("已收净额".into(), money(detail.paid), false));
    summary.push(("待收余额".into(), money((detail.quoted_fee.max(detail.final_fee) - detail.paid).max(0)), true));
    preview.summary = summary;
    if let Some(table) = preview_payments(&detail.payments, true) {
        preview.tables.push(table);
    }
    match detail.inspection.as_ref() {
        Some(insp) if insp.is_verified() => {
            let inspector = if insp.inspector_name.trim().is_empty() {
                insp.inspector.clone()
            } else {
                insp.inspector_name.clone()
            };
            preview.notes.push(format!(
                "交机验机结论：{}（验机人：{}，时间：{}）{}",
                insp.result_label(),
                inspector,
                fmt_time(&insp.inspected_at),
                if insp.remark.trim().is_empty() {
                    String::new()
                } else {
                    format!(" 备注：{}", insp.remark.trim())
                }
            ));
            preview.tables.push(PrintPreviewTable {
                columns: vec!["验机项".into(), "结果".into(), "说明".into()],
                rows: insp
                    .items
                    .iter()
                    .map(|it| vec![it.label.clone(), it.result.label().into(), it.note.clone()])
                    .collect(),
            });
        }
        Some(_) => preview.notes.push("交机验机：尚未确认交机验机清单（待验机）".into()),
        None => preview.notes.push("交机验机：未验机（历史工单未强制补录）".into()),
    }
    match &detail.warranty_end {
        Some(end) if !end.trim().is_empty() => {
            preview.notes.push(format!("质保有效期至：{}", fmt_time(end)));
            preview.notes.push(format!("质保条款：{}", settings.warranty_terms));
        }
        _ => {
            preview.notes.push(format!("质保说明：质保条款为「{}」；质保起止时间以确认取机后的系统记录为准。", settings.warranty_terms));
        }
    }
    preview.notes.push("请在取机时当面检查设备外观、功能及配件；确认无误后签字。质保范围以门店质保条款为准，人为损坏、进水、私自拆修不在质保范围内。".into());
    preview.signatures = vec!["客户签字".into(), "取机日期".into(), "门店经办人".into()];
    preview
}

fn preview_sale(detail: &SaleDetail, settings: &StoreSettings) -> PrintPreview {
    let mut preview = preview_store(
        settings,
        true,
        "零售收据",
        format!("单号 {} · {}", detail.order_no, fmt_time(&detail.created_at)),
    );
    preview.fields = vec![
        ("单号".into(), detail.order_no.clone()),
        ("时间".into(), fmt_time(&detail.created_at)),
        ("客户".into(), detail.customer.clone()),
        ("状态".into(), sale_status_label(&detail.status).to_string()),
    ];
    let rows = detail.items.iter().map(|item| {
        let name = if item.returned_qty > 0 {
            format!("{} 已退{}", item.name, item.returned_qty)
        } else {
            item.name.clone()
        };
        vec![
            name,
            item.qty.to_string(),
            money(item.unit_price),
            money(item.unit_price.saturating_mul(item.qty.saturating_sub(item.returned_qty))),
        ]
    }).collect();
    preview.tables.push(PrintPreviewTable {
        columns: vec!["商品".into(), "数量".into(), "单价".into(), "小计".into()],
        rows,
    });
    let subtotal: Cents = detail.items.iter().map(|i| i.unit_price.saturating_mul(i.qty)).sum();
    preview.summary = vec![
        ("商品合计".into(), money(subtotal), false),
        ("优惠".into(), format!("-{}", money(detail.discount)), false),
        ("应收合计".into(), money(detail.total), true),
        ("已收净额".into(), money(detail.paid), false),
    ];
    if let Some(table) = preview_payments(&detail.payments, false) {
        preview.tables.push(table);
    }
    preview.notes.push("感谢惠顾，请妥善保管本收据作为售后凭证。".into());
    if !settings.store_phone.trim().is_empty() {
        preview.notes.push(format!("门店电话：{}", settings.store_phone.trim()));
    }
    preview
}

/// 生成打印 HTML 到当前数据库旁的 `prints/` 目录，并返回应用内预览数据；
/// 不在此处打开浏览器，仅在用户明确点击「打开系统打印」后才调起外部预览。
pub fn prepare_print(
    pool: &SqlitePool,
    auth: &AuthContext,
    settings: &StoreSettings,
    doc: &PrintDocument,
) -> Result<PrintReady> {
    let dir = prints_dir(pool)?;
    std::fs::create_dir_all(&dir)?;
    let (file_stem, html, title, preview) = match doc {
        PrintDocument::RepairIntake(id) => {
            let detail = service::repair_detail(pool, auth, id)?;
            let meta = repair_meta(pool, &detail.id);
            let preview = preview_intake(&detail, &meta, settings);
            let html = page_shell(
                settings,
                "维修接机单",
                &format!("单号 {} · 请妥善保管", detail.order_no),
                &repair_intake_body(&detail, &meta, settings),
                false,
            );
            (format!("repair-intake-{}", detail.order_no), html, "维修接机单", preview)
        }
        PrintDocument::RepairQuote(id) => {
            let detail = service::repair_detail(pool, auth, id)?;
            let meta = repair_meta(pool, &detail.id);
            let preview = preview_quote(&detail, &meta, settings);
            let html = page_shell(
                settings,
                "维修报价单",
                &format!("单号 {} · 客户确认后开始维修", detail.order_no),
                &repair_quote_body(&detail, &meta, settings),
                false,
            );
            (format!("repair-quote-{}", detail.order_no), html, "维修报价单", preview)
        }
        PrintDocument::RepairPickup(id) => {
            let detail = service::repair_detail(pool, auth, id)?;
            let meta = repair_meta(pool, &detail.id);
            let preview = preview_pickup(&detail, &meta, settings);
            let html = page_shell(
                settings,
                "维修取机单 / 质保凭证",
                &format!("单号 {} · 请签字确认取机", detail.order_no),
                &repair_pickup_body(&detail, &meta, settings),
                false,
            );
            (format!("repair-pickup-{}", detail.order_no), html, "维修取机单", preview)
        }
        PrintDocument::SaleReceipt(id) => {
            let detail = service::sale_detail(pool, auth, id)?;
            let preview = preview_sale(&detail, settings);
            let html = page_shell(
                settings,
                "零售收据",
                &format!("单号 {} · {}", detail.order_no, fmt_time(&detail.created_at)),
                &sale_receipt_body(&detail, settings),
                true,
            );
            (format!("sale-receipt-{}", detail.order_no), html, "零售收据", preview)
        }
    };
    let safe: String = file_stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    // 每次打印使用独立文件，避免同一单据的并发预览互相覆盖（也避免测试并行时读到别人的文件）。
    let unique: String = new_id()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect();
    let path = dir.join(format!("{safe}-{unique}.html"));
    std::fs::write(&path, html)?;
    Ok(PrintReady { title: title.to_string(), path: path.display().to_string(), preview })
}

pub(crate) fn ensure_print_path(path: &str) -> Result<()> {
    ensure(!path.trim().is_empty(), "打印文件路径为空")?;
    Ok(())
}

/// 调起系统默认浏览器打开打印友好的 HTML，并由页面自动唤起打印预览。
pub fn launch_print_preview(path: &str) -> Result<()> {
    ensure_print_path(path)?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", path])
            .spawn()
            .map_err(|e| AppError::msg(format!("无法调起系统打印预览：{e}")))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::msg(format!("无法调起系统打印预览：{e}")))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::msg(format!("无法调起系统打印预览：{e}")))?;
        Ok(())
    }
}
