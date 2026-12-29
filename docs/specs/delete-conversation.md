# Spec: Hapus percakapan (delete a Tanya conversation)

Feature map: `docs/features/delete-conversation.md`

**Draft.** Everything here is a proposal until the owner answers "Open questions" and the designer
approves the images.

## Problem and user

A student asks Tanya about anything, and every conversation stays in "Percakapanmu" for good. Some they
regret: a mistake, something private, or a question asked by a sibling on a shared tablet. Today they can
only rename it. `docs/spec.md` promises "export and delete" because the users are children.

## Scope

- A student can delete one of their own Tanya conversations, from inside that conversation.
- A conversation that is no longer there says so, instead of "alamatnya salah ketik".

## Not in scope

- Deleting several or all conversations at once, or from the list.
- Deleting one message.
- An undo, a trash or an archive.
- Deleting Belajar sessions: a chapter's progress hangs on its session.
- A teacher or an admin deleting, or seeing, a student's conversation.
- Exporting data, and deleting a whole account.

## Decisions

Proposed, each with its reason. Q1 below accepts or changes them.

- D1. Deleting is permanent, because "delete" for a child's data has to mean it. One confirmation stands
  in front of it.
- D2. Streak, stars, badges, today's mission and the Progres numbers stay as they were. They are counted
  from `messages` today, so deleting the rows alone would break a streak.
- D3. What is kept to do that is only times: when this student asked each question, and when the
  conversation was last active. No text, title, subject or source.
- D4. A teacher still sees the same "Aktif terakhir". A deletion is not reported to the teacher.
- D5. "Hapus" stays available while an answer is arriving. The answer is dropped.
- D6. A conversation that is already gone counts as deleted: the student has what they asked for. The app
  first makes sure that the same student is still signed in, because a shared tablet can change accounts
  in another tab, and then "not found" means something else (E33).
- D7. Practice made from the conversation stays, with its topic and score. The card says so. When an answer
  had no chapter, that topic is the question's own words (up to 100 characters), and Progres shows it.

## Design

- Kind: existing pattern: the confirmation card of "Hapus tugas ini?" in a teacher's assignment, placed
  under the conversation's title. The designer may call it a new flow instead.
- The captures are the real screens running a throwaway prototype with made-up data.

| State | Laptop | Phone |
|---|---|---|
| The button | ![](delete-conversation/01-buka-laptop.png) | ![](delete-conversation/01-buka-hp.png) |
| The question | ![](delete-conversation/02-konfirmasi-laptop.png) | ![](delete-conversation/02-konfirmasi-hp.png) |
| Deleting | ![](delete-conversation/03-menghapus-laptop.png) | |
| No internet | ![](delete-conversation/04-gagal-internet-laptop.png) | ![](delete-conversation/04-gagal-internet-hp.png) |
| The server failed | ![](delete-conversation/05-gagal-server-laptop.png) | |
| Deleted | ![](delete-conversation/06-berhasil-laptop.png) | ![](delete-conversation/06-berhasil-hp.png) |
| It was the last one | ![](delete-conversation/07-daftar-kosong-laptop.png) | |
| Opened after it was deleted | ![](delete-conversation/08-sudah-tidak-ada-laptop.png) | ![](delete-conversation/08-sudah-tidak-ada-hp.png) |
| Asked from another tab | ![](delete-conversation/09-tanya-di-tab-lain-laptop.png) | |
| Deleted elsewhere while an answer arrives here | ![](delete-conversation/15-dihapus-saat-dijawab-laptop.png) | |
| An answer is arriving | ![](delete-conversation/10-jawaban-masih-masuk-laptop.png) | |
| The longest title | | ![](delete-conversation/11-judul-panjang-buka-hp.png) ![](delete-conversation/11-judul-panjang-hp.png) |
| A Belajar session: no "Hapus" | ![](delete-conversation/12-sesi-belajar-laptop.png) | |
| Dark | ![](delete-conversation/13-gelap-laptop.png) | |
| Signed out meanwhile | ![](delete-conversation/14-sesi-habis-laptop.png) | |

## Examples of done

One row is one situation and what must then be true. The id is never reused: tests name it. All rows are
proposed. A deletion is `DELETE /v1/conversations/{id}`.

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E1 | positive | Press "Hapus", then "Ya, hapus" → Tanya opens with "Percakapan sudah dihapus." and the conversation is not in "Percakapanmu" | verify |
| E2 | positive | A conversation is deleted → 204, and no table holds its title, questions, answers, sources or a memory note about it. The topic of a practice set is the one exception (E34) | test |
| E3 | positive | One of three conversations is deleted → the other two keep every message, title and date | test |
| E4 | positive | A conversation with questions on three days is deleted → streak, stars, badges and every number in Progres are the same as before | test |
| E5 | positive | A conversation is deleted → it is gone from the recent sessions in Progres | test |
| E6 | positive | A new conversation without a question is deleted → 204, and it does not count as a question asked | test |
| E7 | boundary | Today's only question is deleted → today's "Tanya" mission stays done, and asking again gives no second reward | test |
| E8 | boundary | The student's latest activity is deleted → the teacher sees the same "Aktif terakhir" | test |
| E9 | boundary | Press "Batal" or Escape → nothing is deleted, the card closes and the focus is back on "Hapus" | verify |
| E10 | boundary | The only conversation is deleted → "Belum ada percakapan. Pertanyaan pertamamu akan muncul di sini." | verify |
| E11 | boundary | A title of 80 characters on a screen 390 px wide → the whole title shows, both buttons can be pressed, nothing scrolls sideways | verify |
| E12 | boundary | "Ya, hapus" is pressed twice quickly → one request is sent, and both buttons are off until it answers | verify |
| E13 | boundary | The same deletion is sent twice → the first answers 204, the second 404 `not_found`, and nothing else changes | test |
| E14 | boundary | The conversation was already deleted on another device, then "Ya, hapus" → the same result as E1, no error | verify |
| E15 | boundary | It is deleted while an answer is arriving → the answer is stored nowhere, and the log has no `internal` error for it | test |
| E16 | boundary | A question and the deletion arrive at the same moment → the question gets an answer or 404, never 500, and no message is left afterwards | test |
| E17 | boundary | After deleting, press Back → no text of the deleted conversation is shown | verify |
| E18 | boundary | After deleting, reload Tanya → "Percakapan sudah dihapus." is not shown again | verify |
| E19 | boundary | A conversation with 2,000 messages is deleted → it answers within 1 s | test |
| E20 | negative | Another student's conversation, an id that does not exist, an id that is not a UUID → the same 404 `not_found`, and nothing is deleted | test |
| E21 | negative | A teacher or an admin sends the deletion for a student's conversation → 404 `not_found`, and nothing is deleted | test |
| E22 | negative | No session → 401 `unauthenticated`, and nothing is deleted | test |
| E23 | negative | A Belajar session is sent for deletion → 409 `conflict`, and its messages, chapter progress and stars are unchanged | test |
| E24 | negative | A Belajar session is opened under Tanya → there is no "Hapus" | verify |
| E25 | negative | No internet at "Ya, hapus" → "Tidak bisa terhubung. Periksa internetmu, lalu coba lagi." in the card, and pressing again works once the internet is back | verify |
| E26 | negative | The server fails at "Ya, hapus" → "Ada yang tidak beres di pihak kami. Coba lagi sebentar lagi." in the card, and the conversation is still open | verify |
| E27 | negative | The database fails half way → nothing is deleted: conversation, messages and counts are all as before | test |
| E28 | negative | A question is sent from another tab after the deletion → "Percakapan ini sudah dihapus, jadi pertanyaanmu belum terkirim. Tanyakan lagi di percakapan baru, ya.", and the question stays readable | verify |
| E29 | negative | A link to a deleted, unknown or another student's conversation is opened → "Percakapan ini sudah tidak ada." with "Buka Tanya", the same for all three | verify |
| E30 | negative | The session ended before "Ya, hapus" → the sign-in page, and after signing in the conversation is still there and nothing is deleted by itself | verify |
| E31 | positive | Only a keyboard and a screen reader are used → opening the card reads "Hapus percakapan ini?", and the error or the success sentence is read out | verify |
| E32 | positive | The card, the words and the spacing, light and dark, phone and laptop → they feel like the rest of the app and do not frighten a child | person |
| E33 | negative | Another account signed in on this browser in another tab, then "Ya, hapus" → no success sentence, nothing is deleted, and the app shows the account that is signed in now | verify |
| E34 | boundary | A practice set was made from the conversation → the set, its topic, its score and the mastery stay as they were | test |
| E35 | boundary | An empty conversation is the student's latest activity and is deleted → the teacher sees the same "Aktif terakhir" | test |
| E36 | boundary | Two deletions of the same conversation run at the same moment → one 204, one 404, and every number in Progres is as before | test |
| E37 | boundary | A question is stored while the deletion runs → it is counted once in Progres, and its text is gone | test |
| E38 | negative | It is deleted elsewhere while an answer arrives here → the stream ends with `not_found` and the tab says "Percakapan ini baru saja dihapus, jadi jawabannya tidak ada lagi. Tanyakan lagi di percakapan baru, ya." | verify |

## Risks

What each risk means for this feature: the examples that settle it, or `none:` and why it cannot happen.

| Risk | Answer |
|---|---|
| Access: who may not, and another tenant | E20, E21, E22, E29, E33 |
| Bad input: empty, too long, missing, null | E6, E11, E20. The request has no body |
| Same moment: twice, or two people at once | E12, E13, E14, E15, E16, E28, E36, E37, E38 |
| Data loss: erased, half done, not undoable | E2, E3, E4, E9, E23, E27, E30, E34, E35 |
| Load: a tenant with 100,000 of these | E19. One deletion touches one student's rows |

## Limits

- Deleting a conversation with 2,000 messages: 1 s or less on the server.

## Open questions

- Q1. Owner: are D1 to D7 right? "Yes" accepts all seven and the proposed examples. D7 is the one to think about: the other choice is to replace such a topic with a neutral word.
- Q2. Owner: the questions were already sent to the upstream to be answered, and database backups may still hold them. How long do both keep them, and should the student or the school be told? The card does not mention it today.
- Q3. Owner: who from UI/UX approves the design? The person who wrote the spec may not.

## Slices

Filled in by the `slice` skill, after the approval.

| Slice | What a user can do after it | Examples | Depends on |
|---|---|---|---|
