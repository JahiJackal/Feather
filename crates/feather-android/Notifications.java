package io.github.jahijackal.feather.preview;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.net.Uri;
import java.util.HashMap;

final class Notifications {
    private static final String CHANNEL_ID = "messages";
    private static final HashMap<String, Integer> COUNTS = new HashMap<>();

    // The tag is the entire character/conversation pair, even for colliding Java hashes.
    private static final int MESSAGE_ID = 2;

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
            // Extras alone do not distinguish PendingIntents.
            open.setData(new Uri.Builder().scheme("feather").authority("messages")
                .appendPath(key).build());
            open.putExtra("conversation_key", key);
            open.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            PendingIntent tap = PendingIntent.getActivity(
                context,
                MESSAGE_ID,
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
            manager.notify(key, MESSAGE_ID, builder.build());
        } catch (Exception ignored) {
        }
    }

    static synchronized void cancel(Context context, String conversationKey) {
        try {
            String key = conversationKey == null ? "" : conversationKey;
            COUNTS.remove(key);
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            if (manager != null) {
                manager.cancel(key, MESSAGE_ID);
            }
        } catch (Exception ignored) {
        }
    }

    static synchronized void clearMatching(Context context, String prefix) {
        for (String key : COUNTS.keySet().toArray(new String[0])) {
            if (key.startsWith(prefix)) cancel(context, key);
        }
    }

    static void clearAll(Context context) {
        clearMatching(context, "");
    }
}
