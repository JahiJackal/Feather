# Android 0.28+ · Profile Metadata Wizard

[Tools overview](0.28-tools.md) · [Shared checks](delivery.md) · [Desktop wizard](../../features/profile-metadata.md) · [Visualiser](visualiser.md)

**Proposed outcome — rank 19.** Aster can load their current metadata, change a portrait and a named height, inspect the generated record, copy it into the F-List editor and verify the saved profile. An offline user can prepare and copy a record manually.

**[Ask the maintainer](delivery.md#when-to-ask-the-maintainer)** When preparing a blank metadata draft, should timezone sharing start off or follow the desktop suggestion automatically? Recommend starting off and showing a device suggestion only when enabled. Preserve an existing profile's explicit setting.

[Android 0.24](0.24-social.md#profile-sections-and-appearance) covers reading profiles and displaying supported fields. This work adds authoring. The mobile wizard generates BBCode. Only the user publishes changes on F-List.

## 1. Set up the correct working copy

Open **Tools → Profile Metadata** with a persistent heading showing the connected owner or **Offline draft**. Resolve the active user's own profile through [mobile profile state](../../../crates/feather-android/src/live/profile/state.rs). A previously viewed third-party profile cannot supply the editor owner. A failed load offers Retry and manual entry. Keep gallery and browser handoff unavailable when their prerequisites are missing.

Use the [desktop wizard](../../../crates/feather-ui/src/settings/fpm_tab.rs) as the reference for ownership and refresh. Keep the owner, description fingerprint, parsed source values, editable draft, selected step, gallery destination and most recently copied content together. Reuse the existing [protocol parser and generator](../../../crates/fchat-protocol/src/fpm.rs) for every validation pass. Keep only the current working copy in memory. Explain that an uncopied draft can be lost on process exit.

| Event | Expected behavior |
| --- | --- |
| First valid profile arrives | Populate untouched fields from accepted metadata. If the user already started typing, preserve the draft and offer a review before replacing it |
| Refresh changes only surrounding prose | Update the description fingerprint. Preserve the user's edits |
| Server fields change while the draft still matches the original | Load the new source and update the review |
| Remote and local values both change independently | Show which fields differ. Offer **Keep my draft** and **Load profile values** explicitly |
| Remote values match the draft | Clear the conflict. Display any remaining parser diagnostics separately |
| Character change, logout or transition from offline to connected | Warn about dirty work before a voluntary exit. Reset owner-specific state and ignore late profile and gallery callbacks |

Preserve the working copy across ordinary rotation, keyboard changes and a round trip to the browser while the activity remains alive. Back dismisses the keyboard or gallery first. Leaving the wizard returns to the invoking screen.

## 2. Build four reachable steps

Show the step number, owner, previous and next actions and a scrollable body. Keep validation next to the relevant field. Review should link back to the failing step. Use distinct [native field identities](../../../crates/feather-android/src/input.rs) for image slots and individual size rows so a delayed paste cannot affect a different row.

1. **Chat profile.** Offer an optional portrait URL, supported name color and timezone. Explain that a compatible chat portrait leaves the site's original avatar unchanged. For a new blank draft, leave timezone sharing off. When enabled, suggest a validated device timezone only if the field is empty. Allow a manual IANA name and preserve it when toggling the option.
2. **Visualiser images.** Provide separate inputs for standing height, vertical front and horizontal side artwork. Use the [desktop field guidance](../../../crates/feather-ui/src/settings/fpm_tab/fields.rs). The [gallery picker](../../../crates/feather-ui/src/settings/fpm_tab/gallery.rs) should display the active slot, allow album selection and use the full image URL. Cancel leaves every field intact. A missing image or failed preview leaves the text editable.
3. **Size and colors.** Support adding, editing, removing and reordering named heights. Label the first valid row as the default size. Show the parsed length alongside the entered unit. Use the shared validator for nonempty names up to 48 characters, forbidden separators and height ranges. Include foot length, volume and optional skin and nail colors. Distinguish a disabled color override from an explicit default-colored swatch.
4. **Review and copy.** Summarize included fields, show the generated text read-only and parse it back into accepted and skipped values. Include a separate inspection area for pasted metadata that cannot mutate the working draft. Show the current profile's record count and rejected fields before suggesting a replacement.

## 3. Validate the exact output

Use the protocol's own HTTPS host checks, reserved-character escaping and canonicalization. Apply the [500 Unicode code point URL limit](../../../crates/fchat-protocol/src/fpm.rs) to the decoded value without the scheme, before canonical HTTPS conversion. Count the host and path, excluding the restored scheme. Check the full encoded payload against its 2,048 code point limit after serialization. The parser examines at most 16 candidate records. Surface ambiguous or skipped records, including unknown fields that regenerating a record would omit. Avoid destructive automatic replacement. Reject an empty field set, invalid measurements or overflow while preserving the draft. Never truncate an encoded record.

Check that [profile measurements](../../../crates/feather-ui/src/profile/measurements.rs) and the mobile Visualiser resolve the same default height, units and color values. Follow the [BBCode fallback rule](../../compatibility/horizon.md#bbcode-fallback-rule). Metadata must add no visible characters or whitespace. The source remains readable to anyone with access to the description. Warn that included URLs and timezone can disclose personal details. Never include credentials, local document paths or unrelated saved characters.

## 4. Hand off to the browser and verify

Follow [desktop review behavior](../../../crates/feather-ui/src/settings/fpm_tab/review.rs). Offer **Copy BBCode** and, for a valid nonzero owner ID, **Copy and open editor**. Use the [Android bridge](../../../crates/feather-android/src/android/bridge.rs) for the clipboard and browser. Construct the F-List edit URL from the numeric owner ID only. Distinguish copy failure from a browser launch failure. An edit after copying invalidates the copied indicator.

The current [native implementation](../../../crates/feather-android/ConnectionService.java) posts clipboard work asynchronously and reports no result. Wait for a successful copy acknowledgement tied to this owner, record revision and operation before opening the browser. If the clipboard fails, do not launch the editor. If launch alone fails, retain the confirmed copy and offer a browser-only retry while the owner and revision are unchanged.

Ask the user to replace only the existing metadata records, keep surrounding prose, save on F-List and return to refresh. A clipboard operation cannot confirm publication. Compare the newly fetched parsed fields with the draft and show matching, missing, different or skipped values. Refresh the affected appearance and measurement caches through the 0.24 profile path.

## Acceptance cases

| ID | Exercise | Expected result |
| --- | --- | --- |
| MD-A | Open offline, type fields, fail a profile request and switch owner | Copy remains available for valid input. No stale owner, URL or gallery selection |
| MD-B | Choose an image for each of four slots. Cancel and rotate during a request | Only the requested field receives the full URL |
| MD-C | Enable timezone with and without typed input. Reorder heights and toggle colors | Manual timezone survives. Desktop resolves the same default size and color overrides |
| MD-D | Exercise exact limits and one beyond each, reserved characters, invalid host and multiple records | Parser diagnostics explain each rejection. Valid output round-trips without truncation |
| MD-E | Refresh changed prose, conflicting fields and a matching published record | Correct refresh path, no lost edits and no false publication status |
| MD-F | Use a zero ID, unavailable browser and synthetic description with punctuation around the record | Safe copy-only fallback, correct destination when valid and no visible metadata in Horizon |
| MD-G | Validate 500 and 501 decoded code points with a scheme and with escaped characters | Only the decoded schemeless length governs the field limit. Check the encoded record separately |
| MD-H | Delay a clipboard operation, edit the draft, switch owner and simulate separate copy and browser failures | No launch on stale or failed copy. Only a matching successful copy permits browser handoff |

**Exit evidence.** Reuse [wizard fixtures](../../../crates/feather-ui/src/settings/fpm_tab/tests.rs) and protocol tests. Verify native clipboard and browser transitions on a phone with synthetic data. Record a cross-client rendering check without publishing a real profile.
