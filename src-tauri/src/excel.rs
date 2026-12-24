use super::{db::error, model::*};
use calamine::{open_workbook_auto, Data, Reader};
use rust_xlsxwriter::{Format, FormatAlign, Workbook};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}
pub fn read(path: &Path) -> Result<Sheet> {
    if std::fs::metadata(path).map_err(error)?.len() > 32 * 1024 * 1024 {
        return Err("文件超过 32 MB，请拆分后导入".into());
    }
    let mut book = open_workbook_auto(path).map_err(|e| format!("无法打开工作簿 · {e}"))?;
    let name = book
        .sheet_names()
        .first()
        .ok_or("工作簿没有工作表")?
        .clone();
    let sheet = book.worksheet_range(&name).map_err(error)?;
    if sheet.width() > 128 || sheet.height() > 10001 {
        return Err("首张表最多支持 128 列、10000 条数据，请清理空行和空列".into());
    }
    let mut rows = vec![];
    for (i, row) in sheet.rows().enumerate() {
        let mut cells = vec![];
        for (j, c) in row.iter().enumerate() {
            if let Data::Error(e) = c {
                return Err(format!("第 {} 行第 {} 列有错误 · {e}", i + 1, j + 1));
            }
            // Never let an Excel date serial silently become a dimension or a speed.
            cells.push(match c {
                Data::DateTime(dt) => {
                    let (year, month, day, hour, min, sec, _) = dt.to_ymd_hms_milli();
                    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}")
                }
                _ => c.to_string(),
            })
        }
        rows.push(cells)
    }
    if rows.is_empty() {
        return Err("首张工作表为空".into());
    }
    Ok(Sheet { name, rows })
}
pub fn write(path: &Path, rows: &[Row], keys: &[String], mode: &str) -> Result<()> {
    if keys.is_empty() || keys.len() > FIELDS.len() || !keys.iter().any(|k| k == "name") {
        return Err("请选择要导出的机型和参数".into());
    }
    let mut book = Workbook::new();
    let head = Format::new()
        .set_bold()
        .set_font_color("#FFFFFF")
        .set_background_color("#096952")
        .set_align(FormatAlign::VerticalCenter);
    let zebra = Format::new().set_background_color("#EDF6F2");
    let normal = Format::new();
    let ws = book.add_worksheet();
    let comparison = mode == "compare";
    ws.set_name(match mode {
        "compare" => "机型对比",
        "template" => "整机录入模板",
        _ => "整机参数",
    })
    .map_err(error)?;
    ws.set_row_height(0, 26).map_err(error)?;
    ws.set_freeze_panes(1, if comparison { 2 } else { 1 })
        .map_err(error)?;
    if comparison {
        if rows.len() > 16381 {
            return Err("对比列数超过 Excel 限制".into());
        }
        for (j, title) in ["分类", "参数", "单位"].iter().enumerate() {
            ws.write_string_with_format(0, j as u16, *title, &head)
                .map_err(error)?;
        }
        ws.set_column_width(0, 18)
            .map_err(error)?
            .set_column_width(1, 26)
            .map_err(error)?
            .set_column_width(2, 12)
            .map_err(error)?;
        for (j, row) in rows.iter().enumerate() {
            let col = (j + 3) as u16;
            ws.set_column_width(col, 28)
                .map_err(error)?
                .write_string_with_format(0, col, row.get("name").ok_or("缺少机型")?, &head)
                .map_err(error)?;
        }
    }
    for (j, k) in keys.iter().enumerate() {
        let f = field(k)?;
        if comparison {
            if k == "name" {
                continue;
            }
            let row = j as u32;
            let format = if row.is_multiple_of(2) {
                &zebra
            } else {
                &normal
            };
            for (idx, s) in [&f.group, &f.label, &f.unit].iter().enumerate() {
                ws.write_string_with_format(row, idx as u16, *s, format)
                    .map_err(error)?;
            }
        } else {
            if mode == "template" && f.kind != "number" {
                ws.set_column_format(j as u16, &Format::new().set_num_format("@"))
                    .map_err(error)?;
            }
            ws.set_column_width(j as u16, if f.kind == "number" { 22 } else { 30 })
                .map_err(error)?
                .write_string_with_format(0, j as u16, f.header(), &head)
                .map_err(error)?;
        }
        for (i, data) in rows.iter().enumerate() {
            let Some(v) = data.get(k) else { continue };
            let (r, c) = if comparison {
                (j as u32, (i + 3) as u16)
            } else {
                ((i + 1) as u32, j as u16)
            };
            let format = if r.is_multiple_of(2) { &zebra } else { &normal };
            if f.kind == "number" {
                ws.write_number_with_format(r, c, v.parse::<f64>().map_err(error)?, format)
                    .map_err(error)?;
            } else {
                ws.write_string_with_format(r, c, v, format)
                    .map_err(error)?;
            }
        }
    }
    if !comparison && !rows.is_empty() {
        ws.autofilter(0, 0, rows.len() as u32, (keys.len() - 1) as u16)
            .map_err(error)?;
    }
    if mode == "template" {
        let guide = book.add_worksheet();
        guide
            .set_name("填写说明")
            .map_err(error)?
            .set_column_width(0, 98)
            .map_err(error)?;
        for (i, s) in [
            "请在首张工作表中填写，每行一个机型。机型唯一且必填，其他参数均可留空。",
            "平台可选。填写新平台名称会在写入时创建，同名平台自动复用。增量补空不会覆盖已填写的内容。",
            "未知请留空，零表示已确认数值为零。请严格按表头单位填写，数值列不要带单位。",
            "速度和轮距可填单值、连续区间及多组值，例如 1200, 1300-1600。请将这些列设为文本。",
            "档位示例 16F+8R。轮胎示例 前 12.4-24 / 后 16.9-34。不同配置请在机型中加入后缀。",
            "请使用静态值，公式请粘贴为值。导入时可映射其他列名。",
        ]
        .iter()
        .enumerate()
        {
            guide.write_string(i as u32, 0, *s).map_err(error)?;
        }
    }
    book.save(path)
        .map_err(|e| format!("保存失败，请检查文件是否被占用 · {e}"))
}
