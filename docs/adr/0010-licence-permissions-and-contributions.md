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
- Grant two additional permissions under section 7, in [LICENSE-EXCEPTIONS.md](../../LICENSE-EXCEPTIONS.md):
  one for app stores, one for plugins that use only the published interface.
- Contributions come in under the same licence and permissions. Each commit is signed off under the
  [Developer Certificate of Origin](../../DCO). There is no contributor licence agreement.
- Every source file names the licence and points to the permissions, as section 7 requires.
- The name and logo are not covered by the licence. See [TRADEMARK.md](../../TRADEMARK.md).

## Consequences

- Nobody, including the founders, can later make the project closed or sell other licences without asking
  every contributor. This is intended.
- Closed apps cannot be built on the SDK. Closed plugins are possible.
- App store builds are allowed only while the source stays available to everyone.
- A sign-off is public and contains a name and an email address. A pseudonym and a GitHub no-reply address
  are accepted.
- The person who submits code written with an agent signs off for it and answers for it.
- The wording still needs a lawyer, before outside code is accepted if possible. Changing it later needs
  the agreement of everyone who has contributed.

## Alternatives

- **A contributor licence agreement**, used by Signal, Element and Mastodon. Rejected, because it gives one
  company the power to change the licence, and people who distrust that would stay away.
- **A promise not to enforce**, used by Nextcloud for iOS. Rejected, because a permission is clearer for
  people who distribute their own versions.
- **App store builds under the Mozilla licence**, used by Signal in 2016. Rejected, because it adds a second
  licence to explain.
- **An MIT or Apache-2.0 plugin SDK.** Rejected for now. The plugin permission gives plugin authors the same
  freedom without a second licence.

## Sources

- [AGPL, section 7](https://www.gnu.org/licenses/agpl-3.0.html#section7)
- [FSF on the App Store](https://www.fsf.org/blogs/licensing/more-about-the-app-store-gpl-enforcement)
- [FSF on plugins](https://www.gnu.org/licenses/gpl-faq.html#GPLPlugins) and
  [interface exceptions](https://www.gnu.org/licenses/gpl-faq.html#LinkingOverControlledInterface)
- [Nextcloud](https://github.com/nextcloud/ios/blob/master/COPYING.iOS),
  [Signal, 2016](https://github.com/signalapp/libsignal-protocol-c#license) and
  [Mastodon](https://github.com/mastodon/mastodon-ios#license)
