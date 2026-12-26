# 0010. Licence permissions and contributions

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `licence_permissions_are_published`, `every_source_file_states_its_licence`

## Context

[ADR-0003](0003-agpl-licence.md) chose AGPL-3.0-or-later. Three questions were left open.

- **App stores.** The Free Software Foundation considers Apple's store terms a further restriction that the
  GPL and AGPL forbid. The author of all the code can publish there anyway. Once others contribute, their
  permission is needed too.
- **Plugins.** The foundation considers plugins that exchange function calls and data with a program to be
  part of it. Without a permission, plugin authors could not be sure which licences they may use.
- **Contributions.** The project must be able to show that people had the right to contribute their code.

## Decision

- Keep AGPL-3.0-or-later for all code, including the SDK.
- Add two established texts in [LICENSE-EXCEPTIONS.md](../../LICENSE-EXCEPTIONS.md), and change only names:
  - App stores: the promise that Mosh has used since 2012, later adopted by Nextcloud and Blink.
  - Plugins: the Free Software Foundation's exception for modules that use only a published interface.
- Contributions come in under the same licence and permissions. Each commit is signed off under the
  [Developer Certificate of Origin](../../DCO). There is no contributor licence agreement.
- Every source file names the licence and points to the permissions, as section 7 requires.
- The name and logo are not covered by the licence. See [TRADEMARK.md](../../TRADEMARK.md).

## Consequences

- Nobody, including the founders, can later make the project closed or sell other licences without asking
  every contributor. This is intended.
- Closed apps cannot be built on the SDK. Plugins may use other licences, but when they are distributed
  together with Alkanet their source must be available too.
- App store builds are allowed only while the source stays available to everyone.
- A sign-off is public and contains a name and an email address. A pseudonym and a GitHub no-reply address
  are accepted.
- The person who submits code written with an agent signs off for it and answers for it.
- Changing the wording later needs the agreement of everyone who has contributed.

## Alternatives

- **A contributor licence agreement**, used by Signal, Element and Mastodon. Rejected, because it gives one
  company the power to change the licence, and people who distrust that would stay away.
- **Our own wording.** Rejected, because established texts are known to the community and have been used
  for years.
- **App store builds under the Mozilla licence**, used by Signal in 2016. Rejected, because it adds a second
  licence to explain.
- **The Classpath exception**, used by OpenJDK. Rejected, because it would also allow closed apps to be
  built on the SDK.
- **An MIT or Apache-2.0 plugin SDK.** Rejected for now, because it adds a second licence.

## Sources

- [AGPL, section 7](https://www.gnu.org/licenses/agpl-3.0.html#section7)
- [FSF on the App Store](https://www.fsf.org/blogs/licensing/more-about-the-app-store-gpl-enforcement)
- [FSF on plugins](https://www.gnu.org/licenses/gpl-faq.html#GPLPlugins) and
  [interface exceptions](https://www.gnu.org/licenses/gpl-faq.html#LinkingOverControlledInterface)
- [Mosh](https://github.com/mobile-shell/mosh/blob/master/COPYING.iOS),
  [Nextcloud](https://github.com/nextcloud/ios/blob/master/COPYING.iOS),
  [Blink](https://github.com/blinksh/blink/blob/raw/COPYING),
  [Signal, 2016](https://github.com/signalapp/libsignal-protocol-c#license) and
  [Mastodon](https://github.com/mastodon/mastodon-ios#license)
