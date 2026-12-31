package org.quitlock.testapp.pages;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/**
 * Shows the web page in the extra "url" and logs how that went, under the
 * tag QuitLockPages, for AppPagesTest to read: the error in Chromium's
 * words, or that the page loaded.
 */
public class Main extends Activity {
    private static final String TAG = "QuitLockPages";
    private WebView web;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        web.setWebViewClient(new WebViewClient() {
            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request.isForMainFrame()) Log.i(TAG, request.getUrl() + " failed " + error.getDescription());
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                Log.i(TAG, url + " finished");
            }
        });
        setContentView(web);
        load(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        load(intent);
    }

    private void load(Intent intent) {
        String url = intent.getStringExtra("url");
        if (url != null) web.loadUrl(url);
    }
}
