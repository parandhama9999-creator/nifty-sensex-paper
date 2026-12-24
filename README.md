# Nifty / Sensex paper trader

The plan (`src/plan.rs`), the same for both: on expiry day sell a 1% OTM put and call. When expiry is 1 to 3 days away
and the index opens 0.4% or more from the previous close, sell a 1% OTM put (gap up) or call (gap down). Otherwise no trade.
Nifty prices come from NSE. The Sensex index comes from Yahoo Finance, its expiries and option prices from BSE.

Android app: the plan is in Rust (`src/`), the screen and the price fetching in `android/`.
Paper trading only. It never logs in to a broker and never sends an order.

Build: Actions > APK > Run workflow. The APK appears under Releases.
