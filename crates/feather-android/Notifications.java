package io.github.jahijackal.feather.preview;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import java.util.HashMap;

final class Notifications {
    private static final String CHANNEL_ID = "messages";
    private static final HashMap<String, Integer> COUNTS = new HashMap<>();

    private static int idFor(String key) {
        if (key == null || key.isEmpty()) return 2;
        int id = key.hashCode();
        // Keep id 0 and id 1 (foreground service) reserved.
        return (id == 0 || id == 1) ? 2 : id;
    }

    private static void ensureChannel(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager == null || manager.getNotificationChannel(CHANNEL_ID) != null) return;
        NotificationChannel channel = new NotificationChannel(
            CHANNEL_ID,
            "Messages",
            NotificationManager.IMPORTANCE_HIGH
        );
        channel.setDescription("Private messages and mentions");
        manager.createNotificationChannel(channel);
    }

    @SuppressWarnings("deprecation")
    static synchronized void post(
        Context context,
        String title,
        String body,
        String conversationKey,
        boolean urgent
    ) {
        try {
            ensureChannel(context);
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            if (manager == null) return;
            String key = conversationKey == null ? "" : conversationKey;
            int count = COUNTS.containsKey(key) ? COUNTS.get(key) + 1 : 1;
            COUNTS.put(key, count);
            String heading = count > 1 ? title + " (" + count + ")" : title;

            Intent open = new Intent(context, FeatherActivity.class);
            open.setAction("io.github.jahijackal.feather.OPEN_CONVERSATION");
            open.putExtra("conversation_key", key);
            open.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            int id = idFor(key);
            PendingIntent tap = PendingIntent.getActivity(
                context,
                id,
                open,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
            );

            Notification.Builder builder = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                ? new Notification.Builder(context, CHANNEL_ID)
                : new Notification.Builder(context).setPriority(
                    urgent ? Notification.PRIORITY_HIGH : Notification.PRIORITY_DEFAULT
                );
            builder
                .setSmallIcon(context.getApplicationInfo().icon)
                .setContentTitle(heading)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setContentIntent(tap)
                .setAutoCancel(true)
                .setNumber(count)
                .setCategory(Notification.CATEGORY_MESSAGE)
                .setVisibility(Notification.VISIBILITY_PRIVATE);
            manager.notify(id, builder.build());
        } catch (Exception ignored) {
        }
    }

    static synchronized void cancel(Context context, String conversationKey) {
        try {
            String key = conversationKey == null ? "" : conversationKey;
            COUNTS.remove(key);
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            if (manager != null) {
                manager.cancel(idFor(key));
            }
        } catch (Exception ignored) {
        }
    }

    static synchronized void clearAll(Context context) {
        try {
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            if (manager != null) {
                for (String key : COUNTS.keySet()) {
                    manager.cancel(idFor(key));
                }
            }
            COUNTS.clear();
        } catch (Exception ignored) {
        }
    }
}
