# Messaging

## Purpose

One-to-one chats: contacts, messages, and the work needed to deliver them.

## Public interface

- `Client`: one person's device. `invite`, `accept`, `write` and `set_mode` are what a person can do.
- `Client::allow`: accepts someone who used our invite, and `forget` declines them. `open_invites` and `withdraw` manage
  unused ones. `code` and `compare` find out who someone is. `Client::doubts`: contacts whose names could mislead.
- `Client::open_address`, `close_address` and `public_address`: our own public address, only in an account without
  private chats. `search`, `searches` and `stop_search`: people at theirs. `Contact::asked`: they have not accepted us.
- `Client::due` and `Client::answer`: how an app moves messages. It sends each `Request` over the route it
  names, and passes back the answer, or `None`. Calling `due` regularly also repeats what failed. `Client::next_due`
  says when `due` may have something to do again; before then it does nothing.
- `Client::changes` and `Client::saved`: what to save. `Client::restore` brings a client back.
- `Client::forget`: deletes a chat.
- `Client::obstacle`: why nothing can get through in the mode of a chat.
- `Contact::standing`: whether a contact has shown their account, or is blocked.
- `Client::send_picture` and `Message::picture`: pictures, in several events. `Picture::bytes` is `None` until all of it
  is here. Whoever shows them has to treat them as dangerous
  ([ADR-0040](../../docs/adr/0040-pictures-travel-inside-the-chat.md)).
- `Client::mark_read` and `Contact::unread`: what is new. Nobody else is told.
- `Store`: where changes are saved. `adapters/disk`: `Disk`, a folder on the disk. `share` and `split` let the private
  and the public account use one, and each sees only its own records.
- `Contact`, `Message` and `State`: what to show.
- `Client::allow_calls`, `start_call`, `accept_call`, `hang_up`, `current_call` with its `Phase`, and `running_call`:
  voice calls, whose offers and answers travel in the chat
  ([ADR-0069](../../docs/adr/0069-calls-go-through-tor-with-a-constant-size.md)).
- `ui`: the chat screens. `Screen` holds what is shown, and an app gives it a `Backend`.
- `adapters/driver`: `Device` does that work in the background, with threads and a real clock.

## Rules

- No I/O, clock or randomness. The app passes them in, so tests can simulate days in milliseconds.
- Requests may be lost, repeated or answered late. Each message is still shown once, and in order.
- A request names its route. Using a weaker one instead breaks
  [ADR-0013](../../docs/adr/0013-messages-wait.md).
- A change is saved before anything is sent. If saving fails, nothing is sent
  ([ADR-0021](../../docs/adr/0021-saved-data-is-sealed.md)).
- Whatever changes a client marks what has to be saved. The simulation compares both after every step.
- `adapters/disk` is the only place that touches files. It writes only what a `Vault` has sealed.
- If saved data is damaged or incomplete, it is not opened, and nothing is deleted.
- Someone who used an invite gets no answer before a person agrees
  ([ADR-0030](../../docs/adr/0030-people-agree-before-they-are-contacts.md)).
- Nothing is written to a public address except the question to be accepted
  ([ADR-0038](../../docs/adr/0038-public-addresses-show-weekly-keys.md)).
- `Contact::name` is ours and never sent. `Contact::claimed` is theirs and proves nothing.
- `lookalikes.txt` is made from Unicode data, as its first lines describe.
- A contact is confirmed only after their account was checked. Nothing is sent to a blocked one
  ([ADR-0025](../../docs/adr/0025-people-sign-how-they-met.md)).
- A damaged or forged envelope is counted and skipped. It never blocks the ones behind it.
- Calls are off for each contact until the person allows them. Only a confirmed contact can ring, only with an offer
  younger than 5 minutes, and ringing or declining sends nothing back.

## Tests

`cargo test --package alkanet-messaging-core` for single rules, and `cargo test --package e2e-tests` for
whole conversations, crashes, the driver and real files.
`cargo test --package alkanet-messaging-disk` interrupts the power at every single write.
