# Known issues

[Developer index](INDEX.md) · [Technical debt](TECHNICAL_DEBT.md) · [Roadmap](ROADMAP.md)

The cases below follow from the current source. They describe specific failure conditions. No production data loss or failed public release was reported.

## Oversized log records

**High priority · Storage boundary.** [Both binary writers](../crates/fchat-storage/src/logs.rs) limit individual byte strings but cast the combined body size to a 16-bit trailer. With a one-byte sender and 65,527 ASCII text bytes, the body occupies 65,536 bytes and its trailer becomes zero. Backward history reads rely on that trailer. This is a writer-level boundary case. Normal chat limits can prevent it from occurring through the composer.

Verify with synthetic records in a temporary directory only. For a one-byte sender, 65,526 text bytes must round-trip and the next byte must be rejected before modifying either file. See the [layout](compatibility/data-formats.md#binary-logs) and [encoder work](TECHNICAL_DEBT.md#high--share-one-binary-record-encoder).

## Mac upload can replace the checksum list

**High priority · Release tooling.** If downloading an existing checksum list fails, [the Mac script](../scripts/build-macos-release.sh) starts an empty file, adds the Mac ZIP and uploads it with `--clobber`. A transient download failure can therefore remove Linux and Windows entries.

Check the [complete asset list](development/releasing.md#verify-the-published-assets) after publication. Test a fix with a stub GitHub CLI that fails the download. Updating an existing release must stop before replacing the list if its contents cannot be retrieved.

## Draft autosave interval

**Low priority · Known limitation.** [Draft checks](../crates/fchat-core/src/session/drafts.rs) run at one-second intervals during session ticks. An abrupt process exit can lose input since the last successful save. Normal close and disconnect have explicit flush paths. See [draft recovery](features/drafts.md) for existing tests and expected behavior.

## Five character tabs can crowd the top bar

**Low priority · UI limitation.** The [top tab bar](../crates/feather-ui/src/app/tab_bar.rs) lays out every character tab, the new-tab button and the right-side controls in one horizontal row with no horizontal scrolling or label truncation. With F-Chat now allowing five simultaneous characters, five tabs with long names can overflow the bar on narrow windows, leaving tabs or controls clipped or hard to reach. **Picture Only** and **Text Only** tabs are narrower, but text-visible modes can still overflow.

To check a fix, open five characters with long names in a narrow window and confirm every tab, the new-tab button and the right-side controls stay visible and clickable. Test both UI densities and a range of window widths.
