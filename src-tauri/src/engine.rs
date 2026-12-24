use super::model::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Debug)]
pub struct Rule {
    pub key: String,
    pub op: String,
    #[serde(default)]
    pub a: String,
    #[serde(default)]
    pub b: String,
    pub hard: bool,
    pub weight: u32,
}
#[derive(Serialize, Debug)]
pub struct Detail {
    pub points: f64,
    pub reason: String,
    pub pass: bool,
}
#[derive(Serialize, Debug)]
pub struct Match {
    pub id: i64,
    pub score: f64,
    pub details: Vec<Detail>,
    pub eligible: bool,
}
fn bound(s: &str) -> Result<f64> {
    s.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0. && *v <= 1e12)
        .ok_or("请输入有效的非负数".into())
}
fn check(rule: &Rule) -> Result<()> {
    let f = field(&rule.key)?;
    let a = rule.a.trim();
    let b = rule.b.trim();
    if !(1..=10).contains(&rule.weight) {
        return Err("权重应在 1–10 之间".into());
    }
    if matches!(rule.op.as_str(), "known" | "missing") {
        return Ok(());
    }
    if f.kind == "text" {
        if matches!(rule.op.as_str(), "is" | "contains" | "one")
            && a.split('|').all(|s| !s.trim().is_empty())
        {
            return Ok(());
        }
        return Err("请填写文本条件".into());
    }
    match rule.op.as_str() {
        "equal" => {
            bound(a)?;
        }
        "near" => {
            bound(a)?;
            if bound(b)? <= 0. {
                return Err("允许偏差应大于 0".into());
            }
        }
        "min" | "max" => {
            if bound(a)? >= bound(b)? {
                return Err("评分上限应大于下限".into());
            }
        }
        "between" | "cover" => {
            if (a.is_empty() && b.is_empty())
                || (rule.op == "cover" && (a.is_empty() || b.is_empty()))
            {
                return Err("请填写区间".into());
            }
            if !a.is_empty() {
                bound(a)?;
            }
            if !b.is_empty() {
                bound(b)?;
            }
            if !a.is_empty() && !b.is_empty() && bound(a)? > bound(b)? {
                return Err("下限不能大于上限".into());
            }
        }
        _ => return Err("未知匹配方式".into()),
    }
    Ok(())
}
fn yes(pass: bool) -> Detail {
    Detail {
        points: if pass { 100. } else { 0. },
        reason: if pass { "满足" } else { "不满足" }.into(),
        pass,
    }
}
fn evaluate(row: &Row, r: &Rule) -> Result<Detail> {
    let value = row.get(&r.key);
    if r.op == "known" {
        return Ok(yes(value.is_some()));
    }
    if r.op == "missing" {
        return Ok(yes(value.is_none()));
    }
    let Some(v) = value else {
        return Ok(Detail {
            pass: false,
            points: 0.,
            reason: "参数未知".into(),
        });
    };
    let a = r.a.trim().to_lowercase();
    match r.op.as_str() {
        "is" => return Ok(yes(v.to_lowercase() == a)),
        "contains" => return Ok(yes(v.to_lowercase().contains(&a))),
        "one" => return Ok(yes(a.split('|').any(|x| v.to_lowercase() == x.trim()))),
        _ => (),
    }
    let spans = if field(&r.key)?.kind == "range" {
        intervals(v)?
    } else {
        let n = bound(v)?;
        vec![(n, n)]
    };
    let low = if a.is_empty() { 0. } else { bound(&a)? };
    let high = if r.b.trim().is_empty() {
        f64::INFINITY
    } else {
        bound(&r.b)?
    };
    let test = match r.op.as_str() {
        "equal" => yes(spans.iter().any(|&(l, h)| l <= low && low <= h)),
        "cover" => yes(spans.iter().any(|&(l, h)| l <= low && high <= h)),
        "between" => yes(spans.iter().any(|&(l, h)| l <= high && h >= low)),
        "near" => {
            let delta = spans
                .iter()
                .map(|&(l, h)| low.clamp(l, h) - low)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap();
            Detail {
                points: (1. - delta.abs() / high).max(0.) * 100.,
                pass: delta.abs() <= high,
                reason: format!("目标 {low}，偏差 {delta:+.3}"),
            }
        }
        _ => {
            let up = r.op == "max";
            let best = spans
                .iter()
                .filter(|&&(l, h)| l <= high && h >= low)
                .map(|&(l, h)| if up { h.min(high) } else { l.max(low) })
                .reduce(if up { f64::max } else { f64::min });
            if let Some(x) = best {
                let fraction = if up {
                    (x - low) / (high - low)
                } else {
                    (high - x) / (high - low)
                };
                Detail {
                    pass: true,
                    points: 100. * fraction,
                    reason: format!(
                        "区间内取 {x}，距理想值 {:.3}",
                        if up { high - x } else { x - low }
                    ),
                }
            } else {
                Detail {
                    pass: false,
                    points: 0.,
                    reason: format!("超出 {low}–{high}"),
                }
            }
        }
    };
    Ok(test)
}
pub fn search(data: &[Record], query: &str, rules: &[Rule], rank: bool) -> Result<Vec<Match>> {
    for (i, r) in rules.iter().enumerate() {
        check(r).map_err(|e| format!("条件 {} · {e}", i + 1))?;
    }
    let terms: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut result = vec![];
    for row in data {
        if !terms
            .iter()
            .all(|q| row.data.values().any(|v| v.to_lowercase().contains(q)))
        {
            continue;
        }
        let mut details = vec![];
        let (mut sum, mut weights, mut eligible) = (0., 0., true);
        for r in rules {
            let d = evaluate(&row.data, r)?;
            if !d.pass && (r.hard || !rank) {
                eligible = false;
            }
            sum += d.points * r.weight as f64;
            weights += r.weight as f64;
            if rank {
                details.push(d)
            } else if !eligible {
                break;
            }
        }
        if rank || eligible {
            result.push(Match {
                id: row.id,
                score: if weights == 0. { 100. } else { sum / weights },
                details,
                eligible,
            })
        }
    }
    if rank {
        result.sort_by(|a, b| {
            b.eligible
                .cmp(&a.eligible)
                .then(b.score.total_cmp(&a.score))
        })
    }
    Ok(result)
}
