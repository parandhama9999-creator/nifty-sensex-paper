//! The NIFTY gap / expiry-strangle plan. Same arithmetic as paper_trader.py; examples/parity.rs checks it.
pub const LOT: f64 = 65.0;
pub const GAP: f64 = 0.002;
pub const WIDE: f64 = 0.004; // side record only
pub const MAX_DTE: i64 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Signal { SellPut, SellCall, Strangle }

impl Signal {
    pub fn name(self) -> &'static str {
        match self { Signal::SellPut => "sell put", Signal::SellCall => "sell call", Signal::Strangle => "strangle" }
    }
    pub fn stop(self) -> f64 { if self == Signal::Strangle { 1.5 } else { 0.5 } }
    fn legs(self) -> &'static [(char, f64)] {
        match self { Signal::SellPut => &[('P', -0.01)], Signal::SellCall => &[('C', 0.01)], Signal::Strangle => &[('P', -0.01), ('C', 0.01)] }
    }
}

pub fn signal(prev: f64, open: f64, dte: i64) -> Option<Signal> {
    let gap = open / prev - 1.0;
    if dte == 0 { return Some(Signal::Strangle); }
    if gap.abs() < GAP || dte > MAX_DTE { return None; }
    Some(if gap > 0.0 { Signal::SellPut } else { Signal::SellCall })
}

/// Would the 0.4% side record have taken this trade too?
pub fn in_wide(s: Signal, gap: f64) -> bool { s == Signal::Strangle || gap.abs() >= WIDE }

#[derive(Clone, Debug)]
pub struct Quote { pub kind: char, pub strike: f64, pub bid: f64, pub ask: f64, pub last: f64 }

pub fn find(q: &[Quote], kind: char, strike: f64) -> Option<&Quote> { q.iter().find(|x| x.kind == kind && x.strike == strike) }

/// Listed strike nearest to 1% away from the index open; None when nothing is close enough.
pub fn strikes(s: Signal, open: f64, q: &[Quote]) -> Option<Vec<(char, f64)>> {
    s.legs().iter().map(|&(k, off)| {
        let want = open * (1.0 + off);
        let mut best: Option<f64> = None;
        for x in q.iter().filter(|x| x.kind == k) {
            if best.map_or(true, |b| (x.strike - want).abs() < (b - want).abs()) { best = Some(x.strike); }
        }
        best.filter(|b| (b / open - 1.0 - off).abs() < 0.006).map(|b| (k, b))
    }).collect()
}

#[derive(Clone, Debug)]
pub struct Leg { pub kind: char, pub strike: f64, pub sell: f64, pub stop: f64, pub mark: f64, pub buy: Option<f64>, pub stopped: bool }

pub fn enter(s: Signal, open: f64, q: &[Quote]) -> Option<Vec<Leg>> {
    strikes(s, open, q)?.into_iter().map(|(k, strike)| {
        let bid = find(q, k, strike)?.bid;
        (bid > 0.0).then(|| Leg { kind: k, strike, sell: bid, stop: bid * (1.0 + s.stop()), mark: bid, buy: None, stopped: false })
    }).collect()
}

/// One look at the market: closes legs whose stop was reached, or everything at the end of the day.
pub fn tick(legs: &mut [Leg], q: &[Quote], close: bool) -> bool {
    for g in legs.iter_mut().filter(|g| g.buy.is_none()) {
        let Some(z) = find(q, g.kind, g.strike) else { continue };
        g.mark = if z.ask != 0.0 { z.ask } else { z.last };
        let hit = z.last >= g.stop;
        if hit || close { g.buy = Some(g.mark.max(0.05)); g.stopped = hit; }
    }
    legs.iter().all(|g| g.buy.is_some())
}

/// Brokerage, STT, exchange fee, stamp duty and GST for one option leg. `day` is yyyy-mm-dd.
pub fn cost(day: &str, sell: f64, buy: f64, lot: f64) -> f64 {
    let (s, b) = (sell * lot, buy * lot);
    let stt = if day >= "2026-04-01" { 0.0015 } else if day >= "2024-10-01" { 0.001 } else if day >= "2023-04-01" { 0.000625 } else { 0.0005 };
    let txn = if day >= "2024-10-01" { 0.0003553 } else { 0.00053 };
    s * stt + b * 0.00003 + ((s + b) * (txn + 1e-6) + 40.0) * 1.18
}

pub fn net(day: &str, legs: &[Leg]) -> f64 {
    legs.iter().map(|g| { let b = g.buy.unwrap_or(g.mark); (g.sell - b) * LOT - cost(day, g.sell, b, LOT) }).sum()
}
