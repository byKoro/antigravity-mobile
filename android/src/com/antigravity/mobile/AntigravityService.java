package com.antigravity.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.AssetManager;
import android.os.Build;
import android.os.IBinder;
import android.system.Os;
import android.util.Log;

import java.io.*;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

public class AntigravityService extends Service {
    private static final String TAG = "AntigravityService";
    private static final String CHANNEL_ID = "agy_daemon_channel";
    private static final int NOTIF_ID = 8888;
    private static final String PREFS_NAME = "antigravity_prefs";
    private static final Object START_LOCK = new Object();

    private static volatile boolean serverReady = false;
    private Process serverProcess = null;
    private ProcessBuilder serverPb = null;
    private final AtomicBoolean watchdogStarted = new AtomicBoolean(false);

    public static boolean isServerReady() {
        return serverReady;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        startInForeground();

        new Thread(new Runnable() {
            @Override
            public void run() {
                startServerSafely();
            }
        }).start();
    }

    private void startInForeground() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                NotificationChannel channel = new NotificationChannel(
                        CHANNEL_ID,
                        "Antigravity Service",
                        NotificationManager.IMPORTANCE_LOW
                );
                channel.setDescription("Mantém o motor de IA ativo");

                NotificationManager nm = getSystemService(NotificationManager.class);
                if (nm != null) {
                    nm.createNotificationChannel(channel);
                }
            }

            Notification.Builder builder;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                builder = new Notification.Builder(this, CHANNEL_ID);
            } else {
                builder = new Notification.Builder(this);
            }

            int iconId = android.R.drawable.stat_notify_sync;
            Notification notif = builder
                    .setContentTitle("Antigravity")
                    .setContentText("Motor de IA e Extensões Ativos")
                    .setSmallIcon(iconId)
                    .setOngoing(true)
                    .build();

            startForeground(NOTIF_ID, notif);
        } catch (Throwable t) {
            Log.e(TAG, "Foreground notification failed", t);
        }
    }

    private void startServerSafely() {
        synchronized (START_LOCK) {
            if (checkServerHealth()) {
                serverReady = true;
                return;
            }
            serverReady = false;
            try {
                setupFilesAndStart();
            } catch (Throwable t) {
                Log.e(TAG, "Error starting Antigravity server", t);
            }
        }
    }

    private void ensureServerRunning() {
        new Thread(new Runnable() {
            @Override
            public void run() {
                startServerSafely();
            }
        }).start();
    }

    private void setupFilesAndStart() throws Exception {
        File filesDir = getFilesDir();
        File usrDir = new File(filesDir, "usr");
        File usrBinDir = new File(usrDir, "bin");
        File usrLibDir = new File(usrDir, "lib");
        File usrTmpDir = new File(usrDir, "tmp");
        File homeDir = new File(filesDir, "home");
        File geminiDir = new File(homeDir, ".gemini/antigravity-cli");
        File publicDir = new File(filesDir, "public");

        usrDir.mkdirs();
        usrBinDir.mkdirs();
        usrLibDir.mkdirs();
        usrTmpDir.mkdirs();
        homeDir.mkdirs();
        geminiDir.mkdirs();
        publicDir.mkdirs();

        String nativeLibDir = getApplicationInfo().nativeLibraryDir;
        File serverBin = new File(nativeLibDir, "libagy_server.so");
        File agyBin = new File(nativeLibDir, "libagy.so");
        File adbBin = new File(nativeLibDir, "libadb.so");

        AssetManager am = getAssets();
        File oauthToken = new File(geminiDir, "antigravity-oauth-token");
        File settingsFile = new File(geminiDir, "settings.json");

        if (!oauthToken.exists()) {
            extractAssetFile(am, "config/antigravity-oauth-token", oauthToken);
        }
        if (!settingsFile.exists()) {
            extractAssetFile(am, "config/settings.json", settingsFile);
        }

        // Unpack Termux Rootfs if bash is not present
        File bashFile = new File(usrBinDir, "bash");
        if (!bashFile.exists()) {
            unpackBootstrap(am, usrDir);
        }

        // Always ensure Shizuku rish & adb bridge are updated
        try {
            File destRish = new File(usrBinDir, "rish");
            File destDex = new File(usrBinDir, "rish_shizuku.dex");
            File destAdb = new File(usrBinDir, "adb");
            File adbReal = new File(usrBinDir, "adb.real");

            if (destDex.exists()) {
                try {
                    Os.chmod(destDex.getAbsolutePath(), 0600);
                    destDex.delete();
                } catch (Throwable ignored) {}
            }

            extractAssetFile(am, "rish", destRish);
            extractAssetFile(am, "rish_shizuku.dex", destDex);
            extractAssetFile(am, "adb", destAdb);
            if (!adbReal.exists() && adbBin.exists()) {
                copyFile(adbBin, adbReal);
                Os.chmod(adbReal.getAbsolutePath(), 0755);
            }
            Os.chmod(destRish.getAbsolutePath(), 0755);
            Os.chmod(destDex.getAbsolutePath(), 0400); // 0400 required for Android 14+
            Os.chmod(destAdb.getAbsolutePath(), 0755);
            Log.i(TAG, "Installed Shizuku rish and adb bridge tools successfully");
        } catch (Throwable t) {
            Log.w(TAG, "Error installing rish/adb tools", t);
        }

        // Re-extract web assets whenever APK is installed/updated
        boolean apkUpdated = false;
        try {
            long lastUpdate = getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime;
            SharedPreferences spv = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
            if (spv.getLong("assets_version", -1) != lastUpdate) {
                apkUpdated = true;
                spv.edit().putLong("assets_version", lastUpdate).apply();
            }
        } catch (Throwable ignored) {}
        copyAssetFolder(am, "public", publicDir, apkUpdated);

        // Terminate any stale process left over
        killStaleServer(filesDir);

        ProcessBuilder pb = new ProcessBuilder(serverBin.getAbsolutePath());
        pb.directory(filesDir);

        // Configure Full Linux Environment
        pb.environment().put("PREFIX", usrDir.getAbsolutePath());
        pb.environment().put("HOME", homeDir.getAbsolutePath());
        pb.environment().put("APP_DIR", filesDir.getAbsolutePath());
        pb.environment().put("AGY_BIN", agyBin.getAbsolutePath());
        pb.environment().put("ADB_BIN", adbBin.getAbsolutePath());
        pb.environment().put("PATH", usrBinDir.getAbsolutePath() + ":" + nativeLibDir + ":/system/bin:/system/xbin");
        pb.environment().put("LD_LIBRARY_PATH", usrLibDir.getAbsolutePath() + ":" + nativeLibDir + ":/system/lib64");
        pb.environment().put("TMPDIR", usrTmpDir.getAbsolutePath());
        pb.environment().put("SHELL", bashFile.getAbsolutePath());

        pb.redirectErrorStream(true);

        File logFile = new File(filesDir, "server.log");
        if (logFile.length() > 2 * 1024 * 1024) logFile.delete();
        pb.redirectOutput(ProcessBuilder.Redirect.appendTo(logFile));

        serverPb = pb;
        serverProcess = pb.start();
        Log.i(TAG, "agy-server spawned with full Linux rootfs environment");

        for (int i = 0; i < 60; i++) {
            if (checkServerHealth()) {
                serverReady = true;
                savePid(filesDir);
                Log.i(TAG, "Antigravity server is LIVE on http://127.0.0.1:3000");
                break;
            }
            Thread.sleep(250);
        }

        startWatchdogOnce(filesDir);
    }

    private void startWatchdogOnce(final File filesDir) {
        if (!watchdogStarted.compareAndSet(false, true)) return;
        new Thread(new Runnable() {
            @Override
            public void run() {
                while (true) {
                    try {
                        Process p = serverProcess;
                        if (p == null || serverPb == null) break;
                        p.waitFor();
                        serverReady = false;
                        Thread.sleep(1000);
                        synchronized (START_LOCK) {
                            if (checkServerHealth()) { serverReady = true; continue; }
                            killStaleServer(filesDir);
                            serverProcess = serverPb.start();
                            for (int i = 0; i < 60; i++) {
                                if (checkServerHealth()) {
                                    serverReady = true;
                                    savePid(filesDir);
                                    break;
                                }
                                Thread.sleep(250);
                            }
                        }
                    } catch (Throwable t) {
                        break;
                    }
                }
                watchdogStarted.set(false);
            }
        }).start();
    }

    private void savePid(File filesDir) {
        try {
            URL url = new URL("http://127.0.0.1:3000/api/health");
            HttpURLConnection conn = (HttpURLConnection) url.openConnection();
            conn.setConnectTimeout(1000);
            conn.setReadTimeout(1000);
            String body = new BufferedReader(new InputStreamReader(conn.getInputStream())).readLine();
            conn.disconnect();
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("\"pid\"\\s*:\\s*(\\d+)").matcher(body == null ? "" : body);
            if (m.find()) {
                try (FileWriter fw = new FileWriter(new File(filesDir, "server.pid"))) {
                    fw.write(m.group(1));
                }
            }
        } catch (Throwable ignored) {}
    }

    private void killStaleServer(File filesDir) {
        File pidFile = new File(filesDir, "server.pid");
        if (!pidFile.exists()) return;
        try (BufferedReader br = new BufferedReader(new FileReader(pidFile))) {
            String s = br.readLine();
            if (s != null) {
                int pid = Integer.parseInt(s.trim());
                if (pid > 0 && pid != android.os.Process.myPid()) {
                    try { Os.kill(pid, 9); } catch (Throwable ignored) {}
                    Log.w(TAG, "Killed stale agy-server pid " + pid);
                    Thread.sleep(300);
                }
            }
        } catch (Throwable ignored) {}
        pidFile.delete();
    }

    private boolean checkServerHealth() {
        try {
            URL url = new URL("http://127.0.0.1:3000/api/health");
            HttpURLConnection conn = (HttpURLConnection) url.openConnection();
            conn.setConnectTimeout(1000);
            conn.setReadTimeout(1500);
            int code = conn.getResponseCode();
            conn.disconnect();
            return (code == 200);
        } catch (Throwable t) {
            return false;
        }
    }

    private void extractAssetFile(AssetManager am, String assetPath, File dest) throws IOException {
        try (InputStream in = am.open(assetPath);
             OutputStream out = new FileOutputStream(dest)) {
            byte[] buf = new byte[8192];
            int len;
            while ((len = in.read(buf)) > 0) {
                out.write(buf, 0, len);
            }
        }
    }

    private void copyFile(File src, File dst) throws IOException {
        try (InputStream in = new FileInputStream(src);
             OutputStream out = new FileOutputStream(dst)) {
            byte[] buf = new byte[8192];
            int len;
            while ((len = in.read(buf)) > 0) {
                out.write(buf, 0, len);
            }
        }
    }

    private void copyAssetFolder(AssetManager am, String srcFolder, File destFolder, boolean overwrite) {
        try {
            String[] files = am.list(srcFolder);
            if (files == null || files.length == 0) return;
            destFolder.mkdirs();
            for (String file : files) {
                String subSrc = srcFolder + "/" + file;
                String[] subList = am.list(subSrc);
                if (subList != null && subList.length > 0) {
                    copyAssetFolder(am, subSrc, new File(destFolder, file), overwrite);
                } else {
                    File outFile = new File(destFolder, file);
                    if (overwrite || !outFile.exists() || outFile.length() == 0) {
                        extractAssetFile(am, subSrc, outFile);
                    }
                }
            }
        } catch (IOException e) {
            Log.e(TAG, "Failed to copy asset folder " + srcFolder, e);
        }
    }

    private void unpackBootstrap(AssetManager am, File usrDir) {
        try (InputStream is = am.open("bootstrap-aarch64.zip");
             ZipInputStream zis = new ZipInputStream(new BufferedInputStream(is))) {

            ZipEntry entry;
            byte[] buffer = new byte[16384];
            while ((entry = zis.getNextEntry()) != null) {
                String name = entry.getName();
                File dest = new File(usrDir, name);
                if (entry.isDirectory()) {
                    dest.mkdirs();
                } else {
                    File parent = dest.getParentFile();
                    if (parent != null && !parent.exists()) parent.mkdirs();
                    try (FileOutputStream fos = new FileOutputStream(dest)) {
                        int count;
                        while ((count = zis.read(buffer)) != -1) {
                            fos.write(buffer, 0, count);
                        }
                    }
                }
                zis.closeEntry();
            }

            // Process SYMLINKS.txt
            File symlinksFile = new File(usrDir, "SYMLINKS.txt");
            if (symlinksFile.exists()) {
                try (BufferedReader br = new BufferedReader(new FileReader(symlinksFile))) {
                    String line;
                    while ((line = br.readLine()) != null) {
                        line = line.trim();
                        if (line.isEmpty()) continue;
                        String[] parts = line.split("←");
                        if (parts.length == 2) {
                            String target = parts[0];
                            String link = parts[1];
                            if (target.startsWith("/data/data/com.termux/files/usr/")) {
                                target = target.replace("/data/data/com.termux/files/usr", usrDir.getAbsolutePath());
                            }
                            if (link.startsWith("./")) {
                                link = link.substring(2);
                            }
                            File linkFile = new File(usrDir, link);
                            if (linkFile.exists() || isSymlink(linkFile)) {
                                linkFile.delete();
                            }
                            try {
                                Os.symlink(target, linkFile.getAbsolutePath());
                            } catch (Throwable t) {
                                Log.w(TAG, "Symlink error: " + link + " -> " + target, t);
                            }
                        }
                    }
                }
            }

            // Chmod 755 all binaries in bin/
            File binDir = new File(usrDir, "bin");
            File[] binFiles = binDir.listFiles();
            if (binFiles != null) {
                for (File f : binFiles) {
                    try {
                        Os.chmod(f.getAbsolutePath(), 0755);
                    } catch (Throwable ignored) {}
                }
            }

            // Ensure sh -> bash link
            File shFile = new File(binDir, "sh");
            if (!shFile.exists()) {
                try {
                    Os.symlink("bash", shFile.getAbsolutePath());
                } catch (Throwable ignored) {}
            }

            Log.i(TAG, "Termux bootstrap rootfs configured successfully!");
        } catch (Throwable e) {
            Log.e(TAG, "Failed to unpack Termux bootstrap", e);
        }
    }

    private boolean isSymlink(File f) {
        try {
            File canon;
            if (f.getParent() == null) {
                canon = f;
            } else {
                File canonDir = f.getParentFile().getCanonicalFile();
                canon = new File(canonDir, f.getName());
            }
            return !canon.getCanonicalFile().equals(canon.getAbsoluteFile());
        } catch (Throwable t) {
            return false;
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        ensureServerRunning();
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        if (serverProcess != null) {
            serverProcess.destroy();
        }
        serverReady = false;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
