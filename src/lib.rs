pub mod nse;
pub mod plan;

use plan::{find, in_wide, signal, strikes, Signal};
use serde_json::{json, Value};

/// Today's signal, before the option prices are known.
pub fn scan(indices: &str, contracts: &str) -> Value {
    match nse::market(indices, contracts) {
        Err(e) => json!({ "error": e }),
        Ok(m) => {
            let gap = m.open / m.prev - 1.0;
            let s = signal(m.prev, m.open, m.dte);
            json!({ "date": m.date.iso(), "time": m.time, "open": m.open, "prev": m.prev, "last": m.last, "vix": m.vix, "expiry": m.expiry, "dte": m.dte,
                "gap": gap, "signal": s.map(Signal::name), "wide": s.map(|s| in_wide(s, gap)) })
        }
    }
}

/// Live bid/ask of the 1% strikes on both sides, whatever today's signal is: shows that option prices arrive.
pub fn quotes(chain: &str, open: f64) -> Value {
    match nse::chain(chain) {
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

    fn reply(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> Option<serde_json::Value>) -> jstring {
        let v = f(env).unwrap_or_else(|| serde_json::json!({ "error": "app లోపల పొరపాటు" }));
        env.new_string(v.to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw())
    }

    #[no_mangle]
    pub extern "system" fn Java_in_papertrader_nse_Core_scan(mut env: JNIEnv, _: JClass, a: JString, b: JString) -> jstring {
        reply(&mut env, |e| { let a: String = e.get_string(&a).ok()?.into(); let b: String = e.get_string(&b).ok()?.into(); Some(super::scan(&a, &b)) })
    }

    #[no_mangle]
    pub extern "system" fn Java_in_papertrader_nse_Core_quotes(mut env: JNIEnv, _: JClass, a: JString, open: f64) -> jstring {
        reply(&mut env, |e| { let a: String = e.get_string(&a).ok()?.into(); Some(super::quotes(&a, open)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const C: &str = r#"{"expiryDates":["29-Dec-2026","05-Jan-2027"]}"#;
    fn idx(ts: &str, open: f64) -> String { format!(r#"{{"timestamp":"{ts}","data":[{{"index":"NIFTY 50","open":{open},"previousClose":25000,"last":1}},{{"index":"INDIA VIX","previousClose":"12.5"}}]}}"#) }

    #[test] fn signals() {
        for (ts, open, want, wide) in [("28-Dec-2026 09:16", 25125.0, Some("sell put"), Some(true)), ("28-Dec-2026 09:16", 25060.0, Some("sell put"), Some(false)), ("28-Dec-2026 09:16", 24900.0, Some("sell call"), Some(true)),
            ("28-Dec-2026 09:16", 25010.0, None, None), ("24-Dec-2026 09:16", 25500.0, None, None), ("29-Dec-2026 09:16", 25000.0, Some("strangle"), Some(true))] {
            let v = scan(&idx(ts, open), C);
            assert_eq!((v["signal"].as_str(), v["wide"].as_bool()), (want, wide), "{ts} {open} {v}");
        }
        assert_eq!(scan(&idx("30-Dec-2026 09:16", 25000.0), C)["dte"], 6); // across the year end
    }
    #[test] fn bad_answers_are_errors_not_crashes() {
        for (a, b) in [("", ""), ("<html>", C), ("{}", C), (&idx("28-Dec-2026 09:16", 0.0)[..], C), (&idx("nonsense", 1.0)[..], C), (&idx("28-Dec-2026 09:16", 25000.0)[..], "{}")] { assert!(scan(a, b)["error"].is_string(), "{a}"); }
        for a in ["", "{}", r#"{"records":{"data":[]}}"#] { assert!(quotes(a, 25000.0)["error"].is_string()); }
    }
}
