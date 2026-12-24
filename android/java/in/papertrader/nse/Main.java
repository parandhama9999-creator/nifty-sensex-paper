package in.papertrader.nse;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.os.Bundle;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONObject;

/** Shows assets/index.html and fetches public prices (NSE, BSE, Yahoo Finance) for it. Never logs in anywhere, never sends an order. */
public final class Main extends Activity {
    private static final String NSE = "https://www.nseindia.com/api/";
    private static final String BSE = "https://api.bseindia.com/BseIndiaAPI/api/";
    private final ExecutorService work = Executors.newSingleThreadExecutor();
    private WebView web;

    @SuppressLint("SetJavaScriptEnabled")
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (getActionBar() != null) getActionBar().hide();
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) { return true; }
        });
        web.addJavascriptInterface(this, "App");
        setContentView(web);
        web.loadUrl("file:///android_asset/index.html");
    }

    @Override protected void onDestroy() {
        work.shutdownNow();
        web.destroy();
        super.onDestroy();
    }

    @JavascriptInterface public void check() {
        work.execute(() -> {
            JSONArray all = new JSONArray().put(check("NIFTY", NSE + "allIndices", NSE + "option-chain-contract-info?symbol=NIFTY",
                NSE + "option-chain-v3?type=Indices&symbol=NIFTY&expiry="));
            all.put(check("SENSEX", "https://query1.finance.yahoo.com/v8/finance/chart/%5EBSESN?range=5d&interval=1d", BSE + "ddlExpiry_IV/w?ProductType=IO&scrip_cd=1",
                BSE + "DerivOptionChain_IV/w?scrip_cd=1&strprice=0&Expiry="));
            String js = "show(" + JSONObject.quote(all.toString()) + ")";
            runOnUiThread(() -> { if (!isDestroyed()) web.evaluateJavascript(js, null); });
        });
    }

    /** One index: its price, its expiry dates, then the option prices of the nearest expiry (added to the end of `chain`). */
    private static JSONObject check(String index, String prices, String expiries, String chain) {
        JSONObject out = new JSONObject();
        JSONArray steps = new JSONArray();
        try {
            out.put("index", index).put("steps", steps);
            String a = fetch(prices, "Index ధర", steps);
            String b = fetch(expiries, "Expiry తేదీలు", steps);
            if (a != null && b != null) {
                JSONObject m = new JSONObject(Core.scan(index, a, b));
                out.put("market", m);
                if (!m.has("error")) {
                    String c = fetch(chain + URLEncoder.encode(m.getString("expiry"), "UTF-8"), "Option ధరలు", steps);
                    if (c != null) out.put("chain", new JSONObject(Core.quotes(index, c, m.getDouble("open"))));
                }
            }
        } catch (Throwable e) {
            try { out.put("error", String.valueOf(e)); } catch (Exception ignored) { }
        }
        return out;
    }

    private static String fetch(String url, String name, JSONArray steps) throws Exception {
        JSONObject s = new JSONObject().put("name", name).put("ok", false);
        steps.put(s);
        long t = System.nanoTime();
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setConnectTimeout(20000);
            c.setReadTimeout(20000);
            c.setUseCaches(false);
            c.setRequestProperty("User-Agent", "Mozilla/5.0");
            c.setRequestProperty("Accept", "application/json");
            if (url.startsWith(BSE)) c.setRequestProperty("Referer", "https://www.bseindia.com/");
            int code = c.getResponseCode();
            s.put("code", code);
            if (code != 200) return null;
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            try (InputStream i = c.getInputStream()) {
                byte[] buf = new byte[16384];
                for (int n; (n = i.read(buf)) > 0; ) o.write(buf, 0, n);
            }
            s.put("kb", o.size() / 1024).put("ok", true);
            return o.toString("UTF-8");
        } catch (IOException e) {
            s.put("why", e.getClass().getSimpleName());
            return null;
        } finally {
            s.put("ms", (System.nanoTime() - t) / 1000000);
            c.disconnect();
        }
    }
}
