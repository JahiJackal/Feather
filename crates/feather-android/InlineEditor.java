package io.github.jahijackal.feather.preview;

import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import static android.view.ViewGroup.LayoutParams.MATCH_PARENT;
import static android.view.WindowManager.LayoutParams.*;

final class InlineEditor {
    private static final int SKY = Color.rgb(107, 210, 255);
    private static final int NAVY = Color.rgb(15, 25, 46);
    private static final int PANEL = Color.rgb(25, 40, 67);
    private static final int LIMIT = 2000;

    private final FeatherActivity activity;
    private final int id;
    private final boolean message, filter, pair, status, memo, multiline;
    private final LinearLayout root, tools;
    private final EditText input;
    private final Button action;
    private final WindowManager.LayoutParams params = new WindowManager.LayoutParams();
    private boolean attached, updating;

    InlineEditor(FeatherActivity activity, int id, String kind, String hint, String draft, int cursor) {
        this.activity = activity;
        this.id = id;
        message = kind.equals("message") || kind.equals("demo");
        filter = kind.equals("filter");
        pair = kind.equals("pair");
        status = kind.equals("status");
        memo = kind.equals("memo");
        multiline = message || status || memo;
        root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(surface(PANEL));
        root.setPadding(dp(5), dp(2), dp(5), dp(2));

        LinearLayout row = new LinearLayout(activity);
        row.setGravity(Gravity.CENTER_VERTICAL);
        root.addView(row, new LinearLayout.LayoutParams(MATCH_PARENT, 0, 1));
        input = new EditText(activity) {
            @Override protected void onSelectionChanged(int start, int end) {
                super.onSelectionChanged(start, end);
                activity.caret = start == end ? end : -1;
            }

            @Override public void onWindowFocusChanged(boolean focused) {
                super.onWindowFocusChanged(focused);
                activity.editorFocused = focused;
            }
        };
        input.setOnKeyListener((view, code, event) -> {
            if (code != android.view.KeyEvent.KEYCODE_BACK) return false;
            if (event.getAction() == android.view.KeyEvent.ACTION_UP && !event.isCanceled())
                activity.requestBack();
            return true;
        });
        input.setHint(hint);
        input.setTextColor(Color.rgb(226,235,249));
        input.setHintTextColor(Color.rgb(162,184,213));
        input.setBackground(null);
        input.setPadding(dp(10), 0, dp(5), 0);
        input.setTextSize(16);
        input.setSingleLine(!multiline);
        input.setInputType(pair ? InputType.TYPE_CLASS_NUMBER
            : InputType.TYPE_CLASS_TEXT | (multiline
                ? InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
                : InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS));
        input.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN |
            (filter ? EditorInfo.IME_ACTION_SEARCH
                : multiline ? EditorInfo.IME_ACTION_NONE
                : pair ? EditorInfo.IME_ACTION_DONE : EditorInfo.IME_ACTION_GO));
        input.setText(draft);
        input.setSelection(cursor < 0 ? input.length() : Math.min(cursor, input.length()));
        input.setFilters(new InputFilter[]{new InputFilter.LengthFilter(pair ? 6 : status ? 255 : LIMIT)});
        row.addView(input, new LinearLayout.LayoutParams(0, MATCH_PARENT, 1));
        action = button(filter ? "Clear" : message ? "Send" : pair ? "Pair" : (status || memo) ? "Save" : "Open");
        row.addView(action, dp(64), dp(44));
        if (!filter) {
            action.setBackground(surface(SKY));
            action.setTextColor(NAVY);
        }
        action.setOnClickListener(v -> {
            if (filter) input.getText().clear();
            else submit();
        });
        input.setOnEditorActionListener((v, code, event) -> {
            if (multiline) return false;
            if (filter) hideKeyboard();
            else submit();
            return true;
        });
        tools = new LinearLayout(activity);
        if (message || status) {
            root.addView(tools, MATCH_PARENT, dp(44));
            format("Bold", "b");
            format("Italic", "i");
            format("Spoiler", "spoiler");
            if (kind.equals("demo")) format("Eicon", "eicon");
            else {
                Button picker = tool("Eicon");
                picker.setOnClickListener(v -> {
                    int start = Math.max(0, input.getSelectionStart());
                    int end = Math.max(0, input.getSelectionEnd());
                    activity.publish(id, "E" + Math.min(start,end) + ":" + Math.max(start,end)
                        + "\n" + input.getText());
                });
                picker.setOnLongClickListener(v -> { wrap("eicon"); return true; });
                if (message) tool("Image").setOnClickListener(v -> activity.images.open(id));
            }
        }
        updateAction();
        input.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            public void onTextChanged(CharSequence s, int start, int before, int count) {}
            public void afterTextChanged(Editable s) {
                if (updating) return;
                updateAction();
                if (filter || multiline || pair) activity.publish(id, (filter ? "Q" : "D") + s);
            }
        });
        params.type = TYPE_APPLICATION_PANEL;
        params.token = activity.getWindow().getDecorView().getWindowToken();
        params.gravity = Gravity.TOP | Gravity.LEFT;
        params.format = PixelFormat.TRANSLUCENT;
        params.flags = FLAG_NOT_TOUCH_MODAL | FLAG_LAYOUT_IN_SCREEN;
        params.softInputMode = SOFT_INPUT_ADJUST_NOTHING | SOFT_INPUT_STATE_ALWAYS_HIDDEN;
        if (Build.VERSION.SDK_INT >= 30) {
            params.setFitInsetsTypes(0);
            params.layoutInDisplayCutoutMode = LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        }
        if (Build.VERSION.SDK_INT >= 33) {
            final android.window.OnBackInvokedCallback backCallback = activity::requestBack;
            root.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
                @Override public void onViewAttachedToWindow(View v) {
                    android.window.OnBackInvokedDispatcher d = v.findOnBackInvokedDispatcher();
                    if (d != null) {
                        d.registerOnBackInvokedCallback(
                            android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, backCallback);
                    }
                }
                @Override public void onViewDetachedFromWindow(View v) {
                    android.window.OnBackInvokedDispatcher d = v.findOnBackInvokedDispatcher();
                    if (d != null) d.unregisterOnBackInvokedCallback(backCallback);
                }
            });
        }
    }

    void place(int x, int y, int width, int height) {
        params.x = x;
        params.y = y;
        params.width = width;
        params.height = height;
        tools.setVisibility(height >= dp(88) ? View.VISIBLE : View.GONE);
        if (attached) {
            activity.getWindowManager().updateViewLayout(root, params);
        } else {
            activity.getWindowManager().addView(root, params);
            attached = true;
            if (!multiline && !filter) input.post(this::showKeyboard);
        }
    }

    void close() {
        if (!attached) return;
        hideKeyboard();
        activity.getWindowManager().removeViewImmediate(root);
        attached = false;
    }

    private void showKeyboard() {
        if (!attached) return;
        input.requestFocus();
        activity.getSystemService(InputMethodManager.class).showSoftInput(input, 0);
    }

    void hideKeyboard() {
        activity.getSystemService(InputMethodManager.class).hideSoftInputFromWindow(input.getWindowToken(), 0);
    }

    private void updateAction() {
        String text = input.getText().toString();
        boolean ready = pair ? text.matches("\\d{6}")
            : (status || memo) ? true
            : !text.trim().isEmpty();
        action.setEnabled(filter || ready);
        action.setAlpha(filter || ready ? 1f : 0.5f);
        if (filter) action.setVisibility(input.length() == 0 ? View.GONE : View.VISIBLE);
    }

    private void submit() {
        if (!action.isEnabled()) return;
        action.setEnabled(false);
        activity.publish(id, "S" + input.getText());
    }

    // The core may reject a send or restore an unsent message. Never overwrite a newer edit.
    void reconcile(String previous, String draft, int position) {
        if (!multiline && !filter) {
            input.setError("Choose another character");
            updateAction();
            return;
        }
        if (position >= 0 && input.getText().toString().equals(previous)) {
            input.setText(draft);
            input.setSelection(Math.min(input.length(), position));
            showKeyboard();
            return;
        }
        if (input.getText().toString().equals(previous) && !previous.equals(draft)) {
            updating = true;
            input.setText(draft);
            input.setSelection(input.length());
            updating = false;
        }
        updateAction();

    }

    private int dp(int n) {
        return Math.round(n * activity.getResources().getDisplayMetrics().density);
    }

    private GradientDrawable surface(int color) {
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(14));
        bg.setColor(color);
        return bg;
    }

    private Button button(String title) {
        Button b = new Button(activity, null, android.R.attr.borderlessButtonStyle);
        b.setText(title);
        b.setTextSize(14);
        b.setAllCaps(false);
        b.setTextColor(SKY);
        b.setMinWidth(0);
        b.setPadding(0,0,0,0);
        return b;
    }

    private Button tool(String label) {
        Button b = button(label);
        b.setTextSize(13);
        b.setSingleLine();
        tools.addView(b, new LinearLayout.LayoutParams(0, MATCH_PARENT, 1));
        return b;
    }

    private void format(String label, String tag) {
        tool(label).setOnClickListener(v -> wrap(tag));
    }

    private void wrap(String tag) {
        int start = Math.min(input.getSelectionStart(), input.getSelectionEnd());
        int end = Math.max(input.getSelectionStart(), input.getSelectionEnd());
        if (start < 0) return;
        String open = "[" + tag + "]";
        String close = "[/" + tag + "]";
        if (input.length() + open.length() + close.length() > LIMIT) return;
        String replacement = open + input.getText().subSequence(start, end) + close;
        input.getText().replace(start, end, replacement);
        input.setSelection(start + (start == end ? open.length() : replacement.length()));
        showKeyboard();
    }
}
