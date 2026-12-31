# F-List Profile Metadata editor

[Developer index](../INDEX.md) · [BBCode fallback rule](../compatibility/horizon.md#bbcode-fallback-rule) · [Profiles](profiles.md) · [Visualiser](visualiser.md)

## What the wizard changes

Open **Tools → Profile Metadata** to edit the active character or start an offline draft. Escape closes the gallery first, then the editor. Closing the editor returns you to the main window.

The [wizard](../../crates/feather-ui/src/settings/fpm_tab.rs) generates BBCode for a character description. The user publishes it on F-List. Feather can copy the code and open the editor, but copying alone leaves the remote profile unchanged.

| Step | Implementation detail |
| --- | --- |
| Chat profile | The custom portrait affects compatible clients. The original F-List avatar remains unchanged. Timezone detection supplies a default when the field is empty. |
| Visualiser images | Use the full standing figure for height, a vertical front image and a horizontal side image. See [field help](../../crates/feather-ui/src/settings/fpm_tab/fields.rs) and [examples](../../crates/feather-ui/src/settings/fpm_tab/examples.rs). |
| Size & colors | Keep measurement and color parsing consistent with the [profile inputs](../../crates/feather-ui/src/profile/measurements.rs) consumed by the visualiser. |
| Review & copy | [Review](../../crates/feather-ui/src/settings/fpm_tab/review.rs) requires a nonzero numeric character ID for `character_edit.php?id=<id>`. Replace only existing metadata tags, save on the site and refresh the profile. |

The [gallery picker](../../crates/feather-ui/src/settings/fpm_tab/gallery.rs) fills the selected image field with a full image URL. Verify the chat portrait and all three visualiser slots separately.

## Draft and protocol rules

The [DM composer](../../crates/feather-ui/src/app/chat_view/composer.rs) uses the recipient's existing profile fetch to offer [Feather formatting](bbcode.md#shaky-text). Only accepted FPM keys starting with `feather` count. Shared fields such as `avatar`, `namecolor` and `timezone` alone give no indication of Feather use. Even a valid extension is only a hint about the recipient's current client.

The editor tracks owner, source, draft and a description hash. A changed owner resets editor state. Refreshing an unchanged source preserves work. If both the remote fields and the user's draft changed independently, the wizard records a conflict.

The [protocol implementation](../../crates/fchat-protocol/src/fpm.rs) parses and generates `[i=fpm1://<payload>][/i]`. It limits an individual payload to 2,048 Unicode code points, a URL to 500 and a scan to 16 candidate records. Check host validation and parser diagnostics before changing image rendering.

[Wizard tests](../../crates/feather-ui/src/settings/fpm_tab/tests.rs) cover timezone defaults, switching characters, gallery links, round trips and the numeric editor URL.

For planned 3D model customization parameters (bones and blendshapes) in profile metadata, see the [Visualiser 3D customization proposal](../ROADMAP.md#future-feature--visualiser-3d-bones-blendshapes-and-profile-metadata-customization).
