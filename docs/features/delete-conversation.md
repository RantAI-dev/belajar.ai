# Hapus percakapan

A student deletes one of their Tanya conversations for good.

- Where: Tanya > Percakapanmu > a conversation > Hapus, beside "Ganti nama"
- Shortcut: none
- Spec: docs/specs/delete-conversation.md
- Flow: none yet

## Before you start

- The demo student, with at least two Tanya conversations and one Belajar session.

## Must be true

- After "Ya, hapus" the conversation is gone from Percakapanmu (E1) and from Progres (E5).
- Streak, stars and the numbers in Progres are the same before and after (E4).
- "Batal" and Escape change nothing (E9).
- A failure keeps the conversation and says so in the card (E25, E26).
- A deleted conversation's link says "Percakapan ini sudah tidak ada." (E29).

## Must be fast

- A conversation with 2,000 messages: 1 s or less (E19).

## States to capture

- The button, the question, deleting, no internet, the server failed, deleted, the last one deleted, opened
  after it was deleted, asked from another tab, the longest title on a phone, dark.

## Traps

- None yet. Add a line when driving this feature misled someone: a pause to wait out, a key that
  does something else while a field has focus.
