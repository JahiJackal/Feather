# Changelog

All notable changes to **Feather** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.16.0] - 2027-01-01

### Shared Visualization in direct messages

Compare sizes live inside a DM without leaving chat. Click the ruler in the DM header when your partner has Feather profile metadata (or an active comparison) to review starting heights and permissions, then send an invitation. Both participants must accept before automatic updates begin.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.16.0/assets/changelog/v0.16.0/shared-visualiser.png" width="760" alt="Direct message with Robin showing the live Shared Visualization stage with two characters, a shared car reference object, toolbar and height control cards above the chat actions">

- **Live controls & five-second batching** — Multiply, divide, add distance, apply compounding percentages, reset or type an exact height (including astronomical units up to `93 Gly`). Edits within five seconds combine into one readable `/me` action (with **Undo** before it sends), while hidden metadata stays invisible in other F-Chat clients, chat history and logs.
- **Independent views & profile artwork** — Switch either figure between **Character**, **Foot** and **Penis** locally without sending a message, and optionally show profile images for the current comparison.
- **Shared reference objects** — Click **+** in the toolbar to place or replace any built-in reference object beside both characters; the selection batches with height edits.
- **Flexible layout & 12-hour recovery** — Drag the bottom grip to resize the docked stage, detach it into **Picture in Picture**, hide it with the eye button, or zoom and pan locally. Reopening a DM within 12 hours of the latest acceptance or change restores the comparison from memory or logged DM history.

### Cosmic-scale Size Visualiser

The Size Visualiser, chat measurement links, profile size presets and Shared Visualization now reach from **0.01 mm** all the way to **93 billion light-years (`93 Gly`)** — the diameter of the observable universe.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.16.0/assets/changelog/v0.16.0/cosmic-scale.png" width="760" alt="Size Visualiser comparing a 93 Gly target against the observable universe, Laniakea Supercluster and Milky Way with a consistent Gly ruler">

- **11 new cosmic references under Macro** — Extends past Jupiter with the **Sun**, **Earth orbit**, **Neptune orbit**, **Oort Cloud** (inner and outer spans), **Orion Nebula**, **Tarantula Nebula**, **Milky Way**, **Local Group**, **Laniakea Supercluster** and **Observable universe**, each with new silhouette artwork and smart-default selection.
- **Astronomical units & readable scales** — Enter and display lengths in **AU**, **ly**, **kly**, **Mly** and **Gly** across the Visualiser, chat measurements, visualiser links, profile size presets and shared comparisons. Cosmic rulers keep a single consistent unit across ticks, and extreme volumes use compact scientific notation.

### Added

- **Channel member list sorting** — Choose a global **Default channel member sort** (**Normal**, **Status** or **Gender**) under **Settings → Appearance**. Picking a sort in a channel’s **Sort & Filter** overlay saves a per-channel override across restarts, and **Reset** clears filters and returns that channel to your default.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.16.0/assets/changelog/v0.16.0/member-sort.png" width="260" alt="Channel Members panel with the Sort and Filter overlay open showing SORT BY (DEFAULT) set to Status alongside Normal and Gender">

## [0.15.1] - 2026-12-31

This update is being sent out earlier than usual mostly to support F-Chat's new limit allowing five simultaneous character connections.

### Added

- **Top tab display** — Appearance settings now let top character tabs show the profile picture and name, the picture only, or text only. Profile pictures fill the tab's height and hug its left edge.
- **Settings → Uploader** now supports separate image and video destinations. New hosts include Litterbox, ImgBB, Chevereto, Freeimage.host, Pixeldrain, TmpFiles, Zipline, Bunny.net and Nextcloud. You can randomize file names across all hosts. ShareX imports now support regex captures, deletion links and custom error messages.
- **Right-click the chat upload button** to choose a host for one upload or open the last 50 uploads in that character tab. Copy a link, forget a local entry or open a host-provided deletion link after confirmation.
- **Automatic WebP conversion** — Still images uploaded with image optimization enabled now convert to WebP by default (preserving transparency and EXIF orientation), with configurable quality (including lossless at 100), an option to keep smaller originals when no resize is needed, and a per-host opt-out. Animated GIF, APNG and WebP files stay unchanged.
- **Integrated title bar on Linux (X11/XWayland), Windows and macOS** — **Appearance → Integrate window controls into Feather's title bar** moves Settings, Manage Data, the four Tools entries and Logs beside the Feather label. Windows and X11/XWayland draw minimize, maximize and close in Feather's bar; macOS keeps its native traffic lights under a transparent title bar. It is on by default on supported platforms; native Wayland keeps its system controls.

### Changed

- **Five character tabs** — F-Chat now accepts five simultaneous character connections, so Feather raises its tab limit from three to five.
- Open **Tools → Profile Metadata** to edit your character’s metadata. In Settings, **General** now holds automatic update checks and the idle timer. **Data & Storage** groups logging with shortcuts to Manage Data and Syncing. **Chat Display** holds layout, timestamps, system messages and reply indicators. Composer controls, drafts, spellcheck and embeds stay in **Chat & BBCode**.

### Fixed

- **Character profiles** — Gender, Dom/Sub Role, Position and other profile fields could show numbers if F-List failed to load their labels at startup. Feather now saves the last working labels and retries automatically. On a first launch, fields show **Loading…** until the labels arrive. Open profiles update without a restart.

## [0.15.0] - 2026-12-30

### Three ways to edit BBCode

In chat, open **Aa** and click the **eye** on the formatting toolbar. The same control appears in the status editor, Ad Center and the new BBCode Editor. Switch views without losing your draft, undo history or byte count. Feather remembers your choice across editors until you quit.

![The same message in Pure BBCode, Live BBCode and Rich Text. Live BBCode dims the tags and Rich Text hides them.](https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/bbcode-views.png)

- **Pure BBCode** is the default. It shows the original text and tags.
- **Live BBCode** keeps the tags visible and shows formatting as you type.
- **Rich Text** hides paired inline tags. Unfinished tags stay visible, and icon and eicon names turn into images when you move the caret away.

In **Rich Text**, the toolbar shows the styles at the caret or across your selection. Toggle bold, italics, underline or strikethrough without reselecting text. Choose **Default** to clear the text color. Paste a URL over selected text to turn it into a link, or paste with no selection to display the address.

### Profile and guestbook drafts

Open **Tools → BBCode Editor** to draft a profile description or guestbook post alongside a live preview, even before signing in. The new **Tools** menu also houses **Eicon Studio** and the **Visualiser**.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/bbcode-editor.png" width="760" alt="The Lantern Keeper profile draft beside its preview, with a centered heading, colored text and a collapsible Story hooks section">

- Switch between **Profile** and **Guestbook** previews. The extra toolbar row adds headings, alignment, quotes, collapsible sections, inline images and more. Live BBCode and Rich Text show sizes, alignment and quote bars as you type. Rich Text hides the layout tags. You can edit collapsible titles directly and move the caret into an image badge to edit its ID.
- When signed in, use **Load My Profile** to start from your current description. The profile counter tracks the 50,000-character limit.
- Name drafts and save them locally. **Save as New** keeps a separate version, and **Saved Works** lets you search, reopen or delete drafts. Use **Copy BBCode** to paste the finished markup into F-List.

### Eicon Studio

Drop a GIF, PNG, JPEG or WebP into **Tools → Eicon Studio** to make a single eicon or a mosaic. Feather suggests a grid that minimizes cropping. Choose any layout from **1×1** to **3×3** and check the numbered tiles in the live preview.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/eicon-studio.png" width="740" alt="Eicon Studio dividing the Feather logo into four numbered tiles, with crop, border, overlay and preset controls">

- Drag to reposition the crop, zoom in, or click **Fit** to zoom out with transparent padding. Very wide or tall images may still be cropped at the minimum zoom of 0.25×. **Exact ratio** checks that the image matches the grid.
- Add a border or color overlay, choose a circular frame for square grids, and save your settings as a preset.
- Export numbered **100×100** PNGs or animated GIFs. For GIFs, Feather tries smaller palettes and fewer frames to fit each tile within **499 KB**. Follow progress in the log or cancel during GIF processing.
- **Use an empty output folder.** Export replaces existing numbered files without asking. Keep your original image outside that folder. Use **Open Output Folder** to find the finished tiles.

### Run multiple ad campaigns

The **Ad Launcher** can run separate campaigns at the same time in different channels. Pick ads by tag or select individual saved ads, then set the rotation order, duration and minimum posting interval. Save a named campaign to reuse it on this computer or a paired computer through local network sync.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/ad-launcher.png" width="740" alt="Two running campaigns in Ad Launcher, with their channels marked in green while a third campaign targets Northwind Harbor">

- See which campaign is using each channel in the launcher and the channel’s auto-ad banner. If a launch overlaps a busy channel, Feather explains the conflict and leaves running campaigns alone. No part of the new campaign starts.
- Reset a campaign’s remaining time to three hours, stop it independently, or use **Stop All**. You can also stop ads in just one channel from its banner. Hover over the sidebar megaphone to see how many campaigns are running.
- In **AD** mode, a yellow count beside the byte counter warns when a draft contains more than five eicons. Repeats count separately. The warning still lets you send.

### Compact UI mode & friends list dividers

Switch **UI Density** between **Basic** and **Compact** under **Settings → Appearance** to tighten spacing, padding, and line breaks across the entire app. Both sidebars can also be resized narrower in Compact mode.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/compact-mode.png" width="760" alt="Side-by-side comparison of Feather in Basic mode and Compact mode, showing tighter BBCode line breaks, trimmed padding on sidebars, headers, chat cards, and composer, and more visible messages and channels in the same window">

- **Tighter line breaks everywhere** — Compact mode removes extra vertical spacing between BBCode lines, trims blank-line height and wrapped leading across chat, profiles, channel descriptions, status cards, previews, and the Log Viewer, and trims padding on panels, buttons, headers, cards, tabs, modals, login, and character select.
- **Preserves your Basic toggles** — Compact mode automatically enables compact friends list and compact chat line break spacing while keeping your saved Basic-mode checkboxes intact if you switch back.
- **Clearer friends list dividers** — **Character Friends**, **Friends**, **Bookmarks**, and **Members** now use larger, centered dividers with flanking horizontal rules instead of small left-aligned labels, making section boundaries easy to spot at a glance.
- **Keep Character Friends as cards in compact mode** — Compact friends list now keeps online Character Friends as compact avatar cards by default. Enable the secondary **Show character friends as plain names instead of cards** option underneath it (available in both Basic and Compact modes) whenever you prefer plain name rows.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.15.0/assets/changelog/v0.15.0/friends-list-compact.png" width="680" alt="Three-column comparison of the right-sidebar friends list in Basic, Compact with Character Friend cards kept on, and Compact with plain names enabled, showing the new centered horizontal dividers for Character Friends, Friends, and Bookmarks">

### Other additions

- **What's new?** — Preview screenshots and release notes in the updater. When Feather knows your previous version, your first connection after an update shows what changed, including releases you skipped. A first manual upgrade from an older version without tracking may open directly in chat. Click a screenshot to open it at full size in your browser.
- **Eicon categories** — Clear the search box and drag eicons or mosaic cards into place. Each category keeps its own order, independent of **All** and other categories. Local network sync carries that order across computers.
- **Send button** — Enable **Show Send button in chat composer** under **Settings → Chat & BBCode**. Hidden by default, it works with either Enter setting and stays available when the toolbar is collapsed. Clicking it returns focus to the message box.
- **Windows Alt codes** — With Num Lock on, hold left Alt, type a code on the numeric keypad and release Alt to insert the character in a text field. Windows interprets the code, including any leading zero.
- **Feather website** — The new site suggests a download for your operating system and covers installation, features, local network sync and moving from Horizon.

### Changed

- **Settings** — **Check for Updates Now** and its result are available in the footer on every page, including during search. Automatic startup checks are still under **Appearance**.
- **Quick Jump** — Results fill the available height, and you can click anywhere across a row to select it.

### Fixed

- **Campaign backups** — Restoring **Ads and saved campaigns** from a Feather ZIP brings back campaign presets together with their ads.
- **Saved Works** — Feather protects unreadable libraries from being overwritten and keeps unsaved edits after a failed save. **Restore** brings back the draft’s title, Profile or Guestbook mode and original saved work along with its text.
- **Private conversations** — Sidebar cards leave room for status and typing text at different font sizes in Basic and Compact modes.
- **Keyboard sending** — With **Press Enter to send** off, **Enter** inserts a newline and **Shift+Enter** or **Ctrl+Enter** sends. With it on, **Enter** sends and **Shift+Enter** inserts a newline. **Ctrl+Enter** and, on macOS, **Cmd+Enter** send with either setting. The warning for spaces before a command now follows your setting. Thanks to **Flights of Fantasy** for reporting the sending bug!
- **Bookmarks** — Profiles hide the bookmark button for your own character and characters who block bookmarks. The user menu respects the same restrictions when profile data is available. You can still remove existing bookmarks. If adding or removing one fails, Feather shows the error in the originating tab’s console.
- **Guestbooks** — Feather now recognizes enabled guestbooks when F-List sends the setting as text such as `"1"` or `"true"`.
- **Dialog layout** — Settings, conversation settings, memos and reports keep their action buttons visible at larger text sizes. The backup import path leaves room for **Browse** and **Inspect**, and the Ad Center editor scrolls within its frame.

## [0.14.2] - 2026-12-28

### Redesigned Log Viewer

Replaced the old dropdown-based log dialog with a focused two-pane **Logs** viewer built for browsing long histories quickly.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.2/assets/changelog/v0.14.2/log-viewer.png" width="740" alt="Two-pane Logs viewer showing Rowan's character card with Switch character, All, DMs and Rooms filter tabs, Robin's chat history with date dividers, date navigation, and message search">

- **Sidebar browser** — Shows the active character card with logged conversation count and a searchable **Switch character** popup whenever another character has logs. Filter conversations by name with an inline clear button or narrow them using the **All / DMs / Rooms** pills with counts, plus a direct **Manage Data & Backups** shortcut in the footer.
- **Newest-first virtualized feed** — Opens at the latest 200 matching messages and automatically loads 200 older messages as you scroll upward (along with **Load older** and **Load all** controls and a **Newest ↓** jump button when scrolled up). Reading position stays anchored across page loads, and row height tracking skips offscreen BBCode and avatar work even after **Load all**.
- **Focused conversation header** — Displays clickable partner avatars, message/match and day counts, newest-first **‹ / Date / ›** navigation, and one-click **Copy** for all matching messages. Opening **Logs** from the tab bar remembers your previous selection (falling back to the active character), while chat header buttons open that specific conversation even before any messages are logged.

### Sync settings, organization and drafts across computers

Local network sync now shares curated user data alongside chat logs in both directions across all characters.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.2/assets/changelog/v0.14.2/sync-data.png" width="660" alt="Manage Data Syncing tab with What gets synced expanded, showing Laptop with data updated and Studio with a separate draft conflict notice">

- **Pins, folders and eicons** — Syncs pinned channels and private conversations, sidebar folders and custom ordering, pinned characters, global and per-character pinned/favorite eicons, per-device eicon usage counts (counted once per installation even across multi-device sync chains), saved mosaics, and eicon categories.
- **Preferences and libraries** — Syncs status pins and history, saved ads, vanished/hidden users, character prefixes, highlight words and users, disallowed tags, per-conversation overrides, channel display modes, custom themes (preserving the active custom theme by name), saved Visualiser characters, custom spellcheck dictionary, and saved searches. Connected tabs refresh sidebar ordering, pins, and channel modes immediately without reconnecting. Passwords, login state, uploader keys, file paths, and per-device display/audio preferences stay local.
- **Unsent chat and ad drafts** — Synced independently per chat and ad input when draft saving is enabled on both computers. Unsaved typing takes priority, cleared drafts are not stored in peer checkpoints, and conflicting offline edits on both computers are kept separately with a notice in **Manage Data → Syncing** until you clear one copy.
- **Manage Data → Syncing** adds an expandable **What gets synced?** summary, a **Syncing pins & data** progress stage, and status notes for updated data and draft conflicts. See the [syncing guide](https://github.com/JahiJackal/Feather/blob/v0.14.2/docs/features/syncing.md) for merge and conflict details.

### Changed

- **Larger `[sub]` and `[sup]` text** — Increased subscript and superscript font scale by 15% (from `0.62×` to `0.713×`) so small annotations and footnotes stay easier to read in chat and profiles.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.2/assets/changelog/v0.14.2/sub-sup.png" width="560" alt="Chat message preview showing H2O, superscript footnotes, and subscript side notes rendered at the larger 0.713x scale alongside their BBCode source">

### Fixed

- **Eicon picker scroll position** — Pinning an eicon or mosaic to a category and closing the dialog with **Done** or **Esc** now keeps your scroll position in the picker instead of jumping back to the top. Scroll still resets when reopening the picker or switching between **Eicons** and **Mosaics**.
- **Case-insensitive character folders** — Character settings, draft, and log paths now match existing character folders case-insensitively on case-sensitive filesystems, preventing duplicate folders or missed sync matches when capitalization differs across computers.
- **Atomic settings writes & backup metadata** — Serialized and atomically wrote general, character, and Horizon-migrated settings files, detecting overlapping local edits during sync and retrying from fresh snapshots. Native backups also restore per-device eicon usage counters alongside eicon stats.

### Development

- Replaced flat `log_viewer_modal.rs` with focused modules under `crates/feather-ui/src/log_viewer/` and extracted three-way sync merge, baseline fingerprinting, eicon usage attribution, atomic settings persistence, and live session sync updates into modular files (`sync_pins/`, `settings/persistence.rs`, `session/sync.rs`).
- Recorded architecture decisions `0012` (draft sync) and `0013` (per-device eicon usage), updated feature and data-format guides, expanded `scripts/workspace.py` sync-socket test detection, and added regression tests for Log Viewer virtualization/layout, three-way sync and safety edge cases, eicon picker scroll preservation, and `[sub]`/`[sup]` sizing.

## [0.14.1] - 2026-12-28

### BBCode autocomplete

Place the caret between matching tags in chat, a status or an ad to see suggestions. Press **Tab** to accept the highlighted suggestion or click any result. The caret moves past the closing tag so you can keep typing.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.1/assets/changelog/v0.14.1/autocomplete.png" width="560" alt="Chat composer with [user]r[/user] showing the character autocomplete popup with portraits and Tab hint">

- **Ctrl+E** now inserts `[eicon][/eicon]` with the caret inside. The card shows your character’s five most-used eicons. Feather starts counting uses with this update and fills any empty spots with recent picks and pins. Start typing to search your pinned eicons. The smile button still opens the full picker.
- **Ctrl+O** for `[icon]` and **Ctrl+R** for `[user]` show names and portraits for all your account’s characters, friends and bookmarks, including offline contacts. In a channel, suggestions also include everyone in that room. Type the start of a name to narrow the list or scroll through all matches.

### Eicons, categories and mosaics

- **Custom categories** — Right-click any eicon or saved mosaic in the picker and choose **Pin to category...** to create categories and organize favorites across all characters. Once a category exists, centered tabs with item counts appear under both **Eicons** and **Mosaics**. Category pins work independently of character and global pins. Drag category tabs to reorder them across both sections, or right-click a tab to delete it after confirmation.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.1/assets/changelog/v0.14.1/categories.png" width="660" alt="Eicon picker showing centered category tabs with counts under the search bar">

- Feather now recognizes rectangular mosaics of two or more adjacent eicons, including single rows and columns. Hover over any tile to highlight the whole mosaic. Right-click to pin just that eicon or choose **Pin entire mosaic**.
- Once you create a category in the Eicon picker, right-click an eicon in a message and choose **Pin to category...** to add the individual eicon or the entire mosaic.
- Mosaics wait for every tile to load before animated GIFs start playing in sync. This also works in picker previews.
- Fixed a sizing mismatch that made `[icon]` images smaller than `[eicon]` images. Both now use the same 50 × 50 square.

Thanks to **Kinako Mochi** for suggesting improvements and finding bugs in Eicons!

### Shaky text

Type `[i=shaky]…[/i]` to make letters wobble vertically with a subtle sideways shake in chat, profiles and character hover cards while keeping line breaks, selection positions and inline eicons steady. Other clients display ordinary italics. Combine with `[i]` in either order for shaky italics; copying a selection preserves both styles.

In direct messages, expanding **Aa** adds a **Shaky** button whenever the recipient’s profile includes validated Feather metadata.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.1/assets/changelog/v0.14.1/shaky.png" width="620" alt="Direct message preview showing shaky text and shaky italics above the formatting bar with the Shaky button">

### Chat history and uploads

- **Scroll through saved history** — Private messages and channels open with the latest 100 local log records and automatically load older pages of 100 records as you scroll toward the top. Reading position stays anchored across page loads, and **Chat**, **Ads** and **Both** keep independent history cursors. Inline **Find** pauses history paging while a query is active.
- **Video uploads (MP4 and WebM)** — Drop or choose MP4 and WebM videos in conversations alongside images. Videos skip image optimization and wrap as `[url=…]Video[/url]` when BBCode link wrapping is enabled. **Settings → Uploader** adds a per-provider **Supports video (MP4 and WebM)** toggle (enabled by default for Catbox; disabled by default for ImgChest and custom ShareX uploaders). Files now load in the background and upload errors wrap cleanly inside a dismissible card.

### Visualiser 3D models

- **Per-model color editing** — In **UI Options → 3D model colors**, each visible 3D model now has its own skin, tip and base controls (or skin, nail and sole controls for foot models), along with **Match skin tone** and an independent **Reset** button. Edits stay local to the scene, carry over into shared comparisons and leave global defaults and saved characters unchanged.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.1/assets/changelog/v0.14.1/model-colors.png" width="720" alt="UI Options 3D model colors panel editing two foot models independently with natural and custom light sky blue palettes">

- **Expanded profile skin colors** — Profile skin tone detection now recognizes over 140 named colors, including unusual colors such as blue, cyan, purple, turquoise, grey and multi-word names like light sky blue.
- Fixed a bug where opening a visualiser measurement from a profile could miss the target character’s profile data and fall back to the default skin color instead.

Thanks to **Aubrey Meadows** for helping me spot this problem on the 3D models!

### Fixed

- **Clipboard image paste** — Fixed pasting screenshots into private and channel chat inputs via **Ctrl+V** (**⌘V** on Mac) or the right-click **Paste** menu while still giving text priority when the clipboard contains both text and an image.
- **Missing channels at sign-in** — Feather now joins saved pinned and grouped channels one at a time and automatically removes channels the server cannot locate (error #26) from that character’s saved pins and groups, leaving settings untouched on other errors.
- Feather now hides pings in matching BBCode closing tags, just like Horizon. For example, `[b]Hello[/b=Alice] there` displays as **Hello** there.
  Thanks to **Yaguara** for helping me spot this bug!

### Development

- Gated the five local-socket tests behind `feather-ui/instance-socket-tests` and `feather-ui/sync-socket-tests`. Plain `cargo test --workspace` skips them, CI enables only the groups affected by the Git diff via `scripts/workspace.py`, and release builds always run all of them.
- Split BBCode parsing, eicon picker categories and tiles, uploader file/request handling, log backlog paging and uploader settings into focused modules and added regression coverage across autocomplete, categories, mosaics, shaky text, chat history paging, channel join cleanup and 3D model colors.

## [0.14.0] - 2026-12-28

### Sync chat history across computers

Keep a desktop and laptop up to date over your local network. Feather merges messages from both computers in timestamp order, even if you used both while they were offline. Transfers are encrypted and go directly between paired computers.

**Pair only computers you trust.** Pairing shares **all characters’ chat logs** in both directions, including future messages and history received from other computers. Passwords, settings and drafts stay local. Discovery is on by default and makes your computer name and installation ID visible on the local network. Turn it off by clearing **Discover and sync on the local network**.

1. Open Feather 0.14.0 on both computers on the same local network.
2. Go to **Manage Data → Syncing**, find the other computer and click **Sync**.
3. Enter the six-digit code shown on the other computer within two minutes and choose **Pair and sync**.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.0/assets/changelog/v0.14.0/pair.png" width="460" alt="Pair computers dialog with an example six-digit code and the Pair and sync button">

After the first full check, Feather checks changed conversations when you reconnect or restart and about every five minutes while both computers are reachable. Choose **Sync now** for an extra pass. **Full sync** checks every conversation and is useful after restoring a backup. Feather also runs a full check monthly.

<img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.0/assets/changelog/v0.14.0/sync.png" width="660" alt="Syncing tab receiving conversation 5 of 12 from a paired laptop, with another computer nearby">

- **Track progress** in the bottom-right corner, even during a backup. The Syncing tab shows transfer progress, time since the last update if progress stalls, and a summary of conversations checked and messages added on each side.
- **Review merged messages** in the log viewer. Open chats keep their current feed. Deleting a log on one computer can bring it back on the next sync if another computer still has it. **Forget** removes the local pairing and keeps your logs.
- **Partial syncs** can occur with damaged logs or individual conversations over 256 MiB. Other conversations can still transfer. See the [syncing guide](https://github.com/JahiJackal/Feather/blob/v0.14.0/docs/features/syncing.md) for network setup and recovery details.

### Added

- **Settings search** — Press **Ctrl+F** (**⌘F** on Mac) in Settings and type a phrase such as “sound” or “spellcheck”. Results include descriptions and match counts by category. Select a result to open its section, press **Enter** for the first match or **Esc** to clear the search.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.0/assets/changelog/v0.14.0/search.png" width="780" alt="Settings search for sound with three results under Notifications and Pings">

- **Saved mosaics** — Search by eicon name, combine words to narrow the results or paste BBCode containing an opening bracket. Clear the search to drag cards into a new order. Feather remembers the order.

### Changed

- **Sidebar alerts** — Mentions now use a warm highlight, a stronger outline and distinct badge colors. Ordinary unread conversations keep the theme accent.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.14.0/assets/changelog/v0.14.0/alerts.png" width="310" alt="Robin has three ordinary unread messages in blue and River has one mention in gold">

- **Visualiser comparisons** — New length and weight comparisons start with one reference object chosen for the scale. Hover over a removable figure to highlight it and remove it directly from the stage.
- **Shared Visualiser views** — Zoom and pan now carry over into shared comparisons and inline previews. Resizing the dialog preserves the framing. Older comparisons still open at the default view.

### Fixed

- Kept the Visualiser zoom controls clear of the Share button and adjusted the editor panel to fit alongside them.
- Coordinated incoming chat writes with log replacements during restores and syncs to protect messages arriving during a merge.

### Development

- Added local discovery through Bonjour and IPv4 broadcasts, macOS local network permission details, per-device sync checkpoints and Horizon-compatible log merging.
- Added regression tests for pairing, incremental transfers, monthly checks, Settings search, mosaic dragging, notification contrast, activity indicators and Visualiser controls and sharing.

## [0.13.0] - 2026-12-27

### Added
- **Custom themes** — Edit colors with swatches or hex values and preview changes in **Settings → Theme**. The first edit creates a copy of the built-in theme. Rename or delete copies, reset individual colors, switch back to the original, or import and export themes as JSON. All characters share the theme library.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.13.0/assets/changelog/v0.13.0/theme.png" width="660" alt="Theme editor with live chat preview, hex fields and color swatches">

- **Profile matching** — Profile Overview now compares preferences in both directions across gender and orientation, human/anthro pairing, species, body type, dominance and submission, position, kinks, post length and age. Missing information stays unrated. Matching is on by default. **Settings → Matching** lets you choose categories, hide the summary, collapse the report or turn matching off.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.13.0/assets/changelog/v0.13.0/matching.png" width="660" alt="Matching settings with nine selectable categories and complementary roles">

- **Micro and Macro Visualiser references** — Added 15 silhouettes covering dust, hair, sand, rice, coins, an earbud, skyscrapers, mountains, the Moon and planets. For targets below 5 cm or at least 1 km tall, the Visualiser picks the closest reference by size ratio.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.13.0/assets/changelog/v0.13.0/scale.png" width="660" alt="Two separate scales compare a dime, quarter and earbud, then the Moon, Mars and Earth">

- **Awaiting Reply Marker for Private Conversations**: Added a **Chat** settings toggle (off by default). When it is on, PM sidebar cards whose last message, action or roll came from the other person show an accent reply-arrow (`↩`) badge. The badge sits on the avatar's top-left corner, or at the card's left edge when avatars are hidden. Status and sign-in events are ignored.

  <img src="https://raw.githubusercontent.com/JahiJackal/Feather/v0.13.0/assets/changelog/v0.13.0/reply.png" width="310" alt="The reply arrow marks Robin’s conversation while River’s has no badge">

### Changed
- **Visualiser measurements** — Expanded the supported range to **0.01 mm–150,000 km** across profile size metadata, manual inputs, saved characters, measurement links and shared comparisons. Added millimeter and kilometer selectors and adjusted editor precision, ruler labels and stage layout for both extremes.
- **Compare Kinks** — Matching and Compare Kinks now pair complementary roles by default. You can disable pairing in **Settings → Matching**. Both views account for inherited choices and explicit overrides. Feather caches comparisons and refreshes them when either profile, matching settings or F-List mappings change.
- **Character tab alerts** — Inactive tabs now highlight PMs, mentions and configured highlights. Console events and ordinary channel messages counted by **Always notify** still contribute to sidebar and window totals without lighting up character tabs. Improved alert contrast on dark themes.
- **Italic text and character names** — Chat, BBCode, profiles and dialogs now use dedicated italic and bold italic fonts. Feather looks for matching faces alongside custom fonts and bundles Noto Sans fallbacks. Character names and bold prefixes use consistent spacing with emoji and symbols.

### Fixed
- **Classic actions** — The sender of a `/me` action is now clickable and aligned with the first line of italic action text, without a trailing colon.
- **Status confirmations** — The console reports your status or status message change once when the server confirms it, including changes sent through chat commands.
- **Kink conflicts** — Compare Kinks now marks **Yes** or **Favorite** against **No** in red in either direction. Profile parsing also handles numeric parent links and alternate spellings of Favorite.
- **Figure scaling** — Width and weight now follow the actual length change when a figure reaches a size limit. Saved and shared comparisons retain very small dimensions and the new reference objects.
- **Unix activation** — Shortened the single-instance socket filename to avoid path-length failures in long temporary directories.

### Development
- Added a [developer index](https://github.com/JahiJackal/Feather/blob/v0.13.0/docs/INDEX.md), feature and platform guides, architecture decisions, and planning and troubleshooting notes. Updated contributor, agent and pull request instructions, including the Linux rebuild and release verification steps.
- Added offline documentation checks and fixture tests to CI for local links, heading anchors and guide discoverability.
- Split measurement parsing, theme palettes, hover-card text and several test suites into focused modules. Expanded regression coverage for matching, themes, chat, notifications, fonts and Visualiser scaling and sharing.

## [0.12.0] - 2026-12-26

### Added
- **Visualiser Zoom, Pan & Tiled Deep-Zoom Rendering**:
  - Added a translucent bottom-right **Zoom** slider pill (`1.0x–16.0x` logarithmic slider, `−`/`+` step buttons, and clickable `1.0x` reset readout), smooth cursor-anchored mouse-wheel zooming, and click-and-drag panning across all stage modes (Length, Weight, Horizontal/Opposite, and Volume) as well as screenshot capture.
  - Added on-demand screen-resolution tiled detail rendering (`512×512` visible tiles with a bounded 48 MB cache) for built-in SVGs, remote SVGs, and 3D models so zoomed-in figures stay razor-sharp without stalling the UI.
- **Visualiser Figure Unit Selector, Synced `Scale` & Cross-View Scaling**:
  - Added a unit selector dropdown (`cm`, `m`, `ft`, `in`) next to the Height/Length input in the floating figure editor card (with imperial/metric hover tooltips and matching `in`/`cm` Girth units).
  - Added a bidirectionally synced **Scale** field (`1.00x` with quick `1x` reset) that persists per character across **Person**, **Foot**, **Penis**, and **Volume** views (and is also editable directly on Saved Characters).
- **Named Character Sizes in Profile Metadata (`feathersizes`)**:
  - Added the `feathersizes` FPM extension (`Name:Height|Name:Height...`, supporting `cm`, `mm`, `m`, `km`, `in`, `ft`, and compound `5'10"` up to `10 km`) with a **Character sizes** editor card in **Settings → Profile Metadata** (unlimited rows, `Default` badge, `↑`/`↓` reordering, live validation, and detection report).
  - The first listed size acts as the character's default `1.0x` height (enabling Visualiser comparisons even when a profile has no Height infotag), and selecting any size from the Visualiser's **Size** dropdown scales their height, feet, penis, and volume together.
- **Compact Friends & Member List Option**: Added an **Appearance** toggle to display Character Friends as regular name rows instead of avatar cards with tighter row and section spacing across **Friends**, **All Friends**, and **Members**.
- **Compact Chat Line Break Spacing Option**: Added an **Appearance** toggle to remove extra inter-line padding on single `\n` breaks, tighten `\n\n` paragraph gaps, and reduce message card spacing (with instant feed height cache invalidation).

### Changed
- **Default Average Foot Length**: Updated the default foot length for characters without a custom `featherfootlen` from `30.0 cm` to **`28.2 cm`**.
- **Stronger `[sup]` & `[sub]` Formatting**: Reduced superscript/subscript scale from `0.8×` to `0.62×` (distinct from `[small]`), separated vertical alignment (`TOP` / `Center` / `BOTTOM`), and preserved full base-font row height on wrapped `[sub]`/`[sup]` lines so wrapped subtext stays anchored at the bottom baseline.
- **High-Contrast Typing Indicator Pill**: Redesigned the `<x is typing>` indicator as an elevated, theme-aware rounded pill with crisp border, primary-contrast text, and brightened accent dots so it stands out cleanly on `DefaultNavy` and every other theme.
- **Unified Unread & Mention Sidebar Styling**: Standardized theme-harmonized unread/mention row tints, outlines, and high-contrast count badges across PMs, channels, folders, character tabs, and console alerts.
- **Shared Visualiser 3D Model Colors**: Preserved per-figure 3D model skin and nail colors in shared `[i=fvis1://...]` BBCode snapshots and inline previews while omitting unused colors.

### Fixed
- **Classic Message Layout Baseline Alignment**: Aligned `[timestamp]`, optional message tags, and clickable sender names to the exact first rendered text baseline across all font sizes (`12–24 pt`), display scales (`1×–2×`), wrapped messages, and leading/inline eicons without laying out message bodies twice.

## [0.11.1] - 2026-12-26

### Added
- **Windows Installer & Standalone Portable Edition**:
  - Added an optional per-user Windows installation prompt on first launch with Start menu and Windows Installed apps registration, custom install drive/folder, custom data folder (with non-destructive copy of existing data), optional desktop shortcut, 30-day dismissal reminder, and clean uninstallation that preserves user data.
  - Added a standalone **Feather Portable** Windows release (`Feather-<version>-windows-x86_64-portable.exe`) with embedded FFmpeg and license, sibling `feather-data` storage, no installation prompts, and portable-only self-update matching.
  - Added a Windows-only **Installation** section in **Settings** showing edition, install status, shortcut state, executable/data/log locations with **Open Folder** buttons, FFmpeg & update channel details, and an **Install Feather…** button to reopen setup after dismissing the initial prompt.
  - Added local Windows VM build and QEMU Guest Agent sync scripts (`scripts/build-windows-vm.sh`, `scripts/sync-windows-vm.sh`).
- **Horizon Migration**: Added automatic detection and guided import of existing Horizon installations (settings, character data, logs, and drafts) on first launch and in **Backup Center → Horizon**.
- **Persistent Message & Ad Drafts**: Automatically saves and restores unfinished messages and RP ads per character and conversation in Horizon-compatible `drafts.txt` files across disconnects, failed sends, and restarts, with an opt-out toggle in **Settings → Chat & BBCode**.
- **Status Symbols Option**: Added an **Appearance** setting (with live 8-status preview) to display distinct vector symbols (dot, eye, crown, crescent moon, clock, gear, DND disc, cross) instead of plain color-coded status dots across the UI.
- **Custom Windows Executable Icon & Crash Reporting**: Embedded a multi-resolution Feather icon (`16×16`–`256×256`) into Windows executables via `build.rs` (both MinGW and MSVC), and added native Windows error dialogs plus `%APPDATA%\feather\crash.log` recording on startup failures or panics.

### Changed
- **Manage Data** now asks you to log out of characters whose history you’re restoring from a ZIP, just as it does for direct Horizon imports. Other characters can stay connected. Feather blocks new sign-ins and backups during the import.
- **ZIP restores** keep your current log folder, even when the backup came from a computer that stored logs elsewhere.

### Fixed
- **Standalone Windows Executable (No `VCRUNTIME140.dll` Required)**: Enabled static MSVC CRT linking (`+crt-static`) for Windows builds and added a CI dependency verification check so `feather.exe` runs out-of-the-box on clean Windows installations (including Windows 11 IoT LTSC) without requiring the Visual C++ Redistributable.
- **First-Startup Default Theme on Windows Light Mode**: Explicitly locked egui's theme preference and styled both dark and light slots in `ThemePalette::apply_to_egui` so first launch on Windows Light mode never renders an unstyled white background.
- **Right Sidebar Status Alignment**: Optically aligned inline status dots, status symbols, and bookmark dots with Roboto text metrics and font-aware row heights in the right sidebar user list.
- **Windows VM Shared Folder Startup (`os error 1005`)**: Added fallback path normalization in `windows_setup/` so launching Feather from VirtIOFS / VM shared folders works cleanly even when another copy is installed.
- **Chat history imports** now stage each conversation and its index before replacing local files. ZIP and Horizon imports skip damaged or changed logs with a warning instead of merging partial history. If the final replacement fails, Feather attempts to restore the previous index.
- **Quitting, updating and installing** now use the same process to save settings and drafts. If Feather can’t launch setup or restart for an update, your chats stay connected.
- **Settings** now loads current values when opened from the account menu or visualiser. Edits to highlights, blocked tags and the custom log folder are saved when closing Settings or launching setup.
- **Settings → Installation** on Windows now opens the current character’s log folder when available, otherwise the log root. Connected characters also start using a newly selected log folder without reconnecting.

## [0.11.0] - 2026-12-26

### Added
- **3D Visualiser Models (Penis & Foot)**:
  - Added an orthographic 3D penis model (4× supersampling, linear mipmapping, calibrated 25% base cutoff, girth adjustment, and per-figure **Use 3D model** toggle when linked images exist) that automatically replaces default phallic silhouettes when no custom image is set.
  - Added an orthographic 3D foot model with 4 selectable views — **Sole**, **Top view** (looking down while standing), **Side up** (standing upright), and **Side down** (resting flat on the ground at exact heel-to-toe horizontal scale) — plus live `F12` Dev Tools alignment tuning.
  - Added automatic skin-tone detection from F-List `Skin Color` profile infotags (`profile/skin_tone.rs`), keeping detected tones local and private when sharing.
- **Guided Profile Metadata (FPM) Editor & Gallery Picker**:
  - Replaced the flat FPM form in **Settings → Profile Metadata** with a 4-step guided editor featuring field explanations, visual examples, a final review, per-character drafts, and live-profile conflict handling (keep your draft or load updated values).
  - Added a **Gallery picker** to browse your character's F-List albums and pick a portrait or Visualiser image directly (pasting direct image URLs remains supported).
  - Added **Copy BBCode & open editor**, which copies the generated tag and opens the active character's F-List edit page using their numeric ID (**Copy BBCode** also works offline).
  - Added FPM Visualiser extensions for 3D foot length (`featherfootlen`, supporting `in`/`"`, `cm`, `mm`, `m`, and `ft`, defaulting to `30 cm`), skin color (`featherskincolor`), and toenail color (`feathernailcolor`).
- **Top-Right Visualiser Button & Session Persistence**: Added a **Visualiser** button with a ruler icon to the top-right toolbar (before **Backups**). Opens with just your active character on the first click of a session, and re-opens your exact previous Visualiser state whenever closed and returned to.
- **Inline Chat Comparison Embeds & Saved Characters**: Shared `[i=fvis1://...]` Visualiser BBCode now renders as a live inline preview in chat (respecting media-embed preferences) with an **Open in Visualiser** button. Replaced legacy custom presets with **Saved Characters** (`★ Save <Character>` / `↻ Update <Character>`) for quick side-by-side comparisons across views.
- **Visualiser UI Options & Penis Weight Estimation**: Added a collapsible **UI Options** panel with **White / Black / Transparent** canvas backgrounds (transparent exports true alpha via two-frame difference matting), automatic **Black** default on dark themes (`DefaultNavy`, `Dark`, `TruePureDark`, `Dracula`, `Frappe`, `Macchiato`, `Mocha`), and toggles for cards, grid lines, ruler, ground line, and target top line. Weight mode in Penis comparisons now estimates phallic mass from length and girth (`0.95 g/cm³`).
- **Single-Instance Launch**: Launching Feather when the same version is already running now focuses the existing window instead of spawning a duplicate instance (Linux Unix socket and Windows Win32 event).

### Changed
- **Compact Floating Figure Editor Card**: Replaced the wide single-line selection bar with a compact, centered floating card (no rename text box), a 3-way **`Person` | `Foot` | `Penis`** toggle bar, and an auto-sizing contextual view dropdown (scales up to 4 visible options before scrolling).
- **Universal Profile Compare Button & Bare-Inch Detection**: The profile **Compare** button now appears whenever a character has any detectable height or penis length (opening directly into Penis mode when only penis length is detected), adds a subtle sheen animation when FPM metadata is present, and treats bare numeric cock-length fields as inches.
- **Updated Default Silhouettes & JSON Manifest**: Replaced default male and female silhouettes (mapping `Female`, `Shemale`, `Herm`, and `Transgender` tags to the female silhouette) and moved silhouette/reference definitions into `assets/silhouettes/silhouettes.json` compiled via `build.rs`.
- **Visualiser Own-Character Labels**: Replaced `"You"` stage labels with your active character's actual name for cleaner shared screenshots.
- **Right Sidebar Auto-Switching**: Switching to a channel automatically selects **Members**, and switching to a DM or Console selects **Friends** (never auto-switching to **All Friends**).
- **Visualiser Architecture Consolidation**: Split `visualize_modal.rs` (~2,108 lines) into focused `visualiser/` modules (`comparison.rs`, `state.rs`, `views.rs`, `editor.rs`, `overlays.rs`, `capture.rs`, `inputs.rs`, `references.rs`, `saved_chars.rs`, `view_kind.rs`), unified stage/embed/snapshot builders, and standardized weight precision (`0.001 kg` min).

### Fixed
- **Zero-Shift Conversation Opening**: Eliminated the 2-frame chat layout jump when opening conversations with images by fixing `ScrollAnchorTracker` offset validation, gating fetches on discarded frames, persisting external media dimensions (`cache/media_dimensions.json`), bounding the feed cache with a 16-view LRU, and reserving exact DM header avatar slots.
- **Right Sidebar Width Creep**: Fixed a layout feedback loop in the channel **Members** search pill (`Frame` stroke margin + `TextEdit` horizontal margin) that caused the right sidebar to gradually widen to `380 px` when viewing Members or typing a filter.
- **Visualiser Sharing, Caching & Capture Stability**: Prevented stale profile data from leaking into new comparisons or shared BBCode, preserved saved characters and per-figure views when sharing, fixed `Clear Refs → Remove` selection crashes, removed per-frame embed/outline cache cloning, and hardened transparent capture cancellation and timeouts.

## [0.10.2] - 2026-12-25

### Added
- **Volume (Cumshot) Comparison Mode**: Added a **Volume** tab to the Visualiser and a **💧 Compare Volume** button below the `Cumshot size` field on F-List profiles. Maps all 8 F-List cumshot tiers (`Nothing` through `Infinite`) and custom volumes onto a real-world-scale container ladder (**Cups → 600mL Bottles → Milk Jugs → Standard Barrels → Olympic Pools → Oceans**) with bottom-up pyramid stacking, fractional apex fill levels, and explicit per-unit range thresholds.
- **Penis View Modes & Side View**: Added **Opposite** (alternating left/right) and **Left → Right** layouts plus a **Side View** toggle inside the collapsible Visualiser sidebar. Side-view images and the new horizontal side-view silhouette are measured left-to-right, spin `-90°` in Vertical mode, stay unrotated on the left, and mirror horizontally on the right in Opposite mode.
- **FPM Visualiser Extensions (`featherpenissideimg` & `feathercumvol`)**: Added support for custom penis side-view images and custom cumshot output volumes in FPM profile metadata (`[i=fpm1://...][/i]`), complete with generator inputs and live detection checks under **Settings → Profile Metadata (FPM)**.
- **Visualiser Share Menu (Clean Image Auto-Upload & `"See comparison"` BBCode)**: Replaced the top-right share button with a bottom-right floating Share button offering:
  - **Save Image**: hides all UI overlays for a spotless canvas capture with a unique random filename, automatically uploading and copying the link when an image uploader is configured (or saving to PNG + clipboard otherwise).
  - **BBCode**: copies a compact `[i=fvis1://...]` snapshot that renders as plain italic text on other F-Chat clients and as a clickable **`📏 See comparison`** button inside Feather chat messages that recreates the exact Visualiser state and view settings.
- **Floating Translucent Character Cards & Profile Pic Only Toggle**: Replaced bottom stage labels with slightly translucent cards showing the character's profile picture, clean character name, and measurement. Cards anchor to each figure's topmost opaque pixel (Vertical) or farthest opaque tip (Horizontal), tuck into unoccupied transparent alpha pockets inside images, cap drift distance, and automatically widen figure spacing if needed. Added a **Profile Pic Only** toggle in the sidebar to display just the character's portrait.

### Changed
- **Pixel-Accurate 4px Alpha-Outline Nesting**: All Visualiser layouts (**Vertical**, **Opposite**, and **Left → Right**) now extract per-texture opaque contours and pack adjacent silhouettes tightly within 4px of each other's opaque pixels.
- **Crisp 1024px SVG Silhouettes**: Increased built-in and custom SVG silhouette rasterization resolution from `384px` to `1024px`, doubled curve/ellipse tessellation, and enabled linear mipmapping for sharp edges at every zoom level.
- **Unified Visualiser Mode Bar**: Styled the top-center `Length | Weight | Volume` switcher as a framed segmented bar matching the sidebar's `Friends | Members` control, and moved Penis layout options into the collapsible left menu.

## [0.10.1] - 2026-12-25

### Added
- **Pinned Eicon Drag Reordering**: Hold and drag pinned eicons in the EIcon Picker to reorder them within per-character and global pin groups, with a floating preview and insertion bar.
- **Account-Aware F-List Notification & Note Indicators**: Clicking the sidebar Notifications or Notes button remembers the current count per account and only highlights the button again when the count changes.
- **Floating Channel Member Controls**: Replaced the bottom member filter bar with a top floating search pill, circular sort/filter button, and Visualiser-inspired translucent glass sort & filter overlay.

### Changed
- **Unified Ads Modal & Ad-Only Targets**: Combined Ad Launcher and Ad Center into a single 2-tab dialog (`Ad Launcher` | `Ad Center`), and filtered Target Channels to show only channels where RP ads are allowed.
- **Consistent Modal Headers & Tabs**: Centered titles across all standard modals and standardized 2-section dialogs (Ads, EIcon Picker, Channel Browser, Recent Conversations, Character Search) onto a shared top-header segmented tab bar.
- **Character Search Results Layout**: Removed the redundant Search Again button, moved the name/status filter (left) and Looking Only toggle (right) to a pinned bottom bar, and centered the results summary and section dividers.
- **Channel Browser Auto-Refresh & Sorting**: Refreshes official channels and open rooms on open and every 60 seconds while visible, sorts both lists by descending user count, and centers the filter input.
- **Eicon Mosaic Alignment**: Mosaics now always skip the first line (even on an empty draft) so rows stay aligned in clients that render the sender's name inline.
- **Visualiser Penis Mode Defaults**: Opening or switching to Penis mode (and Auto-Pick for phallic shapes) now selects only the 2 L bottle as the built-in reference while keeping the personal "You" comparison available.
- **Core & Asset Modularization**: Split `session.rs` into focused submodules under `fchat-core/src/session/`, extracted all 25 Visualiser silhouettes into standalone `.svg` files under `assets/silhouettes/`, and unified BBCode rendering under `bbcode/render/`.

### Fixed
- **BBCode Layout, Spoilers & Emoji Copy**: Styled BBCode blocks now start cleanly on separate lines, opening nested dropdowns preserves revealed spoiler IDs, and copying mixed text/emoji preserves the full text run.
- **Modal Footer Clipping**: Fixed bottom button clipping in the Channel Browser (including at larger font sizes) and Ad Launcher footers.
- **Session Reconnect & PM Status Cards**: Queued outgoing messages now pause during reconnects instead of dropping, explicit disconnects clear pending sends, and consecutive duplicate PM status cards are properly suppressed.
- **Profile Appearance Persistence**: Custom portraits and name colors survive profile cache eviction, and multiple updated instances merge saved appearance changes instead of overwriting unrelated characters.

### Performance
- **Packed Eicon Index**: Significantly reduced eicon index and search memory; background sync shares the current index and applies small deltas without copying every name.
- **Bounded Animated GIF & Image Decoding**: Animated GIF previews stop decoding after 60 frames, and bounded image decoding reduces peak memory spikes.
- **Idle Profile & Offline Status Eviction**: Full cached profiles expire after 30 idle minutes (capped at 100 profiles with active views protected), and offline characters release status text while keeping their identity and relationships.

## [0.10.0] - 2026-12-25

### Added
- **Full Video Playback & Lightbox Player**: Clicking a video now opens a full-resolution player (up to 4K) with play/pause, restart/replay, a seekable timeline with elapsed and total time, volume slider, mute toggle, and zoom controls. Inline video embeds adapt by size: clips under 10 MB play full-length muted inline (one visible clip at a time), 10–25 MB show a lightweight preview with full playback on click, and clips over 25 MB offer click-to-download playback (up to 1 GiB). The bundled Windows FFmpeg helper now includes continuous video/audio decoding and seeking.
- **Eicon Mosaics**: Added a **Mosaics** tab to the eicon picker. Select two or more eicons in chat or in draft BBCode and right-click **Save as mosaic** to save horizontal, vertical, 2×2, 3×3, or larger grids across characters. Clicking a mosaic always appends it on a fresh line at the end of the message; right-click to remove. Previews load lazily only while visible.
- **Public Profile Friends Tab**: Profiles that share a public friend list now show a **Friends** tab with a responsive, virtualized avatar-only grid. Clicking an avatar opens that character's profile; private lists remain hidden.
- **Eicon Picker Focus Toggle**: Added **Keep chat input focused when opening the eicon picker** under **Settings → Chat & BBCode** (off by default) so arrow keys can reposition the chat caret before inserting an eicon.

### Changed
- **Major Codebase Modularization**: Split `app.rs` (~5,496 → ~232 lines) and `modals.rs` (~3,652 → ~380 lines) into focused feature modules (`app/chat_view/`, `app/events/`, `modals/`, `profile/viewer/`, `media/player/`), keeping new modules under 500 lines and updating `ARCHITECTURE.md`.
- **Unified Dialogs & Background Tasks**: Consolidated logout, close-tab, and quit confirmations into one shared component, unified modal frames and action dispatch, and moved image and uploader config file reads off the UI thread.

### Fixed
- **Confirmation Dialog Sizing**: Log Out, Close Tab, and Quit dialogs now auto-fit their content without excessive blank space below the buttons.
- **Visualiser Cleanup on Escape**: Pressing `Escape` to close the Visualiser now runs the same media cleanup as closing it with the mouse.
- **Cross-Tab Eicon Refresh**: Refreshing the eicon index now clears cached eicon search results on inactive tabs as well.

## [0.9.10] - 2026-12-24

**Upgrading on Windows from v0.9.9 or earlier?** Download and extract the entire Windows ZIP once. Keep `feather-ffmpeg.exe` and its license beside `feather.exe`. Older updaters only install the main executable. Future in-app updates will also install the video preview helper.

### Added
- Windows builds now include FFmpeg for video previews. If the helper is missing, a warning beside the failed preview links to the release downloads.
- A bundled Japanese fallback font displays kana, common kanji, and Japanese punctuation.

### Changed
- The eicon picker now scrolls continuously and fits more closely to the available width. It draws only nearby rows, and pinned eicons can leave the image cache without losing their pins.
- Modern and Classic chat reuse parsed BBCode and message groups, and skip distant offscreen groups after measuring them.
- Chat, ads, and status updates share the same BBCode editing controls. The status editor's eicon button now opens the picker.
- Ordinary chat repaints skip general settings serialization. Feather saves changed preferences together and retries failed writes.

### Fixed
- Each character retains separate searches, sidebar filters, editor history, dialog drafts, spoiler visibility, and expanded ads. Finished uploads return to the character and conversation that started them.
- Closing or reordering tabs and switching characters from the system tray now keep the intended character selected.
- Profile dropdown titles respect surrounding colors, and centered text stays centered inside nested dropdowns. Successive dropdowns and the rightmost kink column now fit within the profile window.

## [0.9.9] - 2026-12-24

### Changed
- Added collapsible DM status text and kept pinned eicons in memory. Version 0.9.10 revises how pinned images are cached.

## [0.9.8] - 2026-12-24

### Added
- Added kink comparisons and subkinks, system tray controls, confirmation dialogs, and a message send queue.

## [0.9.7] - 2026-12-23

### Fixed
- Fixed a crash when choosing a local image for a Visualiser preset.

## [0.9.6] - 2026-12-23

### Added
- **FPM Timezone Auto-Detection (`settings/fpm_tab.rs`)**: The Profile Metadata generator now detects the computer's IANA timezone and offers it as the default when the timezone include is enabled.
- **Live Local-Time Clock (`modals.rs`, `timezone.rs`)**: The profile sidebar shows a ticking local-time clock for characters whose profiles advertise an FPM timezone (via `chrono-tz`).
- **Visualiser Weight Comparison Tab (`visualize_modal.rs`, `visualiser/`)**: A new **Weight** tab compares objects by mass (kg/lb), reusing the same presets and silhouettes with per-object weights shown on top of each figure.
- **Interactive Full-Window Visualiser (`visualize_modal.rs`, `visualiser/`)**: The Visualiser now uses the whole window with overlaid controls, a toggle-able translucent glass sidebar, and clickable figures that can be selected, renamed, reordered, and adjusted inline.

### Changed
- **Visualiser Save-as-Preset (`visualize_modal.rs`)**: replaced the cramped inline name field with a "Save this preset" button that opens a name prompt modal.

### Fixed
- **True Pure Dark Button Hover (`theme.rs`, `app.rs`)**: hover highlights on sidebar/toolbar buttons are now clearly visible against the near-black background.
- **Login Screen Blank Space (`login_view.rs`)**: removed a large empty gap that appeared below the password field while authenticating.

## [0.9.5] - 2026-12-23

### Added
- **F-List Profile Metadata (FPM v0.4.0) Standard (`fchat-protocol/src/fpm.rs`, `settings/fpm_tab.rs`)**:
  - Full spec-conformant `[i=fpm1://...][/i]` parser, cascade fallback chain, 4-sequence escaping, and parsed-host allowlist security checks supporting `avatar`, `namecolor`, and `timezone` (taking priority over legacy tags while keeping legacy fallbacks intact).
  - Feather Visualiser extension keys (`featherheightimg`, `featherpenisimg`) allowing characters to specify custom images for Height and Penis comparisons.
  - Added **Settings → Profile Metadata** with a per-character synced BBCode generator, live active-character profile detection (**🔄 Refresh My Profile**), and a paste-to-test snippet validator.
- **Profile Compare & Visualiser Upgrades (`profile/measurements.rs`, `modals.rs`, `visualiser/`)**:
  - Special blue **📏 Compare** button directly below **💬 PM** on profiles that include FPM custom Visualiser images.
  - **Compare Mode** dropdown in the Visualiser sidebar to switch live between **Height** and **Penis (Length & Girth)**, automatically loading **"You"** from your active character's profile (including your own FPM images if set).
  - Right-clicking bare numbers (without units) in Penis Length, Girth, or Diameter on a profile offers **Visualise (assume inches)**.
  - Added **📏 Compare (... × ... dia)** directly below penis fields (using a new generic phallic SVG silhouette scaled to exact length × diameter) and **📏 Compare Height** directly below Height, with clean `"<Character Name>'s <property>"` Visualiser labels.

### Changed
- **Crate & Internal Identifier Cleanup**:
  - Renamed `horizon-ui` crate and `HorizonApp` / internal UI IDs to `feather-ui` and `FeatherApp` while preserving 100% compatibility with existing settings, Horizon v2 backups, and F-List profile tags.

### Fixed
- **Visualiser Bottom Label Overlap (`visualiser/stage.rs`)**:
  - Stacked Metric and Imperial measurements onto two centered lines and clipped each slot's labels to its neighbor midpoint band so adjacent labels never overlap.

---

## [0.9.4] - 2026-12-23

### Added
- **macOS Universal Support (`.app`)**:
  - Universal Apple Silicon + Intel `Feather.app` bundle with macOS Keychain password storage and in-app self-updater support.
- **Draggable Sidebar Folders & PM Folders (`chat/sidebar_folders.rs`, `sidebar_list.rs`)**:
  - Channel folders and new **Private Message folders** can be dragged up and down to reorder, collapsed/expanded with unread count badges, right-clicked to **Rename** or **Delete** (releasing items back to ungrouped), and you can drag channels or PMs directly onto folder headers or across folders.
- **Draggable Top-Bar Character Tabs (`chat/tab_drag.rs`)**:
  - Reorder open character tabs horizontally via drag-and-drop while keeping the active tab selected.
- **F-List Profile Gallery Tabs (`profile/gallery_tabs.rs`, `fchat-protocol`)**:
  - Supports F-List's multi-gallery image categories in the Profile Viewer with category tab pills, `All` view, and tab-scoped hover previews and lightbox navigation.
- **Global Media Embed Policy (`Settings → Chat & BBCode`)**:
  - Choose when links auto-embed globally: **Only with friends and bookmarks** *(default)*, **Only with friends**, **Always**, or **Never** (per-conversation overrides still apply).
- **User Message Divider Lines (`Settings → Appearance`)**:
  - Optional horizontal divider line between consecutive messages from different senders.
- **Logout Confirmation Modal (`chat/logout_modal.rs`)**:
  - Prompts before disconnecting an active character tab.

### Changed
- **Major RAM Reduction via `mimalloc`**:
  - Switched Feather's global allocator to `mimalloc`, eliminating multi-thread glibc arena bloat and cutting long-session RAM usage dramatically.
- **EIcon Picker Auto-Focus**:
  - Opening the EIcon Picker (or clearing its search) automatically focuses the search input.
- **Cleaner Right Sidebar**:
  - Removed the inline right-sidebar profile tab in favor of **All Friends** on DMs and Console.

### Fixed
- **Chat Scroll Stability**:
  - Eliminated vertical scroll jumping when switching character tabs, loading embeds, or resizing the window.
- **Scrollable Channel Description, Report & Memo Editors**:
  - Wrapped multiline editors in vertical scroll areas so long BBCode channel descriptions, reports, and memos scroll cleanly while editing.
- **Chat Input Line Wrapping**:
  - Locked chat input wrap width to the viewport and prevented accidental line breaks while typing.
- **Version Sync in Release Pipeline**:
  - Fixed `v0.9.3` reporting `0.9.2` internally and added an automatic `Cargo.toml` version sync check to `scripts/release.sh`.

---

## [0.9.2] - 2026-12-22

### Added
- **In-App Self-Updater (`updater/install.rs`, `updater/mod.rs`, `.github/workflows/release.yml`)**:
  - One-click **⬇ Download & Install** inside the Update Available modal for Linux AppImage and Windows `.zip` builds, with a live download progress bar, automatic pre-update settings backup, SHA-256 verification against `SHA256SUMS.txt`, atomic binary swap, and **↻ Restart Feather Now** (with a connected-character warning).
  - Periodic background update checks every 4 hours while Feather stays open.
- **Selectable Emoji Styles (`emoji/`, `settings_modal.rs`)**:
  - Added **Settings → Appearance → Emoji Style** with **Microsoft Fluent (Flat)** as the default, plus **Microsoft Fluent (3D)**, **Twemoji**, **Google Noto Color**, **OpenMoji Color**, **OpenMoji Black (Tinted)**, and **Noto Emoji (Monochrome)**, with on-demand disk caching and a live 12-emoji preview strip.
  - Inline color emojis render across chat, ads, profiles, statuses, guestbooks, logs, Mark prefixes, and Mark quick-emoji buttons while preserving exact Unicode copy/selection.
- **Per-Conversation Media Embed Toggle (`ConversationSettings`, `modals.rs`)**:
  - Added **Inline media embeds** (`Default` / `Enable` / `Disable`) in Conversation Settings for both DMs and channels.
- **Darkened Connection & Reconnect Overlay (`chat/connecting_overlay.rs`)**:
  - Darkens the chat workspace (keeping the top tab bar interactive) with a smooth rotating arc spinner while connecting, and shows a **⚠ Connection Failed** warning with error details, a live second-by-second retry countdown, progress bar, and **↻ Retry Now** / **Characters** buttons when reconnecting or disconnected.

### Changed
- **Redesigned Edge-to-Edge Chat Embeds (`media_ui.rs`)**:
  - Enlarged inline media embeds to up to `560×460` with zero inner padding so media fills the rounded card edge-to-edge, with smooth hover-only floating icon buttons (`↗` Open in browser, `✕` Hide embed) and a subtle resolution/video badge.
- **Cleaner Left Sidebar Header Layout (`app.rs`)**:
  - Moved global sidebar actions (**Quick Jump**, **Recent Conversations**, **Mark All Read**) into a centered, evenly spaced row below **Console**, and fixed single-row header layouts for **Private Messages** and **Channels** so titles never clip into action buttons at any sidebar width.

### Fixed
- **Full-Resolution Chat Media Embeds (`media.rs`)**:
  - Raised `MAX_EMBED_DIM` from `720px` to `2048px` with `Lanczos3` scaling for static images (keeping multi-frame animated GIFs at `720px`), eliminating blurry downscaled embeds and lightboxes.

---

## [0.9.1] - 2026-12-22

### Added
- **Vanish (`chat/vanish_modal.rs`)**:
  - Right-click any character → **◌ Vanish this user** (with confirmation dialog) to softly hide their RP ads, online/member/friends list entries, and Character Search results across all characters without blocking them. Their PMs and public channel chat remain visible with a distinct `◌ ` symbol and dusty-violet name color.
- **Mark / Global Bold Name Prefixes (`chat/prefix_modal.rs`, `theme.rs`)**:
  - Right-click any character → **🏷 Mark this user...** to add a custom bold prefix (supporting Unicode text and emojis, stripping eicons) that appears before their name everywhere across all characters (chat, PM headers, sidebars, user lists, hover cards, profiles, guestbooks, search, logs, and `[user]` tags).
- **Per-Character & Global EIcon Pinning (`chat/eicon_picker.rs`, `fchat-storage/src/backup.rs`)**:
  - Right-clicking any eicon now offers both **Pin for this character** and **Pin for all characters**, with direct two-way Horizon backup import/export for per-character pins.
- **New Themes (`theme.rs`, `fchat-storage/src/settings.rs`)**:
  - Added **True Pure Dark** (true `#000000` OLED black backgrounds) and the full Catppuccin family: **Catppuccin Latte**, **Catppuccin Frappé**, and **Catppuccin Macchiato** alongside **Catppuccin Mocha**.
- **Profile-Only BBCode Tags (`fchat-bbcode`, `bbcode_render.rs`)**:
  - Implemented `[center]`, `[right]`, `[indent]`, `[collapse]`, and refined `[big]` (`1.45×`) for profiles while keeping chat messages left-aligned.

### Changed
- **In-Conversation Status Cards (`chat/status_card.rs`)**:
  - Status changes, sign-ins, and sign-outs in conversations now render as distinct themed cards that cannot be mistaken for regular chat messages.
- **Modernized Ad Center & Ad Launcher (`ads/`)**:
  - Rebuilt the Ad Center and Ad Launcher with Feather's modern UI style, full BBCode formatting toolbar, live preview, and rendered BBCode ad cards.
- **Centered Character Selection (`char_select.rs`)**:
  - Centered the character selection grid inside a clean 75%-width card.

### Fixed
- **ShareX `.sxcu` Uploader (`uploader/sxcu.rs`, `uploader/mod.rs`)**:
  - Added full `Body` mode support (`Binary`, `MultipartFormData`, `FormURLEncoded`, `JSON`, `None`), ShareX template variable expansion (`{filename}`, `$filename$`, `{filename_without_ext}`, `{ext}`, `{random:...}`, `{alphanumeric:N}`, `{hex:N}`, `{uuid}`, `{header:...}`, etc.), `Parameters` query params, custom `Content-Type` preservation, and unique clipboard filenames (`clipboard-<id>.<ext>`).
- **Ad Center Card Buttons (`ads/center.rs`)**:
  - Fixed click hit-testing so Duplicate and Delete buttons on individual ad cards respond reliably.
- **Vanish & Mark Modal Sizing (`chat/vanish_modal.rs`, `chat/prefix_modal.rs`)**:
  - Added generous dimensions and pinned footer buttons above a bounded scroll area so action buttons never clip at the bottom.

---

## [0.9.0] - 2026-12-21

### Added
- **Cross-Tab Shared Server State (`fchat-core/src/shared_state.rs`)**:
  - Multiple open character tabs on the same F-Chat server now share a single online `characters` table and a single bounded `user_ads` cache (deduplicated across all channels, capped at 4 distinct ads per character and 600 senders with a 4-hour TTL), cutting multi-tab RAM usage significantly while keeping per-character friend lists isolated.
  - The **View Ads** modal now shows all channels an ad was posted in as clickable jump links.
- **Taskbar Flashing & Unread Window Title Badge (`app.rs`, `audio.rs`)**:
  - Background notifications now trigger native taskbar flashing on both Linux (`_NET_WM_STATE_DEMANDS_ATTENTION` / `xdg_activation_v1`) and Windows (`FlashWindowEx`), clearing automatically on focus.
  - Dynamically updates the window title with unread indicators (`(N) Feather` / `• Feather` / `Feather`) and attaches Feather's icon and desktop entry hint to Linux desktop notifications.
- **Open-Source Collaboration & Documentation**:
  - Added GNU GPL-3.0 `LICENSE`, `ARCHITECTURE.md`, `CONTRIBUTING.md`, `CLAUDE.md`, `rustfmt.toml`, GitHub PR/Issue templates, and enforced `RUSTFLAGS: -D warnings` in CI.

### Changed
- **Streamlined EIcon Picker (`chat/eicon_picker.rs`)**:
  - Replaced the separate `"By name:"` bar and redundant tabs with a single unified search bar that shows **Pinned** eicons by default and searches immediately as you type (exact match first, including unindexed names).
  - **Shift + Left-click** inserts an eicon without closing the picker so you can insert multiple eicons in sequence.
- **On-Demand Visualiser Presets & Real BBCode URLs (`visualiser/preset_cache.rs`, `visualize_presets.rs`)**:
  - Custom Visualiser presets now load lazily only while the Visualiser or **Settings → Visualiser** is open, and immediately unload from RAM/VRAM on close.
  - Presets can now be created with just an Image URL (no local file required), existing presets have an inline editable `URL:` field in Settings, and `Copy BBCode` requires a real `http://`/`https://` URL instead of copying an `[url=IMAGE_URL]` placeholder.

---

## [0.8.5] - 2026-12-21

### Added
- **Cross-Character Friend Indicators (`hover_card.rs`, `fchat-core/src/session.rs`)**:
  - Cached account-wide friend pairs so hovering over a character who is friends with another one of your characters displays **`★ Friend of <characters>`** directly on the hover card.
- **Windows Wine Testing Setup (`run-wine.sh`, `.cargo/config.toml`)**:
  - Added MinGW cross-compilation config (`x86_64-pc-windows-gnu`) and a `run-wine.sh` helper script to build and launch `feather.exe` in Wine with a portable `feather-data/` directory.

### Changed
- **Memory Management (`cache/evict.rs`, `media.rs`)**:
  - Added hybrid tiered idle-TTL eviction (10 minutes for heavy assets `>= 512 KB`, 60 minutes for small assets) combined with a 180 MB byte-budget LRU ceiling to keep long-running RAM usage low.
- **GitHub Repository Migration (`updater.rs`, `visualize_presets.rs`)**:
  - Pointed the built-in GitHub Releases update checker and HTTP user-agents to `JahiJackal/Feather`.

### Fixed
- **Click-Through Hover Cards (`hover_card.rs`)**:
  - Rewrote character hover cards to paint purely via `ctx.layer_painter(LayerId::new(Order::Tooltip, ...))` so mouse clicks pass cleanly through to underlying names, tabs, and buttons without ever blocking interaction.

---

## [0.8.4] - 2026-12-20

### Changed
- **Rebranded to Feather**:
  - Renamed the application, binary (`feather`), desktop entry, window titles, and release artifacts to **Feather** with a new pearl-white feather icon on a twilight-indigo to sky-cyan badge.
  - Preserves 100% backwards compatibility with existing `fchat-rs` and `horizon-rs` data directories, saved passwords, and Horizon backups.
- **Measurement Visualiser Upgrades (`visualiser/stage.rs`, `visualiser/sidebar.rs`)**:
  - Enlarged the Visualiser modal to match the Profile screen's 92% viewport dimensions.
  - Preserved exact natural aspect ratios for every SVG and picture (uniformly scaling the vertical ruler when wide items need horizontal room instead of squishing them).
  - Made all left-sidebar categories collapsible, added a collapsible **Add Input** menu (supporting custom name, height/unit, shape/preset, and optional custom image URL), and added **Copy BBCode** buttons (`[url=...]Visualiser: <size>[/url]`) for custom presets.
- **Chat UX & Polish (`chat/widgets.rs`)**:
  - Added clear hover feedback on clickable character names (hand cursor, smoothly animated tinted pill, and underline).
  - `/me` posts now render `<person>` inline before the action message in bold-italic sender color inside the same wrapped line.
  - Added subtle bottom breathing room below the newest message with a smooth, theme-blended quadratic gradient typing indicator bar (no hard dividing edge).
  - Recent Conversations modal now stays open when clicking **Open PM** / **Join** so you can open multiple conversations in quick succession.
  - Left-sidebar PM hover cards now show conversation-appropriate actions (`Left-click: Open Conversation • Middle-click: Close • Drag: Reorder`).
  - Disabled click-and-drag scrolling in chat and log feeds so dragging with a mouse cleanly selects text.

### Fixed
- **Inline BBCode Line Breaks (`bbcode/inline_layout.rs`)**:
  - Batched consecutive inline styled text nodes (`[b]`, `[i]`, `[u]`, `[s]`, `[color]`, `[big]`, `[small]`, `[sub]`, `[sup]`) into a single `LayoutJob`, eliminating spurious line breaks after closing formatting tags while preserving exact BBCode drag-selection.
- **Linux Saved Password Persistence Across Reboots**:
  - Saved passwords on Linux now always persist to an owner-only (`0600`) file in `data_dir` (and automatically backfill from the volatile kernel `keyutils` session keyring), fixing password prompts after every reboot.

---

## [0.8.3] - 2026-12-20

### Added
- **Two-Way Imperial ↔ Metric Hover Conversions (`unit_convert.rs`)**:
  - Hovering over measurements in chat, profiles, ads, status messages, guestbooks, logs, and Profile Info fields automatically displays live conversions (`1'6"`, `5 ft 10 in`, `1m50cm`, `180 cm`, `1.75 m`, `25 mm`, `150 lbs`, `70 kg`, etc.).
- **Measurement Visualiser Modal (`visualize_modal.rs`, `svg_silhouettes.rs`)**:
  - Right-click any length measurement to open **`📏 Visualise`**, rendering crisp anti-aliased black SVG silhouettes on a white comparison stage with dual Metric & Imperial scale markings and a dashed target height guide.
  - Contextual character/field naming (e.g., `Alice's Height`, `Bob's Penis Length`) and automatic shape inference based on profile field and character gender.
  - 24 smooth anti-aliased SVG silhouettes spanning target shapes (Human Male/Female, Cylinder, Box/Pillar, Sphere) and reference objects (soda cans & bottles, smartphone, cat, ruler, baseball bat, sedan, average male/female, doorway, school bus, elephant, giraffe, 2-story house, Statue of Liberty, Big Ben, Great Pyramid, Eiffel Tower, Empire State Building, Burj Khalifa).
- **Custom Visualiser Presets in Settings (`visualize_presets.rs`, `settings_modal.rs`)**:
  - Added a **Visualiser** tab in Settings to add custom presets with a name, height (`cm`, `m`, `in`, `ft`), and a **PNG or SVG** image (with live thumbnail preview, automatic transparent-border trimming for accurate height scaling, and Delete support).
  - Custom presets appear in both the comparison checklist and the **Your Measurement Shape** selector.
- **Share Visualiser to Clipboard**:
  - Added a **Share (Copy Image)** button above the comparison stage that captures and crops the white comparison chart and copies it directly to the OS clipboard (Wayland `wl-copy`, X11 `xclip`, and cross-platform `arboard`).
- **Clickable `[url=...]Visualiser: <size>[/url]` Tags**:
  - Clicking any `[url=<image>]Visualiser: <size>[/url]` (or `Visualizer: <size>`) link in profiles or messages opens the Visualiser using that measurement and linked image (`.webp`, `.png`, `.jpg`, `.gif`, or `.svg`), and offers a one-click **`+ Save as Preset`** bar right above the stage.

---

## [0.8.2] - 2026-12-19

### Added
- **Profile Guestbook Tab (`guestbook_tab.rs`, `fchat-protocol/src/api.rs`)**:
  - Added a paginated **Guestbook** tab on the Profile screen (matching Horizon's `character-guestbook.php` flow, shown for characters with guestbook enabled) with top & bottom Previous/Next/Refresh controls, clickable poster avatars & gender-colored names, `(Private)`/`(Unapproved)` badges, full standard BBCode post bodies, and accented owner reply cards.
- **Hover Preview on Collapsed Kinks**:
  - Hovering any collapsed kink (custom or stock) with a description on the Profile screen now displays a clean wrapped tooltip with its title and full description text.

### Changed
- **Expand Custom Kinks Only**:
  - The profile kinks toggle button (**Expand Custom Kinks** / **Collapse Custom Kinks**) now expands only custom kinks while leaving stock kinks collapsed unless individually clicked.
- **Profile Header & Sidebar Polish**:
  - Removed the `"Profile: "` prefix from the Profile modal header, made the character's name larger and bolder, and colored it with the character's gender color (or custom Horizon name color override).
  - Removed the duplicate character name below the sidebar avatar and enlarged the profile avatar to fill the sidebar width cleanly (`136–184px`).

### Fixed
- **Horizon-Style Custom Avatar Aspect Ratios**:
  - General UI avatars (`add_avatar_image`) now fit the entire image inside the uniform square slot (`contain`) with zero cropping or distortion.
  - Profile sidebar avatars keep the full sidebar avatar width and scale height proportionally (preserving exact aspect ratios even for tall `1:3`+ portraits without distortion).

---

## [0.8.1] - 2026-12-19

### Added
- **BBCode-Preserving Text & EIcon Selection (`bbcode_select.rs`)**:
  - Drag across formatted text, colors, links, user tags, and `[eicon]`s to highlight them together in real time.
  - Press `Ctrl+C` or right-click (**Copy Selection (BBCode)** / **Copy Full BBCode**) to copy the exact BBCode needed to reproduce the same formatting and eicons when pasted back into chat.
- **Right-Click EIcon Pinning**:
  - Right-clicking any `[eicon]` in chat, profiles, statuses, search results, or logs now offers **`📌 Pin :<name>:`** / **`📌 Unpin :<name>:`** alongside **`📋 Copy [eicon]<name>[/eicon]`**.
- **Full BBCode Log Viewer (`log_viewer_modal.rs`)**:
  - Logs now render full chat-style BBCode (avatars, gender-colored sender names, `[AD]`/`[WARN]`/`[ROLL]`/`[ACTION]` tags, date dividers, eicons, links, spoilers, collapse cards, BBCode selection/copy, and eicon pinning) with viewport-prioritized media loading.

### Changed
- **Noticeable BBCode Dropdown (`[collapse]`) Cards**:
  - `[collapse=Title]` blocks now render as distinct full-width rounded cards with a shaded clickable header strip, accent `▸`/`▾` chevron, accent border when open, hairline divider, and padded interior body.

### Fixed
- **Eliminated 1-Frame Scroll Jumps on Ad Channels**:
  - `ScrollAnchorTracker` now uses same-frame `ctx.request_discard` compensation so height shifts above the viewport never flash a jumped frame before snapping back.
  - Reserved fixed `40×40` loading placeholders for `[icon]` tags and `36×36` / `32×32` placeholders for message sender avatars so loading images never cause line reflow or height jumps.

---

## [0.8.0] - 2026-12-19

### Added
- **Import, Export & Automated Backups Center (`backup_modal.rs`, `fchat-storage/src/backup.rs`)**:
  - Dedicated Settings-style sidebar modal (**Import**, **Export**, **Automated Backups**) accessible from the top bar **Backups** button and **Settings → Logging & Idle**.
  - **100% two-way Horizon v2 compatibility**: exported and automated `.zip` archives include Horizon's exact `manifest.json` (`app: "horizon"`, `includes`, `expectedFiles`), root `settings`, per-character `settings/*` files, and binary `logs/<key>` + `.idx` alongside lossless F-Chat RS native settings.
  - **Automated Backup Scheduler**: configurable backup frequency (`Off`, `Every 6 hours`, `Daily`, `Every 3 days`, `Weekly`, `Monthly`), custom backup folder, automatic retention pruning (`1–50` backups), immediate **Back Up Now** trigger, and one-click **Inspect & Restore** from the recent backups list.
- **Multi-Language Spellcheck Dictionaries (`spellcheck.rs`, `settings_modal.rs`)**:
  - Added a **Spellcheck Languages** section under **Settings → Chat & BBCode** with a direct link to LibreOffice's Hunspell dictionaries, a **+ Add Dictionary (.dic / .aff)...** file picker (auto-pairs sibling `.dic`/`.aff`, supports UTF-8 & Latin-1, and copies into the app's `dictionaries/` folder), and per-language enable/disable toggles alongside built-in **English (US)**.
- **Date Dividers & Non-Today Timestamps (`chat_overlays.rs`)**:
  - Groups (channels) and DMs now render centered date divider pills (`Today`, `Yesterday`, or full calendar date) whenever messages cross a date boundary, and consecutive messages no longer fuse across midnight.
  - Messages from earlier dates automatically include the date in their timestamp across both Modern and Classic layouts.

### Changed
- **Newest-Visible-First Media Fetch Prioritization (`media.rs`)**:
  - `ImageCache` now queues uncached avatars, eicons, and embeds with viewport-aware priorities so the newest visible messages in ad-heavy channels load first, moving upward through the viewport before fetching off-screen history.
- **Redesigned Login Screen (`login_view.rs`)**:
  - Extracted the login screen into a clean, centered elevated card matching the rest of the app and removed the redundant Offline Logs and Backups buttons (already available in the top bar).
- **Profile Screen Button Layout**:
  - Moved the **Refresh (`↻`)** button beside the `◀` / `▶` navigation arrows, moved **Open on Browser** next to the top-right `✕` close button, and placed **Bookmark** + **Friend** on the opposite end of the `Overview` / `Info` / `Images` tab bar.
- **Top Bar**: Renamed the top bar **Import Backup** button to **Backups**.

### Fixed
- **Spellcheck Word-Completion Timing**:
  - Misspelled words are no longer underlined red while you are still typing or editing them; they are flagged immediately once finished with a space, punctuation, newline, or after moving the cursor away.
- **Modal Right & Bottom Edge Clipping**:
  - Fixed `show_centered_modal` and the Profile modal so borders, drop shadows, and interior content never clip on the right or bottom edges.
- **Ad-Channel Scroll Stability**:
  - Locked inner feed width (`ScrollBarVisibility::AlwaysVisible`) and added pixel-locked `ScrollAnchorTracker` anchoring so loading eicons and long BBCode ads no longer cause scroll position jank.
- **Character Select & Top Tab Clickability**:
  - Extracted `char_select.rs` so each character card is one full-area clickable button with `.selectable(false)` and `StrokeKind::Inside` borders (eliminating the 1–2px hover shift).
  - Made the entire top character tab (including avatar and padding) clickable to switch tabs while keeping the `×` close button layered cleanly on top in hit-testing.

---

## [0.7.0] - 2026-12-18

### Added
- **Pure-Rust Spellchecking & Classic Right-Click Text Menus (`spellcheck.rs`)**:
  - Bundled the LibreOffice `en_US` Hunspell dictionary powered by `spellbook` (zero C dependencies, background-loaded at startup).
  - Highlights misspelled words in red directly inside chat and status editors while automatically skipping BBCode tags, `[eicon]`/`[icon]`/`[user]`/`[url]`/`[noparse]` bodies, URLs, `/commands`, and acronyms.
  - Right-clicking any text input opens a classic **Cut / Copy / Paste / Select All** menu with up to 6 ranked spelling suggestions and **`+ Add to dictionary`** (persisted in `general_settings.json`); right-clicking chat/profile text offers **Copy**.
  - Added an **Enable spellcheck & red underlines in text inputs** toggle in **Settings → Chat & BBCode**.
- **GitHub Releases Update Checker & Changelog Modal (`updater.rs`)**:
  - Automatically checks GitHub Releases at startup (and on demand via **Settings → Appearance → Check for Updates Now**), sends an OS notification when a new release is available, displays a green **`⬆ Update vX.Y.Z`** pill in the top bar, and opens a formatted in-app **Changelog** modal with **Open Release Page**, **Remind Me Later**, and **Skip This Version**.
- **In-Memory PM Status / Sign-In / Sign-Out Events**:
  - Shows partner sign-ins, sign-outs, and status changes directly inside open DM conversations without ever saving them to disk logs (matching Horizon).
  - Configurable globally in **Settings → Chat & BBCode** and overridable per DM in **Conversation Settings** (`Default` / `Always` / `Never`).

### Changed
- **Wider Settings Modal with Left Category Sidebar (`settings_modal.rs`)**:
  - Redesigned the Settings dialog to be wider (`780–960 × 520–660`) with a dedicated left navigation sidebar (`Appearance`, `Chat & BBCode`, `Notifications & Pings`, `Logging & Idle`, `Image Uploader`) so categories never clip.
- **Character Search UX Improvements**:
  - Opening a Profile (or User Menu) from Character Search keeps **Character Search** open behind it and returns you straight to your search results when closed; starting a DM opens the conversation and closes search cleanly.
  - Removed the redundant top-left hover preview card from the big **Looking for RP** search result cards (kept on compact **Other Statuses** rows).

### Fixed
- **Real F-List Notifications & Notes Counts (`site_session.rs`)**:
  - Syncs true site-wide unread Notifications (`NavigationMessages`) and Notes (`NavigationNotecount`) counts via F-List web session login on connect and every 15 minutes (matching Horizon's `NoteChecker`), with right-click **`↻ Refresh F-List counts`** on the sidebar badges.
- **Unrenderable BBCode Tag Hiding**:
  - Unaccepted/unrenderable BBCode tags such as `[color=#D6E4EF]Hello[/color]` now hide their tag wrappers and render their inner text cleanly instead of leaking raw markup.

---

## [0.6.0] - 2026-12-17

### Added
- **Horizon-Style Multi-Character Friend Management**:
  - Profile button now displays **`+ Friend`** when not friends on any character and a green **`Friend`** button when already friends on at least one of your characters.
  - Clicking opens a dedicated Friend Management modal (`friend_modal.rs`) showing all of your characters who are friends with the user (with avatars, dates, and **Remove**), outgoing pending friend requests (with **Cancel**), incoming friend requests (with **Accept** / **Ignore**), and a character dropdown to send friend requests from additional characters on your account.
- **Modernized Status Switcher (`status_modal.rs`)**:
  - Larger centered layout with rounded status pills (`Online`, `Looking`, `Busy`, `Away`, `DND`), full chat-style BBCode formatting icon toolbar & shortcuts (`Ctrl+B/I/U/S/L/R/O/K/N`, `Ctrl+D` color autocomplete, `Ctrl+V` URL wrapping, `Ctrl+Enter` to submit), non-clickable `bytes / 255` counter overlay, and live BBCode preview.
  - Previous and pinned statuses now render full BBCode in clickable cards with per-entry pin and remove controls.
- **Floating Scroll-to-Bottom Button & Auto-Focus**:
  - Added a fading circular `↓` button in the bottom-right corner of the chat feed whenever scrolled up away from the newest message (`chat_overlays.rs`).
  - Switching into or returning to any DM or group channel now automatically snaps to the most recent message and focuses the chat input box so you can type immediately.

### Changed
- **Deeper Conversation Backlog**: Increased the binary log backlog loaded when opening a DM or joining a channel from **20 → 100** messages.
- **Modular UI Refactoring**: Extracted `hover_card.rs`, `chat_overlays.rs`, `status_modal.rs`, `user_list.rs`, and `friend_modal.rs` out of `app.rs` and `modals.rs`.

### Fixed
- **All Friends Tab Separation**: Separated the Console **All Friends** tab into distinct **CHARACTER FRIENDS**, **OTHER FRIENDS**, and **BOOKMARKS** sections (sorted online-first) instead of mixing bookmarks and friends into `"ALL OTHERS"`.
- **Top-Left Character Hover Card Blinking**: Kept the hover card fixed at the top-left (no more jumping to the right on tall images) and added geometric hover-through fallback (`check_character_hover`) so covering a hovered name never causes the card to blink or lose hover.

---

## [0.5.0] - 2026-12-15

### Added
- **Click-to-Expand Media Lightbox & Right-Click Copy Link**:
  - Left-clicking a DM inline media embed or profile `[img]` inline image now opens an in-app fullscreen darkened **Media Lightbox** with `Fit / 100% / 150% / 200%` zoom, `Copy Link`, `Browser`, and `Close` (`Esc` or click-outside).
  - Right-clicking any `[url]` link, DM embed, profile `[img]`, or profile gallery image (cards, FullView, and lightbox) opens a context menu with **Copy Link** / **Copy Image Link**, **View Full Size** / **View in Lightbox**, and **Open in Browser**.
- **Persistent Drag-and-Drop Sidebar Reordering**:
  - Hold and drag any Private Message card or Channel row (ungrouped or inside a channel group) to reorder with a floating drag ghost pill and accent insertion indicator; disabled drag-to-scroll on the sidebar list so dragging reorders cleanly while mouse wheel and scrollbar scroll normally.
  - Persists custom PM and channel order in `CharacterSettings` (`private_order` / `channel_order`) so conversations snap into your preferred order across restarts and async channel joins.
- **Avatars for All Character Search Results**:
  - **Looking for RP** results keep their larger **56×56** cards with status text, while **Other Statuses** rows now also display compact **28×28** rounded profile pics with corner status dots.

### Changed
- **Modernized Buttons & Hover Animations**:
  - Upgraded buttons and toolbar icon buttons across the app with rounded 7px corners, subtle drop shadows, and smooth hover/press animations.
- **Streamlined Auto-Expanding Chat Input**:
  - Removed the redundant **Send** button (Enter sends, Shift+Enter inserts a newline).
  - Moved the byte/character limit counter into a non-clickable overlay in the bottom-right corner of the input box.
  - Chat input now automatically grows vertically as you type longer posts, up to 3× its base height.
- **Floating Animated Typing Indicator**:
  - DM typing status now renders as a floating frosted pill overlay above the conversation with animated dots instead of pushing the chat input bar down.
- **Modular UI Refactoring**:
  - Extracted media/embed/gallery/lightbox UI into `media_ui.rs`, sidebar conversation cards & drag-and-drop into `sidebar_list.rs`, and the Character Search modal into `search_modal.rs`.

### Fixed
- **Startup Crash (Frame 0 Font Binding)**: Registered the custom `bold` font family and initial theme in `HorizonApp::new` before the first frame renders.
- **Character Search Filter Bar Clipping**: Reserved scrollbar width and switched filter rows to right-to-left button placement so the **Show all** / **Hide** button on Genders, Orientations, Languages, and other categories never clips outside the modal.
- **EIcon Line Vertical Alignment**: Set row `interact_size.y` before entering `horizontal_wrapped` so text before and after `[eicon]` tags centers identically on the same line.
- **Top Bar Character Tab Alignment**: Aligned character tab cards cleanly across the top bar.

---

## [0.4.0] - 2026-12-14

### Added
- **Pinned EIcons (`EIcon Picker`)**:
  - Split the EIcon Picker into two tabs: **Pinned** (opens first, with an optional filter box) and **Search**.
  - Left-click any eicon to insert `[eicon]<name>[/eicon]`; right-click any eicon in either tab to pin/unpin (or pin by exact name from the top bar). Pinned eicons persist automatically in `general_settings.json`.
- **Horizon Custom Name Colors**:
  - Parses `[color=<color>]Horizon Color[/color]` from character profile descriptions for all 12 Horizon colors (`red`, `orange`, `yellow`, `green`, `cyan`, `purple`, `blue`, `pink`, `black`, `brown`, `white`, `gray`) with dark & light theme palettes.
  - Persists discovered overrides in `name_color_overrides.json`, applies them everywhere character names are rendered, and adds a **Show Horizon custom name colors** toggle in **Settings → Appearance**.

### Fixed
- **Profile Age Infotag**: Only map numeric infotag values through `listitems` when `kind == "list"`, fixing numeric text fields like **Age** from displaying Build/Body Type strings.
- **PM Unread Highlight**: Automatically clear the active conversation's unread highlight when the window & tab are focused or when switching away to another conversation, preventing PMs from turning orange after you reply and switch tabs.

---

## [0.3.0] - 2026-12-14

### Added
- **Horizon-Style Profile Viewer**:
  - Added a dedicated left character sidebar showing a 104×104 avatar (with Horizon Portrait support & live status dot), character name & custom title, action buttons (`PM`, `Reload`, `F-List`, `Bookmark`, `Add/Remove Friend`) directly below the avatar, Quick Info (Age, Gender, Orientation, Dom/Sub Role, Position, Species, Furry Preference, Language, Created, Last Updated, Last Online, Views, Timezone), inline Memo editor, and clickable **Character List (Alts)** with avatars.
  - Reorganized the **Info** tab into multi-column category cards grouped by F-List's `infotag_groups` (*General details*, *RPing preferences*, *Sexual details*, *Contact details*, etc.).
- **Modernized Character Search**:
  - Single-column filterable category list (**Kinks** max 5, **Genders**, **Orientations**, **Languages**, **Furry Preferences**, **Roles**, **Positions**) with all options hidden until searched (plus a **Show all** toggle), removable active filter chips, and persistent **Search History**.
  - Results styled like the Friends list: **Looking for RP** characters display larger elevated cards with 56×56 profile pics and full BBCode status text, while all other statuses render as compact single-line rows, with live name/status filtering and a **Looking only** toggle.
- **Cross-Platform Symbol Font Coverage**:
  - Bundled `NotoSansSymbols-Regular.ttf` and `NotoSansSymbols2-Regular.ttf` plus Windows (`seguisym.ttf`, `segoeui.ttf`, `seguiemj.ttf`, `arial.ttf`) and macOS system fallbacks so status circles, typing indicator (`✎`), gender markers, and UI symbols render cleanly on Windows with zero missing-glyph squares.

### Changed
- **Uploaded Image BBCode Format**: Uploaded images now insert `[url=<link>]Image[/url]` instead of repeating the URL as the link text, preventing F-List from appending `[domain.com]` and breaking the tag.
- **DM Inline Embed Privacy**: Inline image/video embeds in DMs now only load automatically for friends and bookmarks; links from other users fall back to hover-to-preview.
- **Mouse Hover & Cursor Feedback**: Enabled pointing-hand cursor across all clickable widgets, widened and highlighted resizable sidebar dividers on hover/drag, and added distinct hover vs. selected states on Character Select cards.

### Fixed
- **Ad-Heavy Channel Avatar Blinking**: Switched `ImageCache` LRU eviction from per-lookup ticks to per-frame tracking, raised `MAX_RAM_TEXTURES` to 2400, and protected all textures rendered in the last 2 frames from eviction so avatars and eicons never thrash or blink.
- **X11 / XWayland Dead-Key Input**: Translated orphan `ImeEvent::Commit` events into normal `Event::Text` so `'`, `"`, `~`, `^`, and accented characters type reliably at any cursor position in `egui` `TextEdit`.
- **Hover Preview Card Blinking**: Made the top-left Character Hover Preview Card pointer-transparent (`Sense::empty()`) and added smart corner dodging (shifts to top-right when the cursor is in the top-left zone) so it never blocks or flickers over hovered elements.
- **Character Search Mapping Keys**: Fixed Roles (`subdom`) and Languages (`languagepreference`) mapping list lookups and wired Positions (`position`) into `FKS` requests.

---

## [0.2.0] - 2026-12-14

### Added
- **Image Uploader (Drag-and-Drop, `Ctrl+V` Paste & Toolbar Button)**:
  - Drag and drop images onto any DM or channel (with a drop overlay) or paste clipboard images directly into the chat input (`wl-paste` on Wayland + `arboard` on X11/Windows/macOS).
  - Live chunked upload progress bar above the chat input with automatic BBCode link insertion.
  - Built-in **Catbox** (`catbox.moe`) and **ImgChest** (`api.imgchest.com`) providers, plus **ShareX Custom Uploader (`.sxcu`)** support (file import, JSON paste, `$json:...$` / `{json:...}` / `$response$` URL extraction).
  - Optional smart image optimization before upload (Lanczos3 resize, opaque PNG/BMP → JPEG conversion, preserving alpha PNGs and animated GIFs).
  - New **Settings → Image Uploader** tab with provider selection, credential fields, `.sxcu` management, and a live **Test** button.
- **Top-Left Character Hover Preview Card**:
  - Hovering over any character's name or avatar displays a foreground card showing their 76×76 profile pic (including Horizon Portraits), bold gender-colored name, status, gender, Friend/Bookmark/Chat Op badges, memo, and full BBCode status text.
- **True Bold Font Rendering**:
  - Bundled `NotoSans-Bold.ttf` with a dedicated `bold` font family (and automatic bold-sibling lookup for custom UI fonts) so bold character names and `[b]` BBCode render with real bold weight.

### Changed
- **Console Character Names**: Removed underlining from `[user]` character names on the Console tab and rendered them in bold instead.

### Fixed
- **Notification Sound Playback**: Converted `attention.wav` from a misnamed MP3 into a standard 16-bit 44.1 kHz PCM WAV so the **Test** button and chat/DM notification sounds play reliably, added audio error warning logs, and added a unit test verifying all 8 bundled sounds decode cleanly.
- **Linux Wayland Drag-and-Drop**: Enabled explicit viewport drag-and-drop and preferred XWayland (`with_x11()`) on Linux when `DISPLAY` is available so file drag-and-drop works seamlessly on Wayland desktops (can be overridden with `FCHAT_FORCE_WAYLAND=1`).

---

## [0.1.0] - 2026-12-14

### Added
- Initial release of **F-Chat RS** — a native Rust desktop F-Chat client built with `egui`/`eframe`, `tokio`, and `reqwest`.
- Full F-Chat WebSocket protocol & F-List API integration, multi-character tabs, automatic EIcon index sync, and Horizon-compatible binary log storage & `.zip` backup import.
- Modern & Classic chat layouts with fused message cards, full BBCode parser/renderer, Horizon / Rising custom portraits (images, GIFs, and videos), inline DM media embeds, and hover media previews.
- Full-screen unmovable Profile modal with 4-column expandable Kink cards, 3-mode gallery with lightbox, memo editor, and Add/Remove Friend support.
- Bundled Roboto Regular + Noto Emoji + broad Unicode script fallbacks, 5 color themes, Lucide-style vector icons, and Linux desktop installer (`install.sh`).
- GitHub Actions CI (`ci.yml`) and automated release builds (`release.yml`) for **Linux x86_64 AppImage** and **Windows x86_64 ZIP**.
