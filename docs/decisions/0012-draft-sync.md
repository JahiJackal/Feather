# 0012 Preserve independent draft edits across devices

**Status** Accepted

## Context

A user can type offline on both computers, or disable local draft storage on one. Treating every missing draft as a deletion can erase work. A copy of the last draft in each peer checkpoint would also retain unsent text after the user clears it.

## Decision

[Draft sync](../features/drafts.md#synchronizing-open-chats) requires saving on both computers. Keep a fingerprint for each agreed chat and ad buffer. Compare each side with that fingerprint. Propagate a deletion against unchanged text, keep an edit against a deletion, and retain both local copies when two nonempty edits disagree. Omit unresolved buffers from the new baseline.

## Consequences

The initiator and device clocks have no bearing on draft conflicts. A conflict requires a user choice. Disabling saving on either side resets draft comparison history after a successful pass, so old text can return when sharing resumes. Checkpoints contain comparison data and cannot restore a draft.
