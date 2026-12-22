package com.deivit.omnibook;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.system.Os;
import android.util.Log;
import android.view.View;
import android.view.WindowInsetsController;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

public class OmniBookActivity extends NativeActivity {
    private static final String TAG = "OmniBookActivity";
    private static final int REQ_PICK_BOOKS = 4101;
    private static final int MAX_PDF_RENDER_DIM = 2200;

    private final ConcurrentLinkedQueue<String> incomingBooks = new ConcurrentLinkedQueue<>();
    private final Object pdfLock = new Object();
    private final Object pickerLock = new Object();
    private CompletableFuture<List<String>> pendingPicker;
    private ServerSocket bridgeServer;
    private ExecutorService bridgePool;
    private volatile boolean bridgeRunning;
    private String bridgeToken;
    private File booksDir;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        booksDir = new File(getFilesDir(), "books");
        if (!booksDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            booksDir.mkdirs();
        }
        configureNativeEnvironment();
        startBridgeServer();
        handleIncomingIntent(getIntent());
        super.onCreate(savedInstanceState);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIncomingIntent(intent);
    }

    @Override
    protected void onDestroy() {
        bridgeRunning = false;
        synchronized (pickerLock) {
            if (pendingPicker != null && !pendingPicker.isDone()) {
                pendingPicker.complete(new ArrayList<>());
                pendingPicker = null;
            }
        }
        if (bridgeServer != null) {
            try {
                bridgeServer.close();
            } catch (IOException ignored) {
            }
        }
        if (bridgePool != null) {
            bridgePool.shutdownNow();
        }
        super.onDestroy();
    }

    private void configureNativeEnvironment() {
        try {
            String filesPath = getFilesDir().getAbsolutePath();
            String cachePath = getCacheDir().getAbsolutePath();
            Os.setenv("OMNIBOOK_DATA_DIR", filesPath, true);
            Os.setenv("XDG_DATA_HOME", filesPath, true);
            Os.setenv("TMPDIR", cachePath, true);
            Os.setenv("HOME", filesPath, true);
            float density = Math.max(getResources().getDisplayMetrics().density, 1.0f);
            float topDp = readDimenPx("status_bar_height", Math.round(28 * density)) / density;
            float bottomDp = readDimenPx("navigation_bar_height", Math.round(48 * density)) / density;
            Os.setenv("OMNIBOOK_INSET_TOP_DP", String.format(Locale.US, "%.1f", topDp), true);
            Os.setenv("OMNIBOOK_INSET_BOTTOM_DP", String.format(Locale.US, "%.1f", bottomDp), true);
        } catch (Throwable err) {
            Log.e(TAG, "Failed to set native env vars", err);
        }
    }

    private int readDimenPx(String name, int fallbackPx) {
        int id = getResources().getIdentifier(name, "dimen", "android");
        if (id > 0) {
            int px = getResources().getDimensionPixelSize(id);
            if (px > 0) {
                return px;
            }
        }
        return fallbackPx;
    }

    private void startBridgeServer() {
        byte[] rawToken = new byte[16];
        new SecureRandom().nextBytes(rawToken);
        StringBuilder sb = new StringBuilder(32);
        for (byte b : rawToken) {
            sb.append(String.format(Locale.US, "%02x", b & 0xff));
        }
        bridgeToken = sb.toString();
        bridgePool = Executors.newCachedThreadPool();
        try {
            bridgeServer = new ServerSocket(0, 16, InetAddress.getByName("127.0.0.1"));
            int port = bridgeServer.getLocalPort();
            Os.setenv("OMNIBOOK_BRIDGE_PORT", Integer.toString(port), true);
            Os.setenv("OMNIBOOK_BRIDGE_TOKEN", bridgeToken, true);
            bridgeRunning = true;
            bridgePool.execute(this::acceptLoop);
        } catch (Throwable err) {
            Log.e(TAG, "Failed to start loopback bridge", err);
        }
    }

    private void acceptLoop() {
        while (bridgeRunning && bridgeServer != null && !bridgeServer.isClosed()) {
            try {
                Socket client = bridgeServer.accept();
                bridgePool.execute(() -> handleBridgeClient(client));
            } catch (IOException err) {
                if (bridgeRunning) {
                    Log.w(TAG, "Bridge accept error", err);
                }
            }
        }
    }

    private void handleBridgeClient(Socket socket) {
        try (Socket s = socket;
             BufferedReader reader = new BufferedReader(
                 new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8));
             OutputStream out = s.getOutputStream()) {
            s.setSoTimeout(30_000);
            String line = reader.readLine();
            JSONObject resp = processRequest(line);
            byte[] payload = (resp.toString() + "\n").getBytes(StandardCharsets.UTF_8);
            out.write(payload);
            out.flush();
        } catch (Throwable err) {
            Log.w(TAG, "Bridge request error", err);
        }
    }

    private JSONObject processRequest(String line) {
        JSONObject errResp = new JSONObject();
        try {
            if (line == null || line.trim().isEmpty()) {
                return errorJson("empty request");
            }
            JSONObject req = new JSONObject(line);
            if (!bridgeToken.equals(req.optString("token", ""))) {
                return errorJson("unauthorized");
            }
            String op = req.optString("op", "");
            switch (op) {
                case "poll_incoming":
                    return handlePollIncoming();
                case "set_system_bars":
                    return handleSetSystemBars(req.optBoolean("dark_mode", true));
                case "pick_books":
                    return handlePickBooks(req.optBoolean("multiple", true));
                case "pdf_page_count":
                    return handlePdfPageCount(req.optString("path", ""));
                case "render_pdf_page":
                    return handleRenderPdfPage(
                        req.optString("path", ""),
                        req.optInt("page", 1),
                        req.optInt("dpi", 130),
                        req.optString("out_png", "")
                    );
                default:
                    return errorJson("unknown op: " + op);
            }
        } catch (Throwable err) {
            try {
                errResp.put("ok", false);
                errResp.put("error", err.getMessage() != null ? err.getMessage() : err.toString());
            } catch (Exception ignored) {
            }
            return errResp;
        }
    }

    private JSONObject handleSetSystemBars(boolean darkMode) throws Exception {
        runOnUiThread(() -> {
            try {
                View decor = getWindow() != null ? getWindow().getDecorView() : null;
                if (decor == null) {
                    return;
                }
                if (Build.VERSION.SDK_INT >= 30) {
                    WindowInsetsController ctrl = decor.getWindowInsetsController();
                    if (ctrl != null) {
                        int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                        ctrl.setSystemBarsAppearance(darkMode ? 0 : mask, mask);
                    }
                } else {
                    int flags = decor.getSystemUiVisibility();
                    if (darkMode) {
                        flags &= ~View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                    } else {
                        flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                    }
                    decor.setSystemUiVisibility(flags);
                }
            } catch (Throwable err) {
                Log.w(TAG, "Failed updating system bars appearance", err);
            }
        });
        JSONObject resp = new JSONObject();
        resp.put("ok", true);
        return resp;
    }

    private JSONObject handlePollIncoming() throws Exception {
        JSONArray paths = new JSONArray();
        String item;
        while ((item = incomingBooks.poll()) != null) {
            paths.put(item);
        }
        JSONObject resp = new JSONObject();
        resp.put("ok", true);
        resp.put("paths", paths);
        return resp;
    }

    private JSONObject handlePickBooks(boolean multiple) throws Exception {
        CompletableFuture<List<String>> future = new CompletableFuture<>();
        synchronized (pickerLock) {
            if (pendingPicker != null && !pendingPicker.isDone()) {
                return errorJson("El selector de archivos ya está abierto.");
            }
            pendingPicker = future;
        }
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
                startActivityForResult(intent, REQ_PICK_BOOKS);
            } catch (Throwable err) {
                synchronized (pickerLock) {
                    if (pendingPicker != null) {
                        pendingPicker.completeExceptionally(err);
                        pendingPicker = null;
                    }
                }
            }
        });
        List<String> imported = future.get(175, TimeUnit.SECONDS);
        JSONArray paths = new JSONArray();
        for (String p : imported) {
            paths.put(p);
        }
        JSONObject resp = new JSONObject();
        resp.put("ok", true);
        resp.put("paths", paths);
        return resp;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQ_PICK_BOOKS) {
            return;
        }
        List<String> imported = new ArrayList<>();
        if (resultCode == RESULT_OK && data != null) {
            ClipData clip = data.getClipData();
            if (clip != null) {
                for (int i = 0; i < clip.getItemCount(); i++) {
                    Uri uri = clip.getItemAt(i).getUri();
                    String copied = copyUriToBooksDir(uri);
                    if (copied != null) {
                        imported.add(copied);
                    }
                }
            } else if (data.getData() != null) {
                String copied = copyUriToBooksDir(data.getData());
                if (copied != null) {
                    imported.add(copied);
                }
            }
        }
        synchronized (pickerLock) {
            if (pendingPicker != null) {
                pendingPicker.complete(imported);
                pendingPicker = null;
            }
        }
    }

    private void handleIncomingIntent(Intent intent) {
        if (intent == null) {
            return;
        }
        String action = intent.getAction();
        if (Intent.ACTION_VIEW.equals(action) && intent.getData() != null) {
            String copied = copyUriToBooksDir(intent.getData());
            if (copied != null) {
                incomingBooks.add(copied);
            }
        } else if (Intent.ACTION_SEND.equals(action)) {
            Uri uri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (uri != null) {
                String copied = copyUriToBooksDir(uri);
                if (copied != null) {
                    incomingBooks.add(copied);
                }
            }
        }
    }

    private String copyUriToBooksDir(Uri uri) {
        if (uri == null) {
            return null;
        }
        if ("file".equalsIgnoreCase(uri.getScheme()) && uri.getPath() != null) {
            File direct = new File(uri.getPath());
            if (direct.isFile() && direct.canRead()) {
                return direct.getAbsolutePath();
            }
        }
        String name = queryDisplayName(uri);
        if (name == null || name.trim().isEmpty()) {
            name = "libro_" + System.currentTimeMillis() + extensionForMime(getContentResolver().getType(uri));
        }
        name = sanitizeFileName(name);
        if (!name.contains(".")) {
            name = name + extensionForMime(getContentResolver().getType(uri));
        }
        File dest = new File(booksDir, name);
        try (InputStream in = getContentResolver().openInputStream(uri);
             FileOutputStream out = new FileOutputStream(dest)) {
            if (in == null) {
                return null;
            }
            byte[] buf = new byte[16 * 1024];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
            out.flush();
            return dest.getAbsolutePath();
        } catch (Throwable err) {
            Log.e(TAG, "Failed copying book URI: " + uri, err);
            return null;
        }
    }

    private String queryDisplayName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(
            uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null
        )) {
            if (cursor != null && cursor.moveToFirst()) {
                int idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) {
                    return cursor.getString(idx);
                }
            }
        } catch (Throwable ignored) {
        }
        return uri.getLastPathSegment();
    }

    private static String sanitizeFileName(String raw) {
        String base = new File(raw).getName();
        String clean = base.replaceAll("[^\\p{L}\\p{N}._ -]", "_").trim();
        return clean.isEmpty() ? "libro_importado.epub" : clean;
    }

    private static String extensionForMime(String mime) {
        if (mime == null) {
            return "";
        }
        switch (mime.toLowerCase(Locale.US)) {
            case "application/pdf": return ".pdf";
            case "application/epub+zip": return ".epub";
            case "application/x-mobipocket-ebook": return ".mobi";
            case "application/vnd.comicbook+zip": return ".cbz";
            case "application/x-fictionbook+xml": return ".fb2";
            case "text/plain": return ".txt";
            case "text/html": return ".html";
            case "application/rtf":
            case "text/rtf": return ".rtf";
            case "application/vnd.openxmlformats-officedocument.wordprocessingml.document": return ".docx";
            case "application/vnd.oasis.opendocument.text": return ".odt";
            default: return "";
        }
    }

    private JSONObject handlePdfPageCount(String path) throws Exception {
        File file = new File(path);
        if (!file.isFile()) {
            return errorJson("PDF no encontrado: " + path);
        }
        synchronized (pdfLock) {
            try (ParcelFileDescriptor pfd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
                 PdfRenderer renderer = new PdfRenderer(pfd)) {
                JSONObject resp = new JSONObject();
                resp.put("ok", true);
                resp.put("pages", renderer.getPageCount());
                return resp;
            }
        }
    }

    private JSONObject handleRenderPdfPage(String path, int page1Based, int dpi, String outPng) throws Exception {
        File file = new File(path);
        if (!file.isFile()) {
            return errorJson("PDF no encontrado: " + path);
        }
        if (outPng == null || outPng.isEmpty()) {
            return errorJson("Ruta de salida PNG vacía");
        }
        synchronized (pdfLock) {
            try (ParcelFileDescriptor pfd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
                 PdfRenderer renderer = new PdfRenderer(pfd)) {
                int count = renderer.getPageCount();
                if (page1Based < 1 || page1Based > count) {
                    return errorJson("Página fuera de rango: " + page1Based + "/" + count);
                }
                try (PdfRenderer.Page page = renderer.openPage(page1Based - 1)) {
                    float scale = Math.max(dpi, 36) / 72.0f;
                    int width = Math.max(1, Math.round(page.getWidth() * scale));
                    int height = Math.max(1, Math.round(page.getHeight() * scale));
                    int longest = Math.max(width, height);
                    if (longest > MAX_PDF_RENDER_DIM) {
                        float clamp = (float) MAX_PDF_RENDER_DIM / (float) longest;
                        width = Math.max(1, Math.round(width * clamp));
                        height = Math.max(1, Math.round(height * clamp));
                    }
                    Bitmap bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
                    try {
                        Canvas canvas = new Canvas(bitmap);
                        canvas.drawColor(Color.WHITE);
                        page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                        try (FileOutputStream fos = new FileOutputStream(outPng)) {
                            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, fos)) {
                                return errorJson("No se pudo comprimir PNG");
                            }
                            fos.flush();
                        }
                    } finally {
                        bitmap.recycle();
                    }
                }
                JSONObject resp = new JSONObject();
                resp.put("ok", true);
                resp.put("pages", count);
                return resp;
            }
        }
    }

    private static JSONObject errorJson(String msg) {
        JSONObject obj = new JSONObject();
        try {
            obj.put("ok", false);
            obj.put("error", msg);
        } catch (Exception ignored) {
        }
        return obj;
    }
}
