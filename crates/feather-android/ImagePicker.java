package io.github.jahijackal.feather.preview;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

// A single, one-shot URI grant. Neither a filesystem path nor gallery access is needed.
final class ImagePicker {
    private static final int REQUEST = 207;
    private static final int MAX_BYTES = 12 * 1024 * 1024;
    private final FeatherActivity activity;
    private int pending = -1;

    ImagePicker(FeatherActivity activity) { this.activity = activity; }

    void open(int generation) {
        if (pending != -1) return;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("image/*")
            .putExtra(Intent.EXTRA_MIME_TYPES,
                new String[]{"image/png", "image/jpeg", "image/gif", "image/webp"});
        pending = generation;
        try {
            activity.startActivityForResult(intent, REQUEST);
        } catch (RuntimeException e) {
            pending = -1;
            Toast.makeText(activity, "No image picker available", Toast.LENGTH_SHORT).show();
        }
    }

    void result(int request, int code, Intent data) {
        if (request != REQUEST || pending == -1) return;
        int id = pending;
        pending = -1;
        if (code != Activity.RESULT_OK || data == null) return;
        Uri uri = data.getData();
        if (uri == null || !"content".equals(uri.getScheme())) return;
        new Thread(() -> {
            try (InputStream in = activity.getContentResolver().openInputStream(uri)) {
                if (in == null) throw new IOException();
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buffer = new byte[32768];
                for (int n; (n = in.read(buffer)) != -1;) {
                    if (n > MAX_BYTES - out.size()) throw new IOException();
                    out.write(buffer, 0, n);
                }
                activity.imageReady(id, out.toByteArray());
            } catch (IOException | RuntimeException error) {
                activity.runOnUiThread(() -> Toast.makeText(activity,
                    "Cannot read image. Choose an image up to 12 MiB.", Toast.LENGTH_LONG).show());
            }
        }, "Feather image selection").start();
    }
}
