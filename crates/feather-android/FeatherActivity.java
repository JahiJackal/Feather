package io.github.jahijackal.feather.preview;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;

public final class FeatherActivity extends NativeActivity {
    private static final int NOTIFY_PERMISSION_REQUEST = 1;
    private InlineEditor editor;
    final ImagePicker images = new ImagePicker(this);
    private byte[] selectedImage;

    @Override protected void onActivityResult(int request, int code, Intent data) {
        super.onActivityResult(request, code, data);
        images.result(request, code, data);
    }

    synchronized void imageReady(int id, byte[] bytes) {
        if (generation == id) selectedImage = bytes;
    }

    public synchronized byte[] takeImage(int id) {
        if (generation != id) return null;
        byte[] bytes = selectedImage;
        selectedImage = null;
        return bytes;
    }
    private int generation;
    private String result;
    private boolean retiring;
    private volatile int keyboard;
    volatile boolean editorFocused;
    volatile int caret = -1;
    // Read atomically by the Rust renderer. Never query Android views off the UI thread.
    private volatile long safeInsets;
    private boolean connectionActive;
    private String connectionCharacter = "";
    private String connectionStatus = "";
    private String pendingConversation;
    private int backEvents;

    // Android 7–12 deliver Back here. Newer versions use the dispatcher below.
    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() { requestBack(); }

    synchronized void requestBack() {
        if (keyboard > 0 && editor != null) {
            editor.hideKeyboard();
            return;
        }
        backEvents++;
    }

    public synchronized boolean takeBack() {
        if (backEvents == 0 || result != null) return false;
        backEvents--;
        return true;
    }

    public void backgroundTask() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        captureConversation(getIntent());
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::requestBack);
        }
        View root = getWindow().getDecorView();
        root.getViewTreeObserver().addOnGlobalLayoutListener(() -> {
            WindowInsets insets = root.getRootWindowInsets();
            if (insets != null) {
                updateInsets(insets);
                keyboardInsets(root, insets);
            }
        });
        // Measure IME overlap against the full surface. Insets relative to the
        // moving editor would shrink again as soon as it cleared the keyboard.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            updateInsets(insets);
            keyboardInsets(v, insets);
            return v.onApplyWindowInsets(insets);
        });
        root.requestApplyInsets();
    }

    @SuppressWarnings("deprecation") // Stable insets for API 24–29
    private void updateInsets(WindowInsets insets) {
        int left, top, right, bottom;
        if (Build.VERSION.SDK_INT >= 30) {
            android.graphics.Insets bars = insets.getInsetsIgnoringVisibility(
                WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            left = bars.left;
            top = bars.top;
            right = bars.right;
            bottom = bars.bottom;
        } else {
            left = insets.getStableInsetLeft();
            top = insets.getStableInsetTop();
            right = insets.getStableInsetRight();
            bottom = insets.getStableInsetBottom();
            if (Build.VERSION.SDK_INT >= 28 && insets.getDisplayCutout() != null) {
                android.view.DisplayCutout cutout = insets.getDisplayCutout();
                left = Math.max(left, cutout.getSafeInsetLeft());
                top = Math.max(top, cutout.getSafeInsetTop());
                right = Math.max(right, cutout.getSafeInsetRight());
                bottom = Math.max(bottom, cutout.getSafeInsetBottom());
            }
        }
        safeInsets = ((long) left << 48) | ((long) top << 32) | ((long) right << 16) | bottom;
    }

    private void keyboardInsets(View view, WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            keyboard = insets.getInsets(WindowInsets.Type.ime()).bottom;
        } else {
            Rect visible = new Rect();
            view.getWindowVisibleDisplayFrame(visible);
            View decor = getWindow().getDecorView();
            int[] origin = new int[2];
            decor.getLocationOnScreen(origin);
            keyboard = Math.max(0, origin[1] + decor.getHeight() - visible.bottom);
        }
    }

    public Object createBridge() {
        return new ConnectionService.Bridge(this);
    }

    public void setConnection(boolean active, String character, String status) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed()) return;
            if (active) {
                if (!connectionActive) {
                    requestNotificationPermission();
                    ConnectionService.start(this, character, status);
                } else if (!character.equals(connectionCharacter) || !status.equals(connectionStatus)) {
                    ConnectionService.update(this, character, status);
                }
                connectionActive = true;
                connectionCharacter = character;
                connectionStatus = status;
            } else {
                if (connectionActive) {
                    ConnectionService.stop(this);
                    Notifications.clearAll(this);
                }
                connectionActive = false;
                connectionCharacter = "";
                connectionStatus = "";
            }
        });
    }

    public synchronized String takeOpenConversation() {
        // A final IME snapshot can arrive between the render thread's two polls.
        if (result != null) return null;
        String key = pendingConversation;
        pendingConversation = null;
        return key;
    }

    private void requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
            && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(
                new String[]{Manifest.permission.POST_NOTIFICATIONS},
                NOTIFY_PERMISSION_REQUEST
            );
        }
    }

    private synchronized void captureConversation(Intent intent) {
        if (intent == null) return;
        String key = intent.getStringExtra("conversation_key");
        if (key != null && !key.isEmpty()) {
            intent.removeExtra("conversation_key");
            pendingConversation = key;
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        captureConversation(intent);
    }

    public void acceptedLogin(String name, String password, boolean remember) {
        LoginScreen.accepted(this, name, password, remember);
    }

    void loginResult(String value) { publish(generation, value); }

    synchronized void publish(int id, String value) {
        if (generation != id || retiring) return;
        // Coalesce edits, preserving an explicit send until the render thread reads it.
        if (result == null || result.startsWith("D") || value.startsWith("Q")) result = value;
    }

    // Seal the old generation before the replacement is posted to the UI queue.
    public synchronized String retireInput(int id) {
        if (generation != id) return null;
        retiring = true;
        return takeInput(id);
    }

    public synchronized String takeInput(int id) {
        if (generation != id) return null;
        if (result == null && selectedImage != null) return "I";
        String value = result;
        result = null;
        return value != null && value.startsWith("Q") ? "S" + value.substring(1) : value;
    }

    // This activity owns a native surface and input queue. A child window lets a
    // real EditText receive touches only within the slot allocated by the renderer.
    public void bind(int id, String kind, String hint, String draft,
                     int x, int y, int width, int height, int cursor) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed()) return;
            if (generation != id) {
                detachEditor();
                synchronized (this) {
                    selectedImage = null;
                    generation = id;
                    retiring = false;
                    result = null;
                }
                if (kind.equals("login")) new LoginScreen(this);
                else if (!kind.isEmpty()) {
                    editor = new InlineEditor(this, id, kind, hint, draft, cursor);
                }
            }
            if (editor != null) editor.place(x, y, width, height);
        });
    }

    public void reconcile(int id, String previous, String draft, int position) {
        runOnUiThread(() -> {
            if (generation == id && editor != null) editor.reconcile(previous, draft, position);
        });
    }

    private void detachEditor() {
        if (editor != null) editor.close();
        editor = null;
        keyboard = 0;
        editorFocused = false;
        caret = -1;
    }

    @Override protected void onDestroy() {
        detachEditor();
        connectionActive = false;
        ConnectionService.stop(this);
        Notifications.clearAll(this);
        super.onDestroy();
    }
}
