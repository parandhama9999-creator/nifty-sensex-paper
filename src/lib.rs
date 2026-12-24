pub mod bse;
pub mod nse;
pub mod plan;

use plan::{find, signal, strikes, Index, Signal, GAP};
use serde_json::{json, Value};

/// Today's signal, before the option prices are known.
pub fn scan(index: Index, prices: &str, expiries: &str) -> Value {
    let market = match index { Index::Nifty => nse::market(prices, expiries), Index::Sensex => bse::market(prices, expiries) };
    match market {
        Err(e) => json!({ "error": e }),
        Ok(m) => {
            let gap = m.open / m.prev - 1.0;
            let s = signal(GAP, m.prev, m.open, m.dte);
            json!({ "date": m.date.iso(), "time": m.time, "open": m.open, "prev": m.prev, "last": m.last, "vix": m.vix, "expiry": m.expiry, "dte": m.dte, "lot": index.lot(&m.expiry_date.iso()),
                "gap": gap, "signal": s.map(Signal::name) })
        }
    }
}

/// Live bid/ask of the 1% strikes on both sides, whatever today's signal is: shows that option prices arrive.
pub fn quotes(index: Index, chain: &str, open: f64) -> Value {
    let quotes = match index { Index::Nifty => nse::chain(chain), Index::Sensex => bse::chain(chain) };
    match quotes {
        Err(e) => json!({ "error": e }),
        Ok((time, q)) => {
            let legs: Vec<Value> = strikes(Signal::Strangle, open, &q).unwrap_or_default().into_iter()
                .filter_map(|(k, s)| find(&q, k, s)).map(|z| json!({ "kind": z.kind.to_string(), "strike": z.strike, "bid": z.bid, "ask": z.ask, "last": z.last })).collect();
            json!({ "time": time, "count": q.len(), "legs": legs })
        }
    }
}

mod android {
    use jni::{objects::{JClass, JString}, sys::jstring, JNIEnv};

    fn index(env: &mut JNIEnv, name: &JString) -> Option<super::Index> { let s: String = env.get_string(name).ok()?.into(); super::Index::named(&s) }

    fn reply(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> Option<serde_json::Value>) -> jstring {
        let v = f(env).unwrap_or_else(|| serde_json::json!({ "error": "app లోపల పొరపాటు" }));
        env.new_string(v.to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw())
    }

    #[no_mangle]
    pub extern "system" fn Java_in_papertrader_nse_Core_scan(mut env: JNIEnv, _: JClass, i: JString, a: JString, b: JString) -> jstring {
        reply(&mut env, |e| { let i = index(e, &i)?; let a: String = e.get_string(&a).ok()?.into(); let b: String = e.get_string(&b).ok()?.into(); Some(super::scan(i, &a, &b)) })
    }

    #[no_mangle]
    pub extern "system" fn Java_in_papertrader_nse_Core_quotes(mut env: JNIEnv, _: JClass, i: JString, a: JString, open: f64) -> jstring {
        reply(&mut env, |e| { let i = index(e, &i)?; let a: String = e.get_string(&a).ok()?.into(); Some(super::quotes(i, &a, open)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NC: &str = r#"{"expiryDates":["29-Dec-2026","05-Jan-2027"]}"#;
    fn nidx(ts: &str, open: f64) -> String { format!(r#"{{"timestamp":"{ts}","data":[{{"index":"NIFTY 50","open":{open},"previousClose":25000,"last":1}},{{"index":"INDIA VIX","previousClose":"12.5"}}]}}"#) }

    #[test] fn nifty_signals() {
        for (ts, open, want) in [("28-Dec-2026 09:16", 25101.0, Some("sell put")), ("28-Dec-2026 09:16", 24899.0, Some("sell call")), ("28-Dec-2026 09:16", 25099.0, None),
            ("28-Dec-2026 09:16", 24901.0, None), ("24-Dec-2026 09:16", 25500.0, None), ("29-Dec-2026 09:16", 25000.0, Some("strangle"))] {
            let v = scan(Index::Nifty, &nidx(ts, open), NC);
            assert_eq!((v["signal"].as_str(), v["lot"].as_f64()), (want, Some(65.0)), "{ts} {open} {v}");
        }
        assert_eq!(scan(Index::Nifty, &nidx("30-Dec-2026 09:16", 25000.0), NC)["dte"], 6); // across the year end
    }
    #[test] fn nifty_bad_answers_are_errors_not_crashes() {
        for (a, b) in [("", ""), ("<html>", NC), ("{}", NC), (&nidx("28-Dec-2026 09:16", 0.0)[..], NC), (&nidx("nonsense", 1.0)[..], NC), (&nidx("28-Dec-2026 09:16", 25000.0)[..], "{}")] { assert!(scan(Index::Nifty, a, b)["error"].is_string(), "{a}"); }
        for a in ["", "{}", r#"{"records":{"data":[]}}"#] { assert!(quotes(Index::Nifty, a, 25000.0)["error"].is_string()); }
    }

    const C: &str = r#"{"Table1":[{"ExpiryDate":"31 Dec 2026"},{"ExpiryDate":"07 Jan 2027"}]}"#;
    const DAY: i64 = 86400;
    const MON: i64 = 1798429500; // Mon 28 Dec 2026, 09:15 IST
    fn idx(day: i64, open: &str) -> String {
        format!(r#"{{"chart":{{"result":[{{"meta":{{"regularMarketTime":{},"regularMarketPrice":1}},"timestamp":[{},{day}],"indicators":{{"quote":[{{"open":[1,{open}],"close":[80000,null]}}]}}}}]}}}}"#, day + 60, day - DAY)
    }

    #[test] fn sensex_signals() {
        for (day, open, want) in [(MON, "80321", Some("sell put")), (MON, "79679", Some("sell call")), (MON, "80319", None), (MON, "79681", None),
            (MON - 4 * DAY, "81000", None), (MON + 3 * DAY, "80000", Some("strangle"))] {
            let v = scan(Index::Sensex, &idx(day, open), C);
            assert_eq!(v["signal"].as_str(), want, "{day} {open} {v}");
        }
        let v = scan(Index::Sensex, &idx(MON, "80321"), C);
        assert_eq!((v["date"].as_str(), v["time"].as_str(), v["dte"].as_i64(), v["lot"].as_f64()), (Some("2026-12-28"), Some("09:16"), Some(3), Some(20.0)));
        let v = scan(Index::Sensex, &idx(MON + 4 * DAY, "80000"), C); // across the year end, new lot size
        assert_eq!((v["date"].as_str(), v["dte"].as_i64(), v["lot"].as_f64()), (Some("2027-01-01"), Some(6), Some(25.0)));
    }
    #[test] fn sensex_option_prices() {
        let c = r#"{"Table":[{"Strike_Price1":"79,200.00","Vol_Traded":"5","BidPrice":"10.5","OfferPrice":"11","Last_Trd_Price":"10.8"},{"Strike_Price1":"80,800.00","C_Vol_Traded":"5","C_BidPrice":"20.5","C_OfferPrice":"21","C_Last_Trd_Price":"20.8"}]}"#;
        let v = quotes(Index::Sensex, c, 80000.0);
        assert_eq!((v["legs"][0]["kind"].as_str(), v["legs"][0]["bid"].as_f64(), v["legs"][1]["kind"].as_str(), v["legs"][1]["ask"].as_f64()), (Some("P"), Some(10.5), Some("C"), Some(21.0)), "{v}");
    }
    #[test] fn sensex_bad_answers_are_errors_not_crashes() {
        let good = idx(MON, "80000");
        for (a, b) in [("", ""), ("<html>", C), ("{}", C), (&idx(MON, "null")[..], C), (&good[..], "{}"), (&good[..], r#"{"Table1":[{"ExpiryDate":"soon"}]}"#)] { assert!(scan(Index::Sensex, a, b)["error"].is_string(), "{a}"); }
        for a in ["", "{}", r#"{"Table":[]}"#] { assert!(quotes(Index::Sensex, a, 80000.0)["error"].is_string()); }
    }
}
