# 0034. Texts come from language files

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `texts_of_screens_come_from_language_files`, `every_language_has_every_text_and_no_other`

## Context

People need warnings in a language that they understand. Texts that are written in the code cannot be translated, and
moving them later is much work.

## Decision

- Texts of screens and of the desktop app are in `src/messaging/ui/locales`, one file for each language. The code
  names them with `tr!` and `tr_count!`. A wrong name does not build.
- A test fails if a screen has a text in its code, if a language lacks a text, or if nothing uses one.
- Debug builds have a pretended language with longer texts in brackets. A test shows every scene in it, and fails if a
  text has no brackets.
- The app takes the language of the system if we have it, and English otherwise.
- We use `rune-i18n`, which is part of Rune ([ADR-0018](0018-rune-draws-the-screens.md)) and has the same pin.
- We only add a language that a person who speaks it has read, because a wrong warning is worse than an English one.

## Consequences

- English is the only language at first.
- The command-line client and the relay stay in English, because scripts read what they print.
- A changed English text does not show that its translations are old.

## Alternatives

- **`rust-i18n` or Fluent.** Rejected, because both add crates from other people, and Rune already has what we need.
