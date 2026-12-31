# 0014 Use integrated window controls on Windows, macOS and X11/XWayland

**Status** Accepted

## Context

Drawing our own window controls means client-side chrome. Linux Wayland compositors may require server-side decorations, so the system and Feather could both draw title bars. Windows custom frames have conventions such as the system title-bar menu and the Windows 11 Snap Layouts flyout. macOS has native traffic lights that users expect to stay in place.

## Decision

Offer the integrated title bar as an Appearance setting on Windows, macOS and Linux sessions that use X11/XWayland. It defaults to on. The setting is stored cross-platform but hidden when the running session does not support it. Native Wayland keeps its decorations. Windows and Linux hide the native frame and draw Feather's controls; macOS keeps the native traffic lights and extends the content under a transparent title bar. The Windows setup window keeps its native frame because it has no Feather title bar. The integrated bar uses egui viewport commands for drag, maximize, minimize, close and edge resizing and retains the existing quit confirmation.

## Consequences

Windows, macOS and Linux X11/XWayland users get the integrated bar by default and can switch back to the system frame in Appearance settings. Native Wayland keeps the system title bar. The custom Windows bar does not yet include the Snap Layouts flyout or the system title-bar context menu. macOS uses its native traffic lights rather than the same drawn controls.
