# Releasing Feather

[Developer index](../INDEX.md) · [Release workflow](../../.github/workflows/release.yml) · [Maintainer script](../../scripts/release.sh)

## Before publication

1. Check `git status --short --branch`, the intended commit and `git remote -v`. The helper tags the current HEAD but pushes the local `main` branch. Start on the intended clean `main` commit.
2. Match the workspace version and lockfile to the numeric part of the proposed tag. For `vX.Y.Z`, move the relevant [changelog](../../CHANGELOG.md) entries under `## [X.Y.Z] - YYYY-MM-DD`. The workflow matches the second word of a level-two heading and copies until the next such heading. An empty or missing section produces a fallback link.
3. Run the [verification checks](testing.md). Inspect existing local and remote tags. The helper can commit a version bump and reuses an existing tag even if it points elsewhere.
4. For macOS, check the [Mac configuration and checkout](../platforms/macos.md) first. The helper checks SSH configuration **after** pushing to GitHub.

## Screenshots in release notes

Keep screenshots under `assets/changelog/vX.Y.Z/` with stable paths. Use a standalone Markdown image such as `![Editor preview](assets/changelog/vX.Y.Z/editor.png)` or an HTML `<img>` with quoted `src` and `alt` attributes. The [viewer](../../crates/feather-ui/src/updater/changelog.rs) accepts relative paths and pinned raw GitHub URLs from Feather's changelog directory. Use simple filenames with letters, digits, dots, underscores or hyphens. Keep previous releases and their assets in the tree so [What's new?](../features/settings.md#updates-and-release-notes) covers skipped versions.

## Publish only when intended

The following are alternative publishing commands. Replace the placeholder with the approved version. All three push `main` and the tag to `origin`.

| Command | Mac behavior |
| --- | --- |
| `bash scripts/release.sh vX.Y.Z` | Run the Mac job over SSH and wait |
| `bash scripts/release.sh vX.Y.Z --async` | Start it in the background. Check the remote log at `/tmp/feather-mac-release-vX.Y.Z.log` |
| `bash scripts/release.sh vX.Y.Z --no-mac` | Skip the Mac job |

A new `v*` tag starts GitHub Actions. Manual dispatch also accepts a tag input. Select the matching Git ref for the workflow run because checkout follows the selected ref and the input supplies the release name and tag.

## Verify the published assets

Here `<tag>` includes the leading `v`.

| Producer | Assets |
| --- | --- |
| Linux job | `Feather-<tag>-x86_64.AppImage` |
| Windows jobs | `Feather-<tag>-windows-x86_64.zip`, `Feather-<tag>-windows-x86_64-portable.exe`, `Feather-ffmpeg-source.tar` |
| GitHub publish job | Release notes and `SHA256SUMS.txt` covering those four files |
| Separate Mac job | `Feather-<tag>-macos-universal.zip` and an updated checksum file |

The Windows job checks runtime dependencies, video preview, seeking, audio decode and embedded helper execution. Check filenames against the [updater](../../crates/feather-ui/src/updater/install.rs). Download all intended assets into a fresh directory, inspect checksum coverage, then run `sha256sum -c SHA256SUMS.txt` on Linux.

## Partial releases

If SSH fails, check whether the tag already triggered Actions before retrying. An unchanged tag push may have no effect. If only macOS is missing, use the Mac procedure for the existing tag. A later Actions run can replace the checksum file with Linux and Windows entries. Verify all expected names again after the last upload.
