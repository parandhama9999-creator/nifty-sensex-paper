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

/** Shows assets/index.html and fetches NSE's public prices for it. Never logs in anywhere, never sends an order. */
public final class Main extends Activity {
    private static final String API = "https://www.nseindia.com/api/";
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
            JSONObject out = new JSONObject();
            JSONArray steps = new JSONArray();
            try {
                out.put("steps", steps);
                String a = fetch("allIndices", "Nifty ధర", steps);
                String b = fetch("option-chain-contract-info?symbol=NIFTY", "Expiry తేదీలు", steps);
                if (a != null && b != null) {
                    JSONObject m = new JSONObject(Core.scan(a, b));
                    out.put("market", m);
                    if (!m.has("error")) {
                        String c = fetch("option-chain-v3?type=Indices&symbol=NIFTY&expiry=" + URLEncoder.encode(m.getString("expiry"), "UTF-8"), "Option ధరలు", steps);
                        if (c != null) out.put("chain", new JSONObject(Core.quotes(c, m.getDouble("open"))));
                    }
                }
            } catch (Throwable e) {
                try { out.put("error", String.valueOf(e)); } catch (Exception ignored) { }
            }
            String js = "show(" + JSONObject.quote(out.toString()) + ")";
            runOnUiThread(() -> { if (!isDestroyed()) web.evaluateJavascript(js, null); });
        });
    }

    private static String fetch(String path, String name, JSONArray steps) throws Exception {
        JSONObject s = new JSONObject().put("name", name).put("ok", false);
        steps.put(s);
        long t = System.nanoTime();
        HttpURLConnection c = (HttpURLConnection) new URL(API + path).openConnection();
        try {
            c.setConnectTimeout(20000);
            c.setReadTimeout(20000);
            c.setUseCaches(false);
            c.setRequestProperty("User-Agent", "Mozilla/5.0");
            c.setRequestProperty("Accept", "application/json");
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
