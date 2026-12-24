use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

pub type Row = BTreeMap<String, String>;
pub type Result<T> = std::result::Result<T, String>;
#[derive(Deserialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub unit: String,
    pub group: String,
}
impl Field {
    pub fn header(&self) -> String {
        if self.unit.is_empty() {
            self.label.clone()
        } else {
            format!("{} ({})", self.label, self.unit)
        }
    }
}
pub static FIELDS: LazyLock<Vec<Field>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../src/fields.json")).unwrap());
pub fn field(key: &str) -> Result<&'static Field> {
    FIELDS
        .iter()
        .find(|f| f.key == key)
        .ok_or_else(|| format!("未知参数 {key}"))
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Record {
    pub id: i64,
    pub rev: i64,
    pub data: Row,
}

fn number(v: &str) -> Result<f64> {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0. && *n <= 1e12)
        .ok_or_else(|| "请输入 0 到 10¹² 的数值，不含单位".to_owned())
}
pub fn intervals(v: &str) -> Result<Vec<(f64, f64)>> {
    let s = v.replace(['~', '～', '–', '—', '至', '－'], "-");
    let mut items = vec![];
    for item in s.split([',', '，', '、', ';', '；', '/']) {
        let (l, r) = item.split_once('-').unwrap_or((item, item));
        let (a, b) = (number(l)?, number(r)?);
        if a > b {
            return Err("区间下限大于上限".into());
        }
        items.push((a, b))
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = vec![];
    for (a, b) in items {
        if let Some(last) = merged.last_mut().filter(|x| x.1 >= a) {
            last.1 = last.1.max(b)
        } else {
            merged.push((a, b))
        }
    }
    Ok(merged)
}
pub fn clean(input: &Row) -> Result<Row> {
    let mut out = Row::new();
    for (k, raw) in input {
        let f = field(k)?;
        let v = raw.trim();
        if v.is_empty() {
            continue;
        }
        if v.chars().count()
            > if k == "name" || k == "platform" {
                128
            } else {
                2000
            }
            || v.chars()
                .any(|c| c.is_control() && (k == "platform" || !matches!(c, '\n' | '\r' | '\t')))
        {
            return Err(format!("{} 内容过长或有非法字符", f.label));
        }
        let val = match f.kind.as_str() {
            "number" => {
                let n = number(v).map_err(|e| format!("{} · {e}", f.label))?;
                if k == "valves" && n.fract() != 0. {
                    return Err("多路阀路数应为整数".into());
                }
                n.to_string()
            }
            "range" => intervals(v)
                .map_err(|e| format!("{} · {e}，示例 1200, 1300-1500", f.label))?
                .iter()
                .map(|(a, b)| {
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}–{b}")
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
            _ => v.to_string(),
        };
        out.insert(k.clone(), val);
    }
    if !out.contains_key("name") {
        return Err("机型不能为空".into());
    }
    if let (Some(a), Some(b)) = (out.get("minMass"), out.get("maxMass")) {
        if number(a)? > number(b)? {
            return Err("最小使用质量大于最大使用质量".into());
        }
    }
    Ok(out)
}
