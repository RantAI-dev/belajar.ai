# Tanya

A student asks a question and gets an answer from their own textbooks, with the page it came from.

- Where: Tanya, in the main menu
- Shortcut: none
- Spec: none
- Flow: verify/tanya.spec.ts

## Before you start

- The demo student, with no conversations. `verify/serve.sh` makes one in a new database each time.

## Must be true

- The answer arrives in pieces, and ends with the books it came from.
- After a reload the conversation is still there, with its answer.
- A renamed conversation is listed under its new name in Percakapanmu.
- With no internet the student is told so in Indonesian.

## States to capture

- Empty, answering, answered, listed, no internet.

## Traps

- The answers come from the in-repo fake of the upstream, so this shows the product, not the quality of an answer.
