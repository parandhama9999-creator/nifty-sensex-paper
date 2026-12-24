//! Reads NSE's public JSON answers. Fetching them is the caller's job.
use crate::plan::Quote;
use serde_json::Value;

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.replace(',', "").trim().parse().ok())).unwrap_or(0.0)
}

/// Days since 1970-01-01.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

#[derive(Clone, Debug, PartialEq)]
pub struct Date { pub y: i64, pub m: i64, pub d: i64 }
impl Date {
    /// "29-Dec-2026"
    pub fn nse(s: &str) -> Option<Date> {
        let mut p = s.trim().split('-');
        let d: i64 = p.next()?.parse().ok()?;
        let mon = p.next()?;
        let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|x| x.eq_ignore_ascii_case(mon))? as i64 + 1;
        let y = p.next()?.parse().ok()?;
        (p.next().is_none() && (1..=31).contains(&d)).then_some(Date { y, m, d })
    }
    pub fn iso(&self) -> String { format!("{:04}-{:02}-{:02}", self.y, self.m, self.d) }
    pub fn day(&self) -> i64 { days(self.y, self.m, self.d) }
}

pub struct Market { pub date: Date, pub time: String, pub open: f64, pub prev: f64, pub last: f64, pub vix: f64, pub expiry: String, pub dte: i64 }

pub fn market(indices: &str, contracts: &str) -> Result<Market, String> {
    let a: Value = serde_json::from_str(indices).map_err(|_| "allIndices: JSON కాదు")?;
    let c: Value = serde_json::from_str(contracts).map_err(|_| "contract-info: JSON కాదు")?;
    let row = |n: &str| a["data"].as_array().and_then(|r| r.iter().find(|x| x["index"] == n)).ok_or(format!("{n} లేదు"));
    let n = row("NIFTY 50")?;
    let ts = a["timestamp"].as_str().ok_or("timestamp లేదు")?;
    let (d, t) = ts.split_once(' ').ok_or("timestamp format")?;
    let date = Date::nse(d).ok_or("timestamp తేదీ")?;
    let (expiry, dte) = c["expiryDates"].as_array().ok_or("expiry జాబితా లేదు")?.iter()
        .filter_map(|e| { let s = e.as_str()?; Some((s.to_string(), Date::nse(s)?.day() - date.day())) })
        .filter(|e| e.1 >= 0).min_by_key(|e| e.1).ok_or("ముందున్న expiry లేదు")?;
    let m = Market { time: t.to_string(), open: num(&n["open"]), prev: num(&n["previousClose"]), last: num(&n["last"]), vix: row("INDIA VIX").map_or(0.0, |v| num(&v["previousClose"])), expiry, dte, date };
    if m.open <= 0.0 || m.prev <= 0.0 { return Err("Nifty open ఇంకా రాలేదు".into()); }
    Ok(m)
}

pub fn chain(json: &str) -> Result<(String, Vec<Quote>), String> {
    let v: Value = serde_json::from_str(json).map_err(|_| "option-chain: JSON కాదు")?;
    let r = &v["records"];
    let mut q = vec![];
    for row in r["data"].as_array().ok_or("option ధరలు లేవు")? {
        for (kind, key) in [('P', "PE"), ('C', "CE")] {
            let z = &row[key];
            if num(&z["strikePrice"]) > 0.0 && num(&z["totalTradedVolume"]) > 0.0 {
                q.push(Quote { kind, strike: num(&z["strikePrice"]), bid: num(&z["buyPrice1"]), ask: num(&z["sellPrice1"]), last: num(&z["lastPrice"]) });
            }
        }
    }
    if q.is_empty() { return Err("option ధరలు ఖాళీ".into()); }
    Ok((r["timestamp"].as_str().unwrap_or("").to_string(), q))
}
