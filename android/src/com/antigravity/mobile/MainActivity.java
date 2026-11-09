package com.antigravity.mobile;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.*;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import java.io.File;
import rikka.shizuku.Shizuku;

public class MainActivity extends Activity {
    private static final int FILECHOOSER_RESULTCODE = 1001;
    private WebView webView;
    private FrameLayout splashLayout;
    private LinearLayout storageBanner;
    private ValueCallback<Uri[]> uploadMessage;
    private Handler handler = new Handler(Looper.getMainLooper());
    private AdbBridge adbBridge;

    private final Shizuku.OnBinderReceivedListener binderReceivedListener = new Shizuku.OnBinderReceivedListener() {
        @Override
        public void onBinderReceived() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    try {
                        if (Shizuku.isPreV11() || Shizuku.getVersion() < 11) return;
                        if (Shizuku.checkSelfPermission() != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                            Shizuku.requestPermission(1002);
                        }
                    } catch (Throwable ignored) {}
                }
            });
        }
    };

    private final Shizuku.OnRequestPermissionResultListener permissionResultListener = new Shizuku.OnRequestPermissionResultListener() {
        @Override
        public void onRequestPermissionResult(int requestCode, int grantResult) {
            // Permission result handled
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        adbBridge = new AdbBridge(this);

        try {
            Shizuku.addBinderReceivedListenerSticky(binderReceivedListener);
            Shizuku.addRequestPermissionResultListener(permissionResultListener);
        } catch (Throwable ignored) {}

        // Universal Permissions Request for Android
        if (Build.VERSION.SDK_INT >= 33) {
            requestPermissions(new String[]{
                    "android.permission.POST_NOTIFICATIONS",
                    "android.permission.READ_MEDIA_IMAGES",
                    "android.permission.READ_MEDIA_VIDEO",
                    "android.permission.CAMERA"
            }, 101);
        } else if (Build.VERSION.SDK_INT >= 23) {
            requestPermissions(new String[]{
                    "android.permission.READ_EXTERNAL_STORAGE",
                    "android.permission.WRITE_EXTERNAL_STORAGE",
                    "android.permission.CAMERA"
            }, 101);
        }

        // Start Foreground Service
        Intent serviceIntent = new Intent(this, AntigravityService.class);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                startForegroundService(serviceIntent);
            } else {
                startService(serviceIntent);
            }
        } catch (Throwable ignored) {}

        // Remove Service Worker persistido pelo WebView (causa raiz do ERR_FAILED ao reabrir)
        try {
            File wvDir = new File(getApplicationInfo().dataDir, "app_webview");
            deleteRecursive(new File(wvDir, "Default/Service Worker"));
            deleteRecursive(new File(wvDir, "Service Worker"));
        } catch (Throwable ignored) {}

        // Build View Hierarchy Programmatically
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.parseColor("#09090b"));

        webView = new WebView(this);
        webView.clearCache(true);
        webView.setLayoutParams(new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
        ));
        webView.setBackgroundColor(Color.parseColor("#09090b"));
        webView.setVisibility(View.INVISIBLE);

        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setDatabaseEnabled(true);
        ws.setAllowFileAccess(true);
        ws.setAllowContentAccess(true);
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setCacheMode(WebSettings.LOAD_NO_CACHE);

        webView.addJavascriptInterface(adbBridge, "AdbBridge");

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                if (url != null && url.startsWith("http://127.0.0.1:3000/")) {
                    if (splashLayout != null && splashLayout.getVisibility() == View.VISIBLE) {
                        splashLayout.setVisibility(View.GONE);
                        webView.setVisibility(View.VISIBLE);
                    }
                }
            }

            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request != null && request.isForMainFrame()) {
                    showSplashAndRetry();
                }
            }

            @Override
            public void onReceivedError(WebView view, int errorCode, String description, String failingUrl) {
                showSplashAndRetry();
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onPermissionRequest(final PermissionRequest request) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        request.grant(request.getResources());
                    }
                });
            }

            @Override
            public boolean onShowFileChooser(WebView webView, ValueCallback<Uri[]> filePathCallback, FileChooserParams fileChooserParams) {
                if (uploadMessage != null) {
                    uploadMessage.onReceiveValue(null);
                    uploadMessage = null;
                }
                uploadMessage = filePathCallback;
                Intent intent = fileChooserParams != null ? fileChooserParams.createIntent() : new Intent(Intent.ACTION_GET_CONTENT).setType("*/*");
                try {
                    startActivityForResult(intent, FILECHOOSER_RESULTCODE);
                } catch (Exception e) {
                    uploadMessage = null;
                    return false;
                }
                return true;
            }
        });

        // Splash Loader
        splashLayout = new FrameLayout(this);
        splashLayout.setLayoutParams(new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
        ));
        splashLayout.setBackgroundColor(Color.parseColor("#09090b"));

        ProgressBar pb = new ProgressBar(this);
        FrameLayout.LayoutParams pbParams = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
        );
        pbParams.gravity = Gravity.CENTER;
        pb.setLayoutParams(pbParams);

        TextView tv = new TextView(this);
        tv.setText("Iniciando Antigravity...");
        tv.setTextColor(Color.parseColor("#a1a1aa"));
        tv.setTextSize(14f);
        FrameLayout.LayoutParams tvParams = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
        );
        tvParams.gravity = Gravity.CENTER_HORIZONTAL | Gravity.BOTTOM;
        tvParams.bottomMargin = 140;
        tv.setLayoutParams(tvParams);

        splashLayout.addView(pb);
        splashLayout.addView(tv);

        // All Files Access Storage Banner
        storageBanner = buildStorageBanner();

        root.addView(webView);
        root.addView(storageBanner);
        root.addView(splashLayout);
        setContentView(root);

        pollServerReady();
    }

    private LinearLayout buildStorageBanner() {
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.HORIZONTAL);
        layout.setGravity(Gravity.CENTER_VERTICAL);

        int pad = dpToPx(12);
        layout.setPadding(pad, pad, pad, pad);

        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#18181b"));
        bg.setCornerRadius(dpToPx(8));
        bg.setStroke(dpToPx(1), Color.parseColor("#3f3f46"));
        layout.setBackground(bg);

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
        );
        lp.gravity = Gravity.TOP;
        lp.setMargins(dpToPx(12), dpToPx(38), dpToPx(12), 0);
        layout.setLayoutParams(lp);

        TextView tv = new TextView(this);
        tv.setText("Permita o acesso a arquivos para a IA ler e salvar no celular:");
        tv.setTextColor(Color.parseColor("#f4f4f5"));
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        LinearLayout.LayoutParams tvLp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        tv.setLayoutParams(tvLp);

        Button btn = new Button(this);
        btn.setText("Permitir");
        btn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        btn.setTextColor(Color.parseColor("#ffffff"));
        btn.setTypeface(null, Typeface.BOLD);

        GradientDrawable btnBg = new GradientDrawable();
        btnBg.setColor(Color.parseColor("#2563eb"));
        btnBg.setCornerRadius(dpToPx(6));
        btn.setBackground(btnBg);

        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                dpToPx(36)
        );
        btnLp.setMargins(dpToPx(8), 0, 0, 0);
        btn.setLayoutParams(btnLp);

        btn.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (adbBridge != null) {
                    adbBridge.requestStoragePermission();
                }
            }
        });

        layout.addView(tv);
        layout.addView(btn);

        layout.setVisibility(adbBridge.hasStoragePermission() ? View.GONE : View.VISIBLE);
        return layout;
    }

    private int dpToPx(int dp) {
        return (int) TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP,
                dp,
                getResources().getDisplayMetrics()
        );
    }

    private void updateStorageBanner() {
        if (storageBanner != null && adbBridge != null) {
            storageBanner.setVisibility(adbBridge.hasStoragePermission() ? View.GONE : View.VISIBLE);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        updateStorageBanner();
        // Silent Zero-Touch ADB Reconnect
        if (adbBridge != null && adbBridge.isAdbPaired()) {
            adbBridge.connectAdb();
        }
    }

    private static void deleteRecursive(File f) {
        if (f == null || !f.exists()) return;
        File[] children = f.listFiles();
        if (children != null) for (File c : children) deleteRecursive(c);
        f.delete();
    }

    private void showSplashAndRetry() {
        if (splashLayout != null) {
            splashLayout.setVisibility(View.VISIBLE);
        }
        if (webView != null) {
            webView.setVisibility(View.INVISIBLE);
        }
        pollServerReady();
    }

    private void pollServerReady() {
        new Thread(new Runnable() {
            @Override
            public void run() {
                boolean ready = false;
                try {
                    java.net.URL url = new java.net.URL("http://127.0.0.1:3000/api/health");
                    java.net.HttpURLConnection conn = (java.net.HttpURLConnection) url.openConnection();
                    conn.setConnectTimeout(800);
                    conn.setReadTimeout(1500);
                    ready = (conn.getResponseCode() == 200);
                    conn.disconnect();
                } catch (Throwable ignored) {}

                final boolean isReady = ready;
                handler.post(new Runnable() {
                    @Override
                    public void run() {
                        if (isReady) {
                            if (webView != null) {
                                webView.loadUrl("http://127.0.0.1:3000/");
                            }
                        } else {
                            handler.postDelayed(new Runnable() {
                                @Override
                                public void run() {
                                    pollServerReady();
                                }
                            }, 300);
                        }
                    }
                });
            }
        }).start();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode == FILECHOOSER_RESULTCODE) {
            if (uploadMessage == null) return;
            uploadMessage.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(resultCode, data));
            uploadMessage = null;
        } else {
            super.onActivityResult(requestCode, resultCode, data);
        }
    }

    @Override
    protected void onDestroy() {
        try {
            Shizuku.removeBinderReceivedListener(binderReceivedListener);
            Shizuku.removeRequestPermissionResultListener(permissionResultListener);
        } catch (Throwable ignored) {}
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }
}
