# Feather Preview on Android

[Developer index](../INDEX.md) · [Build script](../../scripts/build-android.sh) · [Preview source](../../crates/feather-android/src/lib.rs)

The ARM64 preview runs eframe in a NativeActivity on Android 7.0 or newer with OpenGL ES 3. The [offline room](../../crates/feather-android/src/chat.rs) keeps up to 100 messages in memory, including the sample conversation. The [Android renderer](../../crates/feather-android/src/rich.rs) uses Feather’s chat and standard BBCode parsers and bundled fonts. It supports inline styling, clickable `[url]` links (opening in Android’s browser), clickable `[user]` / `[icon]` profile links, clickable `[channel]` / `[session]` room links, message-level spoiler toggles, timestamps, highlights, `/me` styling, copy text/BBCode actions and a local animated wave. Choose **Try offline chat** on the login screen to use the sample room without an account.

[FeatherActivity](../../crates/feather-android/FeatherActivity.java) mounts a single [inline Android editor](../../crates/feather-android/InlineEditor.java) at the [field bounds](../../crates/feather-android/src/input.rs) supplied by egui. A nonmodal application panel gives the real text control its own input queue within the native surface. The original control keeps keyboard composition, touch selection and focus as the layout moves. Filtering updates as you type. New PM expands in place. The chat composer supports multiline input, wrapping selected text in formatting tags and sending without closing the keyboard. Offline drafts and messages reset when the session ends.

The activity reports stable system bar and display cutout insets and keyboard overlap in physical pixels. The [input hook](../../crates/feather-android/src/lib.rs) converts them to a [safe screen rectangle](../../crates/feather-android/src/insets.rs) before egui lays out any panels. Keep touch coordinates relative to the original surface. Avoid adding the insets again in individual views.

## Sign-in and character selection

The native [login screen](../../crates/feather-android/LoginScreen.java) opens on launch and sign-out. **Remember credentials on this device** starts off. After a successful ticket response the [credential store](../../crates/feather-android/Credentials.java) encrypts one opted-in account and password using an Android Keystore AES-GCM key and a fresh IV. The private login preferences stay separate from desktop settings, backups and syncing. A storage failure shows a warning. The next launch fills both fields and still requires a tap on **Sign in**. Anyone using the unlocked device can use this shortcut.

**Sign out** stops the session and its runtime. The saved login remains until **Forget saved login**, a successful sign-in with remembering turned off, or a replacement login. Changing a restored account clears its password field. The [client](../../crates/feather-android/src/client.rs) uses the desktop [API client](../../crates/fchat-protocol/src/api.rs) for tickets and retains credentials in memory during the session for reconnects.

The [character grid](../../crates/feather-android/src/chooser.rs) follows desktop ordering. The default character is preselected, followed by pinned characters and then the remaining names alphabetically. Use **Filter characters** to narrow the grid. Tap a portrait to select it, then **Pin**, **Unpin** or **Connect as**. Double-tapping a portrait connects directly. Pin changes use the desktop settings format on this device.

[Avatars](../../crates/feather-android/src/media.rs) use the shared F-List avatar URL and HTTP client. Visible characters, friends, bookmarks, private conversations and chat senders share a session cache of up to 160 entries. At most four requests run concurrently. Initials occupy the portrait area while loading and after errors. This preview uses standard avatars only.

## Live chat

After connecting, use the bottom navigation to switch between three tabs.

- **Chats** shows a top bar with **+** on the left (to connect or switch to another character without signing out), your active character’s avatar and name centered (slide left or right on the top bar to switch between open characters, or tap to view your profile), and a **Console** (`>_`) button on the right (with an unread indicator) for status updates and server messages. Below that sit the tappable **Status** bar, **Channels** submenu and **New PM** buttons, and your conversations (pin icon for pinned conversations, unread counts and draft indicators without redundant labels). Hold any conversation and drag up or down to reorder messages or channels (saved in `private_order` / `channel_order` and synced with desktop); hold and release without dragging to open conversation actions (**Pin / Unpin** and **Leave / Close**, plus **Profile**, **Bookmark** and **Ignore** for private chats).
- **Friends** searches account friends, the active character’s friends or bookmarks. Results follow desktop status ordering, then name. Tap a name to open a PM.
- **Settings** provides [Syncing](../../crates/feather-android/src/syncing.rs) (with live sync activity), account connection status and sign-out.

The [directories](../../crates/feather-android/src/live/directory.rs) retain separate search terms. Use **Clear** to reset the current search. Inside a conversation, a single top bar places the back arrow on the left, the avatar/badge and conversation title in the center (tapping the partner’s avatar or name in a PM opens the [profile viewer](../../crates/feather-android/src/live/profile/mod.rs)), and a close/leave **×** button on the right. Navigation uses a history stack so backing out of profiles returns cleanly through open conversations to the originating list. The profile viewer matches the chat top bar with a back arrow and centered avatar/name, an icon-only action bar (Message, Bookmark, Friend, Memo, Browser), pull-down-to-refresh, a full [BBCode document renderer](../../crates/feather-android/src/bbcode_doc/mod.rs) on **About** (collapses, spoilers, inline images, quotes, alignment, avatars, eicons and links), **Details**, a swipe-and-arrow **Kinks** level switcher (`Fave` / `Yes` / `Maybe` / `No`), and an in-app **Images** visualiser with zoom, pan and gallery navigation. Scrolling to the top of a chat automatically loads older local log pages while keeping your scroll position anchored. PMs display incoming typing indicators (`is typing…` / `has entered text`) and send outgoing typing state as you compose. Tap the **Status** bar on the **Chats** screen to open the [status editor](../../crates/feather-android/src/live/status.rs), choose a status (`Online`, `Looking`, `Away`, `Busy`, `DND`), edit a BBCode status message and pick or pin entries from your synced status history. The console and ads-only rooms are read-only. A result from a different conversation cannot trigger a send to the current destination.

The [live session](../../crates/feather-android/src/live/mod.rs) delegates WebSocket handling, reconnects, joins, drafts, unread counts, local history, commands and message delivery to the desktop [ChatSession](../../crates/fchat-core/src/session/mod.rs). A Tokio task ticks the session separately from screen updates, slowing from 120 ms to 750 ms when backgrounded to reduce wakeups while `fchat-core` continues answering F-Chat `PIN` heartbeats directly on the WebSocket task.

While online, [ConnectionService](../../crates/feather-android/ConnectionService.java) runs a `remoteMessaging` foreground service (API 34+; untyped on API 24–33) with a `PARTIAL_WAKE_LOCK` and `WifiLock` so switching apps or locking the screen keeps the connection alive. Sign-out, activity destruction and swiping Feather from Recents stop the service and release both locks. [Notifications](../../crates/feather-android/Notifications.java) posts per-conversation message notifications (`VISIBILITY_PRIVATE`) from the background task; tapping a notification resumes the `singleTask` activity and opens that conversation. On aggressive OEM battery managers (Samsung OneUI, Xiaomi MIUI/HyperOS), setting Feather’s battery mode to **Unrestricted** helps preserve multi-hour screen-off connections.

Recent conversations, drafts and local chat history use the app's private data directory and survive sign-out. PM and channel messages always save in the desktop binary log format under the app's `logs` directory (ads stay unlogged). Scrolling to the top of a conversation loads earlier pages automatically when available. Android backup is disabled in the manifest.

## Local network syncing

Open **Sync** from the login screen (**Sync devices**), the character chooser footer or **Settings → Syncing**. Android uses the shared [sync crate](../../crates/feather-sync/src/lib.rs) and [Android sync view](../../crates/feather-android/src/syncing.rs) to pair with desktop or other Android devices on the same local IPv4 network. Discovery starts off on Android until enabled in **Sync**. Incoming pairing requests are only accepted while the **Sync** screen is open; already-paired devices sync automatically in the background while Feather is running. Synced logs merge into the same `logs` directory used by live chat, and synced character pins, conversation pins and drafts apply immediately. See [Syncing chat logs](../features/syncing.md) for protocol and merge details.

## Eicons

Tap **Eicon** to wrap selected text or insert `[eicon][/eicon]` with the caret inside. In live chat, [inline suggestions](../../crates/feather-android/src/eicons.rs) include up to five names from the character’s usage history, recent choices, favorites and a starter list. Type to narrow them. An exact name gets a preview from F-List after a short pause, even before sending. Tap a suggestion to complete the tag. The offline room offers the local wave and makes no image requests.

Live messages and suggestions use the shared F-List URL builder, HTTP client and [desktop GIF decoder](../../crates/feather-ui/src/media/decode.rs). Visible eicons load on demand. Unrevealed spoilers suppress image requests. An unavailable animation falls back to a still image and then a name. The avatar and eicon cache shares four request slots, 160 entries and a 24 MiB decoded pixel budget. Each download is capped at 2 MiB. Animated previews accept GIF canvases up to 256 pixels per side, with up to 60 frames scaled to fit 80 pixels. Only the current frame needs a GPU texture. The full desktop picker, pin management and synchronized mosaics remain desktop features.

## Build on Linux x86-64

Install the Rust target with `rustup target add aarch64-linux-android`. Use JDK 21 with javac and keytool, zip, Android SDK Platform 35, Build Tools 35.0.0, Platform Tools and NDK r27d. Set `ANDROID_HOME` to the SDK root and `ANDROID_NDK_HOME` to the NDK root. Put the JDK bin directory on PATH.

Run `./scripts/build-android.sh` from the repository root. It checks APK alignment and signing before writing `target/android/Feather.apk`. The local test key in `target/android/preview.p12` has a public password. Keep it out of releases and preserve it across builds to install updates. Cleaning target removes this key.

## Test with one USB device

Enable USB debugging and authorize your computer on the unlocked device. Some devices also require confirming each installation.

```sh
"$ANDROID_HOME/platform-tools/adb" -d install -r target/android/Feather.apk
"$ANDROID_HOME/platform-tools/adb" -d shell am start -W -n io.github.jahijackal.feather.preview/.FeatherActivity
```

Choose **Try offline chat**, then swipe to read earlier messages and tap the spoiler to reveal or hide it. Tap **Write a message**, select some text and choose **Bold**. Tap **Eicon**, choose the **wave** suggestion and tap **Send**. Check that the newest message appears with the selected text in bold and a moving hand. Hide the keyboard while editing another message and check the draft remains in place. Verify the controls remain reachable after rotation.

For two devices, use `adb devices -l` and replace `-d` with `-t TRANSPORT_ID` for each target. IDs can change on reconnection. Avoid capturing credentials or live messages during screen checks. To exercise the live flow, use a character signed out elsewhere. Check the console, filter the directory and join a permitted room. Use a consenting test partner for PM delivery.

For a remember-login check, sign in with remembering enabled, sign out and confirm both fields are filled. Choose **Forget saved login** and reopen the app to check both fields are empty. Avoid recording these screens.

Run `cargo test --locked -p feather-android` on the host to check message retention, draft handling, eicon rendering and timing, Unicode completion and phone and tablet layouts. The [layout tests](../../crates/feather-android/src/live/tests.rs) exercise touch navigation, large lists and a full chat feed with nonzero system insets. The native keyboard and activity lifecycle require a device or emulator.
