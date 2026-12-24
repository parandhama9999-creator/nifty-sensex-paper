//! Every historical trading day through the Rust plan, against the results of the Python tool (NIFTY, 0.2% gap). Not part of the app.
use papercore::plan::*;
use serde_json::Value;
use std::io::{BufRead, BufReader};
fn main() {
    let (mut n, mut trades, mut bad, mut a, mut b) = (0, 0, 0, 0.0, 0.0);
    for l in BufReader::new(std::fs::File::open(std::env::args().nth(1).expect("file")).unwrap()).lines() {
        let v: Value = serde_json::from_str(&l.unwrap()).unwrap();
        let f = |k: &str| v[k].as_f64().unwrap();
        let day = v["date"].as_str().unwrap();
        // rows: kind, strike, open, high, close
        let q = |g: &dyn Fn(f64, f64, f64, char, f64) -> (f64, f64, f64)| -> Vec<Quote> {
            v["q"].as_array().unwrap().iter().map(|r| { let x = |i: usize| r[i].as_f64().unwrap(); let k = r[0].as_str().unwrap().chars().next().unwrap(); let (bid, ask, last) = g(x(2), x(3), x(4), k, x(1)); Quote { kind: k, strike: x(1), bid, ask, last } }).collect() };
        let s = signal(0.002, f("prev"), f("open"), f("dte") as i64);
        n += 1;
        let got = s.map(|s| enter(s, f("open"), &q(&|o, _, _, _, _| (o * 0.995, o, o))).map_or(0.0, |mut legs| {
            let stops: Vec<_> = legs.iter().map(|g| (g.kind, g.strike, g.stop)).collect();
            tick(&mut legs, &q(&|_, h, _, k, st| (h, stops.iter().find(|x| x.0 == k && x.1 == st).map_or(h, |x| x.2 * 1.02), h)), false);
            tick(&mut legs, &q(&|_, _, c, _, _| (c, c * 1.005, 0.0)), true);
            net(Index::Nifty, day, day, &legs)
        }));
        let want = v["net"].as_f64();
        if let Some(x) = got { trades += 1; a += x; }
        b += want.unwrap_or(0.0);
        let same = match (got, want) { (None, None) => true, (Some(x), Some(y)) => (x - y).abs() < 0.001, _ => false };
        if !same { bad += 1; if bad < 6 { println!("{day} rust {got:?} python {want:?}"); } }
    }
    println!("days {n} trades {trades} rust {a:.2} python {b:.2} mismatches {bad}");
    if bad > 0 { std::process::exit(1) }
}
