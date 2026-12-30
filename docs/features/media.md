# Media embeds and video playback

[Developer index](../INDEX.md) · [Cache policy](../architecture/caching.md#media) · [Performance checks](../architecture/performance.md#media-work-in-flight) · [Android image previews and uploads](../platforms/android.md#chat-images)

## Images and layout

[Chat embeds](../../crates/feather-ui/src/media_ui/embeds.rs) request media through [ImageCache](../../crates/feather-ui/src/media.rs). [External resolution](../../crates/feather-ui/src/media/external.rs) handles supported host pages, checks the response type and URL path, and enforces the automatic download limit using both declared length and received bytes. [Image decoding](../../crates/feather-ui/src/media/decode.rs) runs in a bounded blocking job. The UI polls completed work and uploads textures.

[Dimensions](../../crates/feather-ui/src/media/dimensions.rs) persist independently of texture residency. Chat and profile inline images can reserve a box while the texture reloads. For a scroll jump, compare a URL with known dimensions against a first-time URL and check [chat anchoring](chat.md#trace-a-row). For a missing custom avatar, check [remembered appearance](../architecture/caching.md#profiles-and-appearance) before clearing textures.

## Which video path is active?

| Path | Selection and behavior |
| --- | --- |
| [Looping preview](../../crates/feather-ui/src/media/video.rs) | An automatic video download up to 25 MiB can produce up to six seconds at 10 fps and at most 420 px wide. The compressed original stays available for playback. |
| [Inline player](../../crates/feather-ui/src/media/player/mod.rs) | A visible embed with a cached original strictly below 10 MiB can use the single player when available. Other embeds can continue displaying previews. |
| [Lightbox](../../crates/feather-ui/src/media_ui/lightbox.rs) | Opening a video requests full playback with [controls](../../crates/feather-ui/src/media/player/controls.rs). It can reuse the cached original or download a video flagged as too large for automatic preview after explicit user action. [Playback downloads](../../crates/feather-ui/src/media/player/decode.rs) are capped at 1 GiB. |

The player writes the original to a seekable temporary file. FFmpeg can then read metadata at the end of the file and seek during playback. Check the [player lifecycle](../../crates/feather-ui/src/media/player/mod.rs) when playback continues off-screen. The settled UI pass releases an invisible inline player or a closed full player.

## Troubleshooting FFmpeg

- **Windows regular edition** — Look for `feather-ffmpeg.exe` beside the executable. Otherwise Feather tries `ffmpeg` on PATH.
- **Windows portable edition** — Check the [embedded helper](../../crates/feather-ui/src/portable/) and its extraction.
- **Other platforms** — The process launches `ffmpeg` from PATH. Check the environment inherited by a desktop launch.
- **Missing executable** — The [preview warning](../../crates/feather-ui/src/media_ui/preview_warning.rs) offers installation help and the releases link. Only executable launch failures classified as missing should trigger it. Check network, temporary file and decoder errors separately.

## Regression checks

Use [player tests](../../crates/feather-ui/src/media/player/tests.rs) for paused seeking, frames past the preview and closing playback. For manual checks, use a clip longer than six seconds and repeat below and at the inline size boundary. Confirm lightbox controls work without closing the viewer and that scrolling away releases inline playback.
