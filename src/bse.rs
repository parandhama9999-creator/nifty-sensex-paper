//! SENSEX: reads the index from Yahoo Finance, and expiries and option prices from BSE's public JSON answers.
use crate::nse::{num, Date, Market, IST};
use crate::plan::Quote;
use serde_json::Value;

/// `index`: Yahoo daily chart of ^BSESN. `expiries`: BSE's expiry list.
pub fn market(index: &str, expiries: &str) -> Result<Market, String> {
    let a: Value = serde_json::from_str(index).map_err(|_| "Sensex: JSON కాదు")?;
    let c: Value = serde_json::from_str(expiries).map_err(|_| "Expiry: JSON కాదు")?;
    let r = &a["chart"]["result"][0];
    let now = r["meta"]["regularMarketTime"].as_i64().ok_or("Sensex సమయం లేదు")?;
    let date = Date::ist(now);
    let bars = r["timestamp"].as_array().ok_or("Sensex ధరలు లేవు")?;
    let i = bars.iter().rposition(|t| t.as_i64().is_some_and(|t| Date::ist(t) == date)).ok_or("ఈరోజు Sensex ధర లేదు")?;
    let y = bars[..i].iter().rposition(|t| t.as_i64().is_some_and(|t| Date::ist(t) != date)).ok_or("నిన్నటి close లేదు")?;
    let q = &r["indicators"]["quote"][0];
    let (open, prev, last) = (num(&q["open"][i]), num(&q["close"][y]), num(&r["meta"]["regularMarketPrice"]));
    if open <= 0.0 { return Err("Sensex open ఇంకా రాలేదు".into()); }
    if prev <= 0.0 { return Err("నిన్నటి close లేదు".into()); }
    let (expiry, expiry_date) = c["Table1"].as_array().ok_or("expiry జాబితా లేదు")?.iter()
        .filter_map(|e| { let s = e["ExpiryDate"].as_str()?; Some((s.trim().to_string(), Date::parse(s)?)) })
        .filter(|e| e.1.day() >= date.day()).min_by_key(|e| e.1.day()).ok_or("ముందున్న expiry లేదు")?;
    let s = (now + IST).rem_euclid(86400);
    Ok(Market { vix: None, time: format!("{:02}:{:02}", s / 3600, s / 60 % 60), open, prev, last, dte: expiry_date.day() - date.day(), expiry, expiry_date, date })
}

/// BSE's option chain. Call columns start with C_, put columns have no prefix.
pub fn chain(json: &str) -> Result<(String, Vec<Quote>), String> {
    let v: Value = serde_json::from_str(json).map_err(|_| "Option ధరలు: JSON కాదు")?;
    let mut q = vec![];
    for row in v["Table"].as_array().ok_or("option ధరలు లేవు")? {
        let strike = num(&row["Strike_Price1"]);
        for (kind, p) in [('P', ""), ('C', "C_")] {
            let x = |k: &str| num(&row[format!("{p}{k}")]);
            if strike > 0.0 && x("Vol_Traded") > 0.0 {
                q.push(Quote { kind, strike, bid: x("BidPrice"), ask: x("OfferPrice"), last: x("Last_Trd_Price") });
            }
        }
    }
    if q.is_empty() { return Err("option ధరలు ఖాళీ".into()); }
    Ok((String::new(), q))
}
