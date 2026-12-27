# 0035. Forms explain themselves

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `forms_use_the_one_field`

## Context

The first screen showed all problems in one line, had no labels once people typed, and did not say what a relay is.
Studies and guides agree on most of what helps:
[Baymard on labels and columns](https://baymard.com/learn/form-design),
[WebAIM on problems](https://webaim.org/techniques/formvalidation/),
[CMS on when to show them](https://design.cms.gov/patterns/Forms/error-validation/),
[W3C on content that appears](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus).

## Decision

- All forms use one field, `field` in `src/messaging/ui`. It has a label above it, a hint that everyone needs, and the
  problem below it. Fields are in one column.
- An example inside the field is never the only place for something, because it disappears while typing.
- What only some people need is behind a question mark. It opens when a pointer rests on it and when it is pressed, so
  it also works with fingers and keyboards. Escape closes it.
- Nothing is wrong before the first try. Then all problems show, and the first field with one gets the focus. A
  problem goes away as soon as it is fixed.
- A problem has a red frame, a sign and a sentence that says what to do. Colour is never the only difference.
- Passphrases are typed twice when they are new, because nobody can reset them. They can be shown.
- The first screen works from 360 points of width, and scrolls if the window is low.

## Consequences

- Forms are longer than before, so small windows scroll.
- Screen readers get hints and problems as the description of the field. Nobody has tried this with one yet.

## Alternatives

- **Showing problems while people type for the first time.** Rejected, because it complains before they are done.
- **A list of all problems at the top.** Rejected, because our forms are short.
