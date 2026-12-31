# F-List integration in Feather

[Developer index](../INDEX.md) · [Event flow](../architecture/event-flow.md) · [Profiles](../features/profiles.md)

This guide describes the requests Feather makes. Check [protocol constants and URL helpers](../../crates/fchat-protocol/src/lib.rs) and the current call site before changing a route.

## Choose the transport

| Operation | Entry point | Contract |
| --- | --- | --- |
| Chat, channel membership and presence | [WebSocket loop](../../crates/fchat-core/src/session/ws.rs) and [command codecs](../../crates/fchat-protocol/src/commands.rs) | `ClientCommand::encode` and `ServerCommand::decode` handle three-letter commands with optional JSON |
| Profiles, bookmarks, account friends, memos and guestbooks | [ApiClient](../../crates/fchat-protocol/src/api.rs) | Most methods use `query_api` with an account and ticket |
| Kink, infotag and search mappings | [ApiClient::get_mapping_list](../../crates/fchat-protocol/src/api/mappings.rs) | Unauthenticated GET to `/json/api/mapping-list.php`. Reject HTTP errors, API errors and incomplete mappings before updating the [shared cache](../architecture/caching.md#profiles-and-appearance). |
| Additional gallery information | `ApiClient::fetch_profile_images` | POST `character_id` to `/json/profile-images.json` |
| Site message and note counters | [Site session](../../crates/fchat-protocol/src/site_session.rs) | Separate cookie and CSRF login flow with HTML parsing |
| Eicon search index | [Eicon sync](../../crates/fchat-protocol/src/api/eicons.rs) | External index and delta feeds. Image URLs use separate helpers |

## Ticket and connection lifecycle

`get_ticket` posts to `/json/getApiTicket.php` and caches the result for 25 minutes per credential identity. Clones of the client share the cache and a two-permit semaphore for ticket requests and authenticated posts. `query_api` sends form fields to the JSON API. Check the response's `error` string even on HTTP success.

Recognized expired-ticket errors trigger one refresh and retry. The client identifies the rejected ticket so a newer cached ticket can be reused. Keep passwords, tickets, cookies, memo bodies and private messages out of diagnostics and test fixtures.

The WebSocket loop identifies the selected character with `IDN`. Application-level `PIN` gets a text `PIN` reply. WebSocket Ping frames get Pong frames. Investigate the watchdog and reconnect path separately from HTTP retries. [Session ticks](../../crates/fchat-core/src/session/tick.rs) deliver decoded events to each character.

## Profile distinctions

- `character-data.php` returns profile data. Inspect `get_character_profile`, `profile_settings`, and `parse_profile_images_json` before changing profile settings or gallery rendering. A character name, numeric profile ID and image ID serve different purposes. `settings.prevent_bookmarks` (falling back to `settings.block_bookmarks`) marks a character as unbookmarkable.
- [Public profile friends](../../crates/fchat-protocol/src/api/profile_friends.rs) require explicit visibility. `character-friends.php` serves the public grid. An empty list and an unavailable response have different meanings. `character-friend-list.php` handles account-character relationships. Use the relevant helper for each.
- Guestbook pages are zero-based. For edits in the browser, the [metadata wizard](../features/profile-metadata.md) uses the numeric character ID.
- Apply results through [UI event handlers](../../crates/feather-ui/src/app/events/). A shared profile cache entry can update after navigation. Dialog results still need the initiating tab and any target or request identifiers.

For a response-shape change, add a small synthetic fixture beside the parser. Cover missing fields and an empty collection separately. For wire changes, pair an encode or decode test with a [session test](../../crates/fchat-core/src/session/tests.rs) for the resulting state.
