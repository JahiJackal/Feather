# Theme editor and JSON files

[Developer index](../INDEX.md) · [Settings](settings.md) · [Notifications](notifications.md)

## How a theme reaches a widget

[ThemePalette](../../crates/feather-ui/src/theme.rs) resolves the selected built-in base and custom field overrides. The [frame loop](../../crates/feather-ui/src/app/frame.rs) applies changed palettes, font sizes and [UI density](../../crates/feather-ui/src/theme/density.rs) (**Basic** or **Compact**) to egui. For a color that stays unchanged, check whether the widget reads the resolved palette or uses a fixed color.

The [settings UI](../../crates/feather-ui/src/settings/) uses `theme.rs` for editing. The first change to a built-in creates a custom copy. The library belongs to general settings and is shared across characters. A slider can change on every repaint. Saving waits for the color drag to end.

## File contract

[Theme storage](../../crates/fchat-storage/src/settings/) manages selection, names and copies in `themes.rs`. Under `feather-ui/src/theme/`, `custom.rs` defines the editable fields and file conversion. [File actions](../../crates/feather-ui/src/app/events/) live in `themes.rs`.

- Version 1 uses `version`, `name`, `base` and `colors`. Export writes the full palette. An imported partial palette inherits missing fields from its base.
- File input is limited to 64 KiB. A trimmed name must contain 1–80 characters without control characters. Reject empty color maps, unsupported versions and unknown keys.
- A field accepts six or eight hexadecimal digits with an optional leading `#`. Eight digits encode RGBA. Fields that require opacity reject alpha below 255.

When adding a palette field, update built-in presets and the editable field registry together. Keep exported keys stable so existing files remain readable.

## Regression checks

Use `settings/theme/tests.rs` to round-trip every preset, including translucent backgrounds. Check an invalid file and a canceled dialog leave the active theme intact. Import a duplicate name and verify the previous theme survives. Compare direct message and channel highlights in the same palette.
