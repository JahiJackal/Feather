# Shared Visualization in direct messages

[Developer index](../INDEX.md) · [Visualiser](visualiser.md) · [Chat](chat.md) · [Message format](../compatibility/horizon.md#bbcode-fallback-rule)

## Start a comparison

Sharing starts off in each DM. The ruler in the [DM header](../../crates/feather-ui/src/app/chat_view/dm_header.rs) appears when the recipient has a [validated Feather profile extension](profile-metadata.md#draft-and-protocol-rules) or there is a pending or active comparison. Profile metadata is a hint. Someone using another client may see an invitation as an ordinary action.

Check both starting heights and choose whether each person can resize both characters. Feather uses cached profile measurements when available and suggests 170 cm otherwise. **Enable & invite** sends a private action. The recipient sees the proposed heights, permissions and automatic messaging warning. **Accept & enable** sends confirmation, **Decline & notify** sends an end action and **Dismiss** stays silent. A silent dismissal leaves the sender waiting until they end sharing.

## Choose the figures

The full-width stage opens with a toolbar at the top and one control card beneath each figure. Select **Character**, **Foot** or **Penis** independently on either card. Both participants can choose their own views even when they only have permission to resize themselves. Switching views keeps the character’s size multiplier and sends no action.

The [profile reader](../../crates/feather-ui/src/app/chat_view/sharing/people.rs) checks each profile again when it arrives or changes. **Use profile images** starts with the DM’s automatic media setting. You can enable it during setup or acceptance, or through the settings gear at the top left. This choice only applies to the current comparison. The [renderer](../../crates/feather-ui/src/visualiser/comparison/dm.rs) uses the profile’s standing image for Character and the front image for Penis, falling back to the side image. Foot uses a model with profile length and colours. Missing artwork falls back to a silhouette or model.

Without profile measurements, Foot length is estimated from the character’s height and body shape (15.4% for male, 14.8% for female) as their 1× baseline, and Penis defaults to 15 cm. Open the view selector again to edit a missing length. The cards show the selected view’s scaled length. Hover over the name to see full height.

## Share a reference object

Use **+** in the top toolbar to search or browse the built-in objects. Choosing one places it at its actual size beside both characters. The button becomes a grid. Open it to replace the object or choose **Remove reference object**. Either person can do this even when they can only resize their own character.

The final selection shares the five-second batch and **Undo** with height edits. The visible action describes the change. The hidden tag carries a separate revision and the built-in object ID, or null for removal. An omitted field leaves the selection alone. Each client loads its own artwork and dimensions. Both clients need support for this update format to read batches containing object changes.

## Adjust sizes

Choose a factor, distance, percentage or exact height in the [panel](../../crates/feather-ui/src/app/chat_view/sharing/). Grow and shrink multiply and divide by the selected factor. Percentage changes compound. Reset restores the agreed starting height. The circular arrow beside **End sharing** resets both figures when both people have permission.

Choose **Set height**, type in the field on the character’s card and press Enter. A bare number uses metres. [Astronomical units](visualiser.md#astronomical-sizes) work up to `93 Gly`. Both participants need a version that accepts the larger sizes. You can also enter a unit such as `180 cm`, `6 ft` or `5'10"`. Invalid entries have a red outline. Escape clears the pending input. Distance and Set height change full character height in every view.

Choose **Picture in Picture** at the top right to detach the visualiser inside Feather. On narrow stages, look for the small window icon next to Reset. Drag the title bar to move it and the edges or corners to resize it. The window disappears when you switch conversations and returns with the same position and size when you come back. **Dock** and the window’s close button both restore the original inline view. These controls only affect your own display.

In the docked view, drag the bottom edge to adjust the visualiser from 33% to 100% of its default height. The selected proportion stays local to this comparison as you resize the chat window. When space is tight, **Controls** opens the toolbar, character cards and zoom controls in a floating window. Resizing sends no messages.

Use the zoom bar at the lower right and drag the stage to pan. The corner brackets beside the slider fit both figures by resetting zoom and pan. The eye at the top left hides the stage. Reopen it with the ruler in the DM header. Zoom, pan and animation stay local. Hiding the stage or switching tabs leaves the session running.

The first change starts a fixed five-second window. **Undo** discards all pending adjustments. The preview shows the combined action. Two doubles produce “quadrupled in size.” Three additions of one metre produce “grew by 3 m.” Reversing all changes cancels the send. A full manual queue or a busy post throttle can delay dispatch. Further edits while queued update the same action.

The red **End sharing** button at the top right discards pending adjustments and queues a final action. Wait for that action to send before closing to notify the other participant and record the end in history. Disconnects and observed partner sign-outs pause sending. Choose **Resume** or **Stop locally**. If the other client has lost its session, end and invite again. There is no delivery receipt.

## Reopen a comparison

Reopening a DM restores a mutually accepted comparison if its latest acceptance, size change or reference change was at most **12 hours ago**. Ordinary messages do not extend the window. Feather restores the original and current heights, reference object, permissions and revisions. Unsent changes are discarded. Reopening and scrolling through older messages send nothing.

While the character stays signed in, Feather keeps the confirmed state in memory even with DM logging disabled. A local stop also lasts for that character session. After a restart, [recovery](../../crates/fchat-core/src/shared_visualiser/recovery.rs) requires a complete logged exchange. Feather reads back through older pages to find the invitation and acceptance, then applies changes in order. An end action prevents recovery. Older versions saved only the readable action, so those logs cannot restore a comparison.

## Implementation and checks

- [State and batching](../../crates/fchat-core/src/shared_visualiser/mod.rs) live on the private conversation. A random session ID scopes updates. Each changed character has a separate revision and an absolute height in centimetres. The owner wins equal revisions. Unsent clicks replay against new incoming heights.
- [Dispatch](../../crates/fchat-core/src/session/visualiser.rs) respects the manual queue, post throttle and full UTF-8 private message byte limit. The session remembers a five-second cooldown per DM across close and reopen. A failed local handoff or excessive length pauses sending. Composer text, typing state and recall remain independent.
- The [codec](../../crates/fchat-protocol/src/shared_visualiser/mod.rs) appends an empty italic tag with a bounded Base64URL JSON parameter to a readable `/me` action. The payload orders figures sender first. The [live DM handler](../../crates/fchat-core/src/session/incoming/messages.rs) and sender preserve accepted tags in logged private actions. Chat history, the log viewer and notifications show only the readable action. Raw messages, log files and backups can reveal shared measurements. Never include image URLs or saved libraries.
- Run `cargo test -p fchat-core visualiser`, `cargo test -p fchat-protocol shared_visualiser`, `cargo test -p feather-ui sharing::tests` and `cargo test -p feather-ui comparison::dm`. With two test characters, verify invitation consent, a combined action after five seconds, a reversed batch, a draft during delivery and switching DMs. Check the readable text in Horizon using the [fallback procedure](../compatibility/horizon.md#bbcode-fallback-rule).
