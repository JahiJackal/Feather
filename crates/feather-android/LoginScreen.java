package io.github.jahijackal.feather.preview;

import android.app.Dialog;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import static android.view.ViewGroup.LayoutParams.*;

final class LoginScreen {
    private static final int SKY = Color.rgb(107, 210, 255);
    private static final int NAVY = Color.rgb(15, 25, 46);
    private static final int MUTED = Color.rgb(172, 193, 218);
    private static final Executor WORKER = Executors.newSingleThreadExecutor();
    private final FeatherActivity activity;
    private final Dialog dialog;
    private final LinearLayout form;
    private final EditText name, password;
    private final CheckBox remember;
    private final Button forget;

    static void accepted(FeatherActivity activity, String name, String password, boolean save) {
        WORKER.execute(() -> {
            try {
                Credentials credentials = new Credentials(activity);
                if (save) credentials.save(name, password);
                else credentials.forget();
            } catch (Exception failure) {
                String warning = save ? "Could not save this login." : "Could not forget the saved login.";
                activity.runOnUiThread(() -> Toast.makeText(activity, warning, Toast.LENGTH_LONG).show());
            }
        });
    }

    LoginScreen(FeatherActivity owner) {
        activity = owner;
        dialog = new Dialog(owner, android.R.style.Theme_Material_NoActionBar);
        dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
        ScrollView scroll = new ScrollView(owner);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(NAVY);
        LinearLayout center = new LinearLayout(owner);
        center.setGravity(Gravity.CENTER);
        scroll.addView(center, new FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT));
        form = new LinearLayout(owner);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setGravity(Gravity.CENTER_HORIZONTAL);
        form.setPadding(dp(24), dp(32), dp(24), dp(24));
        center.addView(form, new LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT));
        center.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob) -> {
            int width = Math.min(r-l, dp(460));
            if (width > 0 && width != form.getLayoutParams().width)
                form.setLayoutParams(new LinearLayout.LayoutParams(width, WRAP_CONTENT));
        });
        ImageView logo = new ImageView(owner);
        logo.setImageDrawable(owner.getApplicationInfo().loadIcon(owner.getPackageManager()));
        form.addView(logo, dp(76), dp(76));
        label("Feather", 32, Color.WHITE, true);
        label("Sign in with your F-List account", 16, MUTED, false);
        name = field("Account", false);
        password = field("Password", true);
        remember = new CheckBox(owner);
        remember.setText("Remember credentials on this device");
        remember.setTextColor(Color.WHITE);
        remember.setTextSize(15);
        form.addView(remember, MATCH_PARENT, dp(52));
        Button login = action("Sign in", true);
        forget = action("Forget saved login", false);
        forget.setVisibility(View.GONE);
        Button sync = action("Sync devices", false);
        Button demo = action("Try offline chat", false);
        dialog.setContentView(scroll);
        dialog.setOnCancelListener(d -> {
            password.getText().clear();
            activity.loginResult("C");
        });
        sync.setOnClickListener(v -> finish("Y"));
        demo.setOnClickListener(v -> finish("C"));
        forget.setOnClickListener(v -> {
            accepted(owner, "", "", false);
            forget.setVisibility(View.GONE);
            remember.setChecked(false);
            name.setText("");
            password.setText("");
        });
        login.setOnClickListener(v -> {
            String account = name.getText().toString().trim();
            if (account.isEmpty()) { name.setError("Enter your account"); return; }
            if (password.length() == 0) { password.setError("Enter your password"); return; }
            finish((remember.isChecked() ? "R" : "S") + account + "\n" + password.getText());
        });
        password.setOnEditorActionListener((v, id, event) -> {
            if (id != EditorInfo.IME_ACTION_GO) return false;
            return login.performClick();
        });
        dialog.show();
        WORKER.execute(() -> restore());
    }

    private void restore() {
        try {
            String[] values = new Credentials(activity).read();
            if (values == null) return;
            activity.runOnUiThread(() -> {
                if (!dialog.isShowing()) return;
                forget.setVisibility(View.VISIBLE);
                if (name.length() != 0 || password.length() != 0) return;
                String savedName = values[0];
                name.setText(savedName);
                password.setText(values[1]);
                remember.setChecked(true);
                name.addTextChangedListener(new android.text.TextWatcher() {
                    public void beforeTextChanged(CharSequence s,int a,int b,int c) {}
                    public void onTextChanged(CharSequence s,int a,int b,int c) {}
                    public void afterTextChanged(android.text.Editable s) {
                        if (!s.toString().trim().equals(savedName)) {
                            name.removeTextChangedListener(this);
                            password.setText("");
                            remember.setChecked(false);
                        }
                    }
                });
            });
        } catch (Exception failure) {
            activity.runOnUiThread(() -> {
                if (!dialog.isShowing()) return;
                forget.setVisibility(View.VISIBLE);
                name.setError("Saved login unavailable. Sign in again or forget it.");
            });
        }
    }

    private void finish(String value) {
        password.getText().clear();
        dialog.dismiss();
        activity.loginResult(value);
    }

    private int dp(int n) {
        return Math.round(n * activity.getResources().getDisplayMetrics().density);
    }

    private GradientDrawable surface(int color) {
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(15));
        bg.setColor(color);
        return bg;
    }

    private void label(String text, int size, int color, boolean bold) {
        TextView view = new TextView(activity);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        if (bold) view.setTypeface(Typeface.DEFAULT_BOLD);
        view.setPadding(0,dp(bold ? 12 : 4),0,dp(bold ? 0 : 16));
        form.addView(view);
    }

    private EditText field(String hint, boolean secret) {
        EditText field = new EditText(activity);
        field.setHint(hint);
        field.setTextColor(Color.WHITE);
        field.setHintTextColor(MUTED);
        field.setSingleLine();
        field.setInputType(InputType.TYPE_CLASS_TEXT | (secret ?
            InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS));
        field.setImeOptions(secret ? EditorInfo.IME_ACTION_GO : EditorInfo.IME_ACTION_NEXT);
        field.setSaveEnabled(false);
        field.setBackground(surface(Color.rgb(28, 45, 74)));
        field.setPadding(dp(16),0,dp(16),0);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(MATCH_PARENT, dp(56));
        params.topMargin = dp(12);
        form.addView(field, params);
        return field;
    }

    private Button action(String label, boolean primary) {
        Button button = new Button(activity);
        button.setText(label);
        button.setTextSize(16);
        button.setAllCaps(false);
        button.setTextColor(primary ? NAVY : SKY);
        button.setBackground(surface(primary ? SKY : NAVY));
        form.addView(button, MATCH_PARENT, dp(52));
        return button;
    }
}
