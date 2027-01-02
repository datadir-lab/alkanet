# Threats

How someone could get into an account, a device or a chat, and what stops them. The attacks come from
[how accounts are taken over in practice](../research/12-account-takeover.md) and from our own design.

- **Tested** names tests that carry out the attack. An architecture test checks that they exist.
- **Rules tested** means the same for rules that the app does not use yet. Until it does, the attack is planned
  work of [#18](https://github.com/datadir-lab/alkanet/issues/18).
- **Planned** names the open issue. Until it is closed, the attack works or the feature does not exist.
- **Not solved** says why. The app and its documentation must not promise otherwise.

Whoever adds a feature adds its attacks here first, and then the tests. A test is written from the attacker's
side: it holds everything the attacker would have. Passing tests are not a security review
([#52](https://github.com/datadir-lab/alkanet/issues/52)).

## Reaching the saved data

| ID | Attack | Defence | State |
|---|---|---|---|
| T01 | Read the files of a closed app | Everything is sealed, and the passphrase is never saved | Tested: `chats_continue_after_closing_the_app_and_files_show_nothing` |
| T02 | Guess the passphrase | Each guess is slow and needs memory. At least 12 characters | Tested: `a_wrong_passphrase_opens_nothing`, `a_short_passphrase_is_refused` |
| T03 | Change or swap saved records | Every record is tied to its place | Tested: `content_cannot_be_moved_changed_or_swapped`, `any_change_to_the_locked_keys_is_noticed` |
| T04 | Recover a deleted chat from the disk | Its key is deleted first | Tested: `a_removed_key_is_gone`, `a_forgotten_chat_has_no_key_and_no_rows` |
| T05 | Put back older files | Noticed when the device writes to a contact or to our own devices, like a copy (T06): the warning names restoring an old copy as a cause. Not noticed while it only reads; the rest is #99 | Tested: `putting_back_an_older_state_is_noticed`, `a_crash_without_old_files_reuses_no_number` |
| T06 | Copy the folder and the passphrase, and run both copies | Numbered events (ADR-0072): contacts that both copies write to block the chat until the person asks in another way, and our own devices show which device runs twice. Only when both copies write to the same contact or to our own devices; a copy that only reads is not noticed | Tested: `a_copy_with_the_same_message_key_is_noticed`, `a_copy_that_moved_on_is_noticed_by_its_numbers`, `an_older_version_after_numbered_events_is_noticed`, `a_copy_of_an_own_device_is_noticed_by_the_other_devices`, `unblocking_lasts_until_the_next_fork`, `putting_back_an_older_state_is_noticed`, `a_copy_that_only_reads_is_not_noticed` |
| T07 | Use a device that is unlocked and unattended | The app locks after a pause if the person wants it, or at once by hand | Tested: `it_locks_after_a_pause`, `the_first_press_after_a_pause_locks` |
| T08 | Find messages in the system's notifications | No text in notifications unless chosen | Planned: #92 |
| T09 | Run malware while the app is open | It sees what the person sees. Only the system can prevent this | Not solved: nothing inside an app is out of reach for it |
| T10 | Force someone to unlock the device | Disappearing messages limit what is left to find | Not solved: a hidden or deleting passphrase can put people in more danger, so it needs advice from people who work with those affected |

## Adding a device

| ID | Attack | Defence | State |
|---|---|---|---|
| T20 | Show a false code to scan or type in | An app with an account has no place to enter one | Planned: #103 |
| T21 | Ask for a code and a confirmation, as false support | Passphrase, a clear question, and a notice that stays until it is confirmed on every device | Planned: #103 |
| T22 | Photograph the code and be faster | Both devices show six digits that the attacker cannot influence | Planned: #103 |
| T23 | Use a code twice or late | It works once, for five minutes | Planned: #103 |
| T24 | Add a device without its consent, or list someone else's | Every device signs that it joined | Rules tested: `a_device_cannot_be_listed_without_its_consent`, `half_of_a_stolen_device_is_not_enough`, `a_sixth_device_a_device_twice_or_one_that_did_not_join_is_refused`, `a_second_device_cannot_add_a_device_or_sign_a_list` |
| T25 | Get someone to use the attacker's account as their own | The new device shows the account's name first | Planned: #103 |

## Changing the device list

| ID | Attack | Defence | State |
|---|---|---|---|
| T30 | Forge a list | Only the main device's signature counts, and only if the recovery key named it | Tested: `a_forged_list_is_refused`, `an_account_from_an_invite_cannot_be_exchanged`, `a_statement_about_one_account_does_not_count_for_another`, `only_a_signed_list_changes_what_is_known`, `a_far_higher_number_alone_changes_nothing`, `an_invalid_list_is_counted_and_is_no_news` |
| T31 | Send an old list, to bring a removed device back | Numbers only rise | Rules tested: `an_old_list_does_not_bring_a_removed_device_back`, `a_list_from_before_a_recovery_does_not_count_after_it` |
| T32 | Hide a removal by dropping messages | Lists expire | Rules tested: `a_hidden_removal_ends_by_itself`, `a_false_date_does_not_make_a_list_count_longer`, `a_list_that_is_not_renewed_says_so`, `a_contact_who_missed_every_list_for_36_days_sees_why` |
| T33 | Remove the owner's devices with a stolen one | Only the main device changes the list | Rules tested: `a_stolen_laptop_cannot_change_the_list` |
| T34 | Show different lists to different people | Contacts compare numbers and contents in every message, and conflicts block the chat | Rules tested: `different_lists_for_different_people_block_the_chat`, `a_weekly_list_with_the_same_devices_is_no_news_and_never_blocks`, `a_conflict_blocks_until_the_person_has_asked_and_again_when_it_comes_back` |
| T35 | Keep using the list with an old main device | A higher term ends all lists of the lower one | Rules tested: `the_phrase_ends_the_power_of_a_stolen_phone`, `keys_that_were_replaced_never_get_in_again` |
| T37 | A relay hides a newer list by dropping the messages that carry it | Every event names the lists that both sides know. Whoever is behind is shown the proof again, at most once a day, and the main device signs again every week | Tested: `every_event_names_the_lists_that_its_author_knows`, `a_relay_that_drops_the_new_list_cannot_hide_it`, `the_list_is_shown_again_at_most_once_a_day`, `after_8_days_contacts_have_the_new_list`, `a_large_account_arrives_in_parts_and_is_learned` |
| T38 | A contact or a stranger fills memory or mixes accounts with parts of a proof | Parts stay in memory only, at most one whole per contact, 4 from strangers, 16 in total, each for a day. A contradicting part drops the whole, and the joined whole is checked like any proof | Tested: `a_part_that_contradicts_an_earlier_one_drops_the_whole`, `a_whole_whose_hash_does_not_match_is_dropped`, `a_whole_that_is_too_long_is_dropped_before_it_is_complete`, `a_whole_of_another_kind_is_dropped`, `a_part_is_never_inside_another_event`, `a_part_that_contradicts_an_earlier_one_drops_the_account`, `a_contact_keeps_at_most_one_account_in_parts_in_memory`, `strangers_keep_at_most_4_accounts_in_parts_in_memory`, `parts_wait_at_most_a_day` |
| T36 | Forge signatures with a quantum computer, or with a flaw in one method | Two methods, and both must be valid | Tested: `both_signatures_must_be_valid`, `a_thief_cannot_bring_their_own_keys`, `weak_keys_and_second_forms_are_refused` |

## Recovery

| ID | Attack | Defence | State |
|---|---|---|---|
| T40 | Ask for the phrase, as false support | The app never asks for it outside of recovery, and says so where it shows it | Planned: #104 |
| T41 | Use a phrase that leaked earlier | It can be replaced. Contacts who know the new one never follow the old one. At worst, it blocks the chat | Rules tested: `a_replaced_phrase_never_takes_the_account_back` |
| T42 | Use a leaked phrase before it is replaced | Contacts are warned, verified contacts must confirm, and the replaced devices say so loudly | Planned: #104 |
| T43 | Replace the phrase from a stolen device | It needs the old phrase, not only the device | Rules tested: `a_stolen_phone_cannot_replace_the_phrase` |
| T44 | Find the phrase in photos, the clipboard or notes | No copy button, no screenshots where the system allows it (T180), advice to use paper. The words come from the EFF list, not the wallet list that photo scanners look for; scanners that read all text still find them, so this is partial help only (research 12, ADR-0068) | Planned: #104 |
| T45 | Guess the phrase | 128 random bits from the `Random` port. People cannot choose their own words: no interface takes chosen bytes or words (ADR-0068) | Rules tested: `the_phrase_comes_from_the_random_source`, `every_phrase_is_read_back_the_same`, `a_wrong_or_swapped_word_fails_the_checksum` |
| T46 | Read a contact backup on a relay | Encrypted with a key from the phrase, and without running sessions | Planned: #105 |

## Chats and relays

| ID | Attack | Defence | State |
|---|---|---|---|
| T60 | Use an invite before the right person | We are asked first (T82), and codes differ | Tested: `an_invite_belongs_to_the_first_person_who_uses_it`, `every_account_has_its_own_code` |
| T61 | Write as someone else, or change a message | Sessions authenticate both sides | Tested: `nobody_else_can_read_or_pretend`, `damage_is_noticed_and_does_no_harm` |
| T62 | Send a message again | It opens once | Tested: `a_message_opens_once` |
| T63 | Read at the relay, or learn who talks | Sealed twice, and mailboxes for one contact each | Tested: `relays_never_see_who_talks_or_what_they_say` |
| T64 | Empty or take over someone's mailbox | It needs the owner's secret | Tested: `only_the_owner_can_read_or_take_over_a_mailbox` |
| T65 | Block a chat with damaged messages | They are skipped | Tested: `forged_envelopes_do_not_block_real_ones`, `damaged_bytes_never_panic_and_have_one_form` |
| T66 | Cut the better route, so that a weaker one is used | Messages wait | Tested: `a_private_message_never_uses_a_fast_route` |
| T67 | Learn IP addresses at a relay | Private mode uses only Tor, and leaving it needs a confirmation. Direct chats show the address, and say so | Tested: `nothing_connects_directly_and_messages_wait_for_tor`, `an_onion_address_is_never_used_directly`, `leaving_tor_needs_a_confirmation` |
| T68 | Watch the whole network and compare times | None that works for a fast messenger | Not solved: Tor does not stop this either |
| T69 | Get into an existing chat, with a stolen identity key and an unused invite | A chat accepts no second session. An invite leaves the session of a contact as it is, until the account was checked | Tested: `a_stolen_identity_does_not_get_into_the_chat`, `an_existing_chat_accepts_no_second_session` |
| T70 | Change an invite on its way, and stand in between with forged Curve25519 keys | Both sides sign the keys of the invite with post-quantum signatures | Tested: `someone_in_between_is_noticed_even_if_curve25519_is_broken`, `an_introduction_counts_for_one_chat_with_one_person` |
| T71 | Exchange the account of a contact by using another invite | An account of a contact never changes | Tested: `an_invite_does_not_exchange_the_account_of_a_contact`, `an_invite_is_no_way_into_another_chat`, `an_earlier_chat_does_not_get_the_account_of_another_contact` |
| T72 | Record traffic at a relay now, and learn who wrote with a quantum computer later | None. The content stays unreadable | Planned: #110 |
| T73 | Remove or exchange our own account on the disk, so that everyone sees a new code | A missing or foreign account is damage | Tested: `a_missing_or_foreign_account_is_damage_and_not_a_new_start`, `an_exchanged_account_is_noticed_even_if_it_fits_the_device` |
| T74 | Read requests at the end of the Tor network, and take over a mailbox | Only onion services are used | Tested: `only_onion_services_are_reached`, `a_relay_without_an_onion_address_is_not_used_in_private_mode` |
| T75 | See at a relay which mailboxes belong to one person | Separate paths, and irregular pauses that grow by chance at every step. Only an envelope speeds up a mailbox, never something that the person does (ADR-0057). The start of the app is not covered yet | Planned: #113 |
| T76 | Pretend to be Tor on this computer | A program that does not keep lanes apart is refused. A better imitation learns which relays we use, but cannot read or change requests | Not solved: whoever can start programs on this computer can do worse |
| T77 | Read requests on the way to a relay, and take over a mailbox | Requests are encrypted to the key in the relay's address | Tested: `nobody_on_the_way_can_read_or_change_a_request`, `someone_on_the_way_to_a_relay_sees_no_mailbox`, `weak_relay_keys_are_refused`, `a_relay_without_a_whole_key_is_not_used` |
| T78 | Pretend to be the relay, take messages and throw them away | Only the relay can answer a request | Tested: `an_answer_cannot_be_forged_or_used_for_another_request`, `an_answer_that_the_relay_did_not_give_counts_as_none` |
| T79 | Record requests and send them again, to delete messages | Each envelope has its own number, also after a restart of the relay | Tested: `repeated_requests_do_not_delete_new_messages`, `numbers_do_not_repeat_after_a_restart` |
| T80 | Exchange the Tor program that comes with the app, or put a library next to it | The folder must hold exactly the pinned files before each start | Tested: `a_program_that_is_not_the_pinned_one_is_never_started`, `a_changed_missing_or_additional_file_is_noticed` |
| T81 | Publish a false Tor program under our pinned version | Our hashes are compared with the signed list of the Tor Project, and new versions are noticed daily | Tested: `the_pinned_tor_is_compared_with_the_signed_list` |

## Strangers, false names and what others learn about us

From [first contact in practice](../research/13-first-contact.md).

| ID | Attack | Defence | State |
|---|---|---|---|
| T82 | Use a leaked invite to become a contact | We are asked whether it was the right person. Whoever accepts the wrong one is not protected | Tested: `nobody_becomes_a_contact_before_we_agree`, `two_people_cannot_both_use_an_invite` |
| T83 | Use an invite again, too late, or after it was withdrawn | It works once, and only our clock counts | Tested: `a_withdrawn_invite_is_useless`, `an_old_invite_is_useless_whatever_the_clock_of_the_stranger_says`, `withdrawn_keys_start_no_session` |
| T84 | Find out as a stranger whether someone is there | No kind of message is answered, and the mailbox is not visited again | Tested: `a_stranger_gets_no_answer_whatever_they_send`, `after_a_request_the_mailbox_is_not_visited_until_we_agree`, `nothing_comes_back_before_we_agree_and_nothing_is_lost` |
| T85 | Notice that one was declined, and take revenge | It looks as if we were away | Tested: `a_declined_person_is_not_told_and_cannot_try_again` |
| T86 | Take the name of a contact, also later or with letters that look alike | Our own name for someone stays, and similar names are pointed out | Tested: `a_new_name_changes_neither_our_name_for_someone_nor_trust`, `names_that_look_like_a_contact_are_noticed`, `a_copied_name_is_pointed_out_before_and_after_we_agree`, `a_contact_who_takes_the_name_of_another_is_pointed_out`, `different_people_do_not_cause_warnings` |
| T87 | Claim to be support or staff | Such names are pointed out. People can still believe them | Tested: `someone_who_claims_to_be_support_is_pointed_out`, `names_that_sound_like_staff_are_noticed` |
| T88 | Hide text in a name, turn it around, or fake a line of the app | Such characters are removed | Tested: `a_name_cannot_hide_reverse_or_break_text`, `others_cannot_control_the_terminal` |
| T89 | Insult or threaten through the name in a request | It is hidden until we want to see it | Tested: `a_strangers_own_name_is_hidden_until_we_want_to_see_it` |
| T90 | Fill a device or a screen as a stranger | Only the first message is fetched | Tested: `a_stranger_cannot_fill_the_device` |
| T91 | Collect names with a false or leaked invite | Our name and picture are given only if we say so, and nicknames never | Tested: `names_are_told_only_if_we_say_so`, `our_name_is_filled_in_and_can_be_left_out`, `a_new_own_name_is_told_only_to_whom_we_choose`, `a_stranger_cannot_be_told_our_name`, `we_can_see_who_knows_which_name`, `a_name_that_was_taken_back_does_not_return_with_a_late_message`, `a_new_own_picture_is_given_only_to_whom_we_choose`, `a_stranger_cannot_get_our_picture`, `we_can_see_who_has_which_picture`, `a_picture_that_was_taken_back_does_not_return_with_a_late_message`, `the_private_picture_is_never_given_to_the_public_account` |
| T92 | Learn the IP address with a link or picture | Nothing in a message is fetched | Tested: `a_link_in_a_message_contacts_nobody` |
| T93 | Put a message into the chat of someone else | The key of the author has to fit the chat | Tested: `a_message_counts_only_in_the_chat_of_its_author`, `nobody_else_can_read_or_pretend` |
| T94 | Learn from an invite how many others there are, or find more in common between two | Numbers are random, and nothing else is shared | Tested: `public_keys_do_not_tell_how_many_were_made`, `two_invites_have_only_the_account_the_relay_and_the_device_in_common` |
| T95 | Two contacts, or a contact and a space, find out that they know the same person | Contacts can. Spaces get separate accounts | Planned: #37 |
| T96 | List or search everyone who uses the app | There is no directory, and mailboxes have random addresses | Not solved: a relay still sees how many mailboxes it has, and nobody has measured what that tells |
| T97 | Fill a mailbox, and see from the free space that we were there | Relays count per day, and the first message that is no request ends an invite | Tested: `a_full_mailbox_does_not_tell_whether_its_owner_was_there`, `an_invite_is_looked_into_only_until_the_first_message` |
| T98 | Introduce two people, and stay in between | It never counts as a check, the app says who introduced them, and comparing codes reveals it | Tested: `a_dishonest_friend_is_found_by_comparing`, `two_people_meet_if_both_agree` |
| T99 | Get someone to mark an impostor as checked, with codes in the chat, an imitated voice or haste | The other code has to be entered, never one from a chat, and a call counts less. People can still lie to the app | Tested: `someone_who_passes_everything_on_is_found_by_comparing`, `a_code_from_a_chat_proves_nothing`, `nothing_can_be_confirmed_without_the_code`, `a_call_counts_less_and_does_not_replace_a_meeting` |
| T100 | Learn from receipts when a contact is there | They come late and together, and can be switched off. With them, a contact still sees that we were there in the last minutes | Tested: `receipts_wait_and_come_together`, `receipts_come_at_irregular_times`, `without_receipts_nothing_is_told_not_even_later`, `receipts_for_one_and_for_many_messages_have_the_same_size` |
| T101 | Learn a place or a camera from the file of a picture | Only the visible pixels are encoded again. What can be seen in them stays | Tested: `nothing_hidden_in_a_photo_is_sent` |
| T102 | Take over a public address, or show other keys there | The address names the account, and the account signs the keys for this mailbox | Tested: `a_relay_cannot_take_over_a_public_address`, `a_relay_cannot_exchange_the_card_at_an_address`, `a_replaced_address_leads_nowhere_and_contacts_stay`, `only_the_owner_of_a_mailbox_puts_up_a_card` |
| T103 | Join a space under a false name, and copy the list of members | Spaces do not exist yet | Planned: #36, #37 |
| T104 | Reach someone who blocked us through a common contact | None. Contacts can always pass things on | Not solved: only people can stop this, and the app must not promise otherwise |
| T105 | Force a contact to write or to reveal others | A checked contact can still act under pressure | Not solved: names and chats are sealed, but whoever unlocks the app shows them |
| T106 | Answer an introduction for someone else, or with the invite of another person | Only who was asked can agree, once, and only with their own invite | Tested: `nobody_can_send_someone_else_to_an_introduction`, `an_agreement_counts_once_and_only_from_who_was_asked` |
| T107 | Fill the screen with suggestions, or introduce people who never accepted us | At most four wait, and both have to be contacts | Tested: `suggestions_cannot_fill_the_screen_or_come_from_strangers` |
| T108 | Flood a public address with requests | 20 requests wait on the device, the others at the relay, which takes 1,000 a day | Tested: `a_public_address_cannot_be_flooded` |
| T109 | Fill a public address with false requests, so that real people are not seen | None. The address can be replaced | Not solved: nobody can tell strangers apart without asking for something that identifies them |
| T110 | Send a request again that was declined | Each request counts once, also after a restart | Tested: `a_first_message_with_reusable_keys_counts_once` |
| T111 | Record requests, and copy the device later | Keys are replaced every week and deleted two days later, or after two weeks if the mailbox cannot be emptied | Tested: `keys_at_a_public_address_change_every_week`, `old_keys_are_deleted_after_two_weeks_at_the_latest`, `withdrawn_reusable_keys_open_nothing_that_was_recorded` |
| T112 | Get into the chat of someone else through the public address | Whoever asks has to sign with their account | Tested: `nobody_gets_into_a_chat_through_the_public_address`, `reusable_keys_start_no_second_session_in_a_chat` |
| T113 | Find out whose private account belongs to a public address | The account is separate, and the app shares no name, code or contact between both. A relay that both use directly can still compare IP addresses and times, and contacts can recognise the relay | Not solved: use a different relay and Tor |
| T114 | Learn something from a public address without being accepted | The address shows the account and the relay, and the card shows when keys were made. A request is not answered | Tested: `a_stranger_gets_nothing_from_a_public_address_before_we_agree` |
| T115 | Show a picture to someone who has not accepted us | Until then, only a request counts | Tested: `strangers_cannot_send_pictures` |
| T116 | Change a picture after it was shown, or put one in the place of a message | What arrived first stays | Tested: `a_picture_cannot_be_exchanged_piece_by_piece`, `a_picture_cannot_take_the_place_of_a_message` |
| T117 | See as a relay that a picture was sent, and how large it is | The content is encrypted like any message, but several large envelopes come in a row | Not solved: always sending the most pieces would make every picture slow |
| T118 | Get at keys and chats with a dangerous picture | Pictures are decoded in a program of their own, which has neither. Only pictures like ours are decoded, and every answer is checked. A picture of a contact is decoded without a tap (ADR-0062), so only accepted contacts can send one, and only the simplest JPEG of at most 512 pixels | Tested: `only_pictures_like_ours_are_decoded`, `a_picture_that_claims_to_be_huge_is_refused`, `damaged_pictures_do_not_stop_the_program`, `a_program_that_crashes_gives_no_picture`, `a_dishonest_answer_is_refused`, `the_program_learns_nothing_from_the_surroundings`, `a_picture_from_a_contact_is_checked_before_it_is_shown`, `pictures_from_people_who_were_not_accepted_are_dropped`, `only_what_our_app_makes_is_a_portrait` |
| T119 | Take over that program on Linux, macOS or Windows, and read or create files, connect, start programs or take memory from there | Linux: before it reads the picture, it gives up these rights: a memory limit, no files and no network (Landlock), and only the system calls that decoding uses (seccomp). macOS: it starts in a sandbox without files, network or programs, and the app stops it when it takes too much memory. Windows: the app starts it inside a job (memory, one process) and an AppContainer with no capabilities, and it checks both before it reads. If it is not locked in, it decodes nothing | Tested: `a_program_that_was_taken_over_cannot_get_out`, `a_program_that_cannot_lock_itself_in_decodes_nothing`, `a_locked_in_program_still_runs`, `a_program_that_takes_too_much_memory_is_stopped` |
| T120 | Block the app with a picture that takes forever, or fill its memory | The program is stopped, and only as much is read as an honest answer can have | Tested: `a_program_that_never_answers_is_stopped`, `a_program_cannot_fill_our_memory` |
| T121 | Keep getting new pictures of someone | A new picture of ours is sent to nobody: each contact gets it only when we give it to them again, strangers and the public account never get it, and we see which picture each contact has (ADR-0062). What they already saved stays with them | Tested: `a_new_own_picture_is_given_only_to_whom_we_choose`, `a_stranger_cannot_get_our_picture`, `the_private_picture_is_never_given_to_the_public_account`, `we_can_see_who_has_which_picture` |
| T122 | Guess from the size of a voice message what was said | One second always takes the same number of bytes, and only whole seconds are sent. The length stays visible | Tested: `the_size_depends_only_on_the_length` |
| T123 | Get at keys and chats with a dangerous recording | Every content of the right length is valid, and a piece cannot change what it belongs to | Tested: `every_content_can_be_played`, `wrong_lengths_are_refused`, `a_recording_cannot_become_a_picture` |
| T124 | Listen while nobody notices that the microphone is on | It is on only after the button was pressed, and off as soon as another chat is open | Tested: `the_microphone_is_never_on_for_a_chat_that_nobody_sees` |
| T125 | Pretend to be someone with an imitated voice | The chat belongs to an account and not to a voice, and people compare codes | Not solved: a voice message from a new contact proves nothing |
| T126 | Change or delete what someone else said | Only the author can, and a changed message says so | Tested: `nobody_can_touch_the_words_of_another`, `a_picture_cannot_be_changed_into_a_text` |
| T127 | Put words next to a message as a reaction | A reaction is one short sign without letters, digits or spaces | Tested: `a_reaction_is_a_sign_and_not_a_text` |
| T128 | Read a deleted message from the disk | The text, the pieces and the notes are erased at once | Tested: `nothing_of_a_message_that_was_taken_back_is_left`, `every_note_is_saved_at_once` |
| T129 | Keep a message that was taken back | None. The other device is asked, and can refuse | Not solved: whoever has read something can keep it, and the app says so |
| T130 | Learn which chats someone pins, mutes, archives or stars | It is sealed on the disk and creates no event | Tested: `nobody_is_told_how_we_keep_our_chats` |
| T131 | Read what someone searched for | There is no index, and the words are erased when the search ends | Tested: `a_word_leads_to_its_message` |
| T132 | Keep a deleted message through a star | The star is erased with the message | Tested: `a_star_does_not_keep_a_message` |
| T133 | Switch the timer off, to keep what the other person writes | Both wishes count, and the shorter one wins | Tested: `nobody_can_make_the_messages_of_another_stay` |
| T134 | Make older messages of someone else disappear | Every message carries its own time, set by its author | Tested: `nobody_can_make_our_older_messages_disappear`, `what_was_written_before_stays` |
| T135 | Read a message from the disk after its time | Text, pieces and the time of writing are erased, and nothing that waits is sent | Tested: `a_message_disappears_on_both_devices_and_disks`, `what_waits_too_long_is_never_sent`, `a_waiting_change_goes_with_its_message` |
| T136 | Hide many messages inside one, to exhaust a device | Only what is shown in a chat fits inside, and only once | Tested: `nothing_else_fits_inside` |
| T137 | Keep a disappearing message with a changed app or a photograph | None. The other device is asked, and can refuse | Not solved: whoever has read something can keep it, and the app says so |
| T138 | Open something a second time, by stopping the app or going back | It is erased from the disk before it is shown | Tested: `it_opens_once_and_never_again`, `it_does_not_come_back`, `a_picture_is_seen_once_and_then_gone` |
| T139 | Find it on the device of its author | The author keeps no copy that can be read | Tested: `its_author_keeps_no_copy` |
| T140 | Say that our own picture opens once, so that we lose it | Only what someone sent can be limited by them | Tested: `nobody_can_limit_what_we_sent` |
| T141 | Learn when someone looked at a picture | Opening sends nothing | Tested: `nobody_is_told_that_it_was_opened` |
| T142 | Photograph the screen, or use an app that keeps it | None. The other device is asked, and can refuse | Not solved: the app says so before sending |
| T143 | Learn from a forwarded message whom we know | It says only that we did not write it. The ID and the time are new, and what it answers is left out | Tested: `nobody_learns_from_whom_it_is`, `an_answer_is_forwarded_without_what_it_answers` |
| T144 | Change the words of someone else while passing them on | A forwarded text cannot be changed later. | Tested: `forwarded_words_cannot_be_changed` |
| T145 | Keep a disappearing message by forwarding it | It cannot be forwarded, and neither can what opens once | Tested: `what_should_not_stay_is_not_forwarded` |
| T146 | Find out that a private and a public account belong together, because both forward the same | Forwarding stays inside one account | Tested: `forwarding_stays_inside_one_account` |
| T147 | Leave out the mark, invent a forwarded message, or copy a text by hand | None. The mark is what the app of the sender says | Not solved: nobody can prove who wrote something without naming them |
| T148 | Learn from a map service where people meet | The app loads no map and starts no other program | Tested: `a_place_is_shared` |
| T149 | Find a home through a position that says more than people think | Five decimals at most, and the form says how exact that is | Tested: `a_position_is_not_more_exact_than_a_metre` |
| T150 | Hide something in a place that the card does not show | Then it is shown as a text | Tested: `a_card_hides_nothing` |
| T151 | Pass on a contact who does not want that | Both people are asked first | Tested: `a_contact_is_shared_only_by_asking_both` |
| T152 | Send someone to a wrong place, or say that we are where we are not | None. A place is what someone typed | Not solved: the app cannot know who is where |
| T153 | Find keys and chats in the memory of a locked app | They are dropped at once, and not after the last request | Tested: `keys_leave_the_memory_while_a_request_is_on_its_way`, `a_locked_app_shows_and_keeps_nothing` |
| T154 | Read messages in the list over someone's shoulder | The list can leave them out | Tested: `the_list_can_leave_out_what_was_written` |
| T155 | Add a device or see the recovery phrase on an unlocked device | Both do not exist yet. They need the passphrase again | Planned: #103 |
| T156 | Photograph the screen, or record it with another program | Screenshots and screen sharing leave the window out on Windows and macOS (T180) | Not solved: the app cannot stop a camera, a program with the rights of the person, macOS 15 or later, or Linux |
| T157 | Read parts of keys from freed or swapped memory | Keys are not overwritten everywhere | Not solved: the system can keep old copies, so a locked app protects less than a computer that is switched off |
| T159 | Pretend to be another contact by copying their picture | Our name for them, the check and the ring in the colour of their identity stay around the picture (ADR-0062) | Not solved: a picture that was encoded again cannot be told from the original |
| T180 | Take a screenshot, record the screen or share it, also by the system (Windows Recall) | The window is left out on Windows and macOS from the start, until the person allows it; the app says that a camera still sees it | Tested: `the_window_is_hidden_from_screenshots_before_it_is_shown`, `a_locked_app_hides_the_window_again`, `screenshots_can_be_allowed`, `older_choices_keep_the_window_out_of_screenshots` |
| T167 | Open the chats as a person or a program with the same computer account, when the keychain opens them | Off unless the person turns it on with the passphrase. The switch warns. After a lock, only the passphrase opens the chats | Not solved: accepted, opt-in and warned (ADR-0070). On Windows and Linux, every program of the account can read the entry without a question |
| T168 | Open the chats with a copy of the disk and a copy of the keychain | The slot is tied to the key file and its passphrase, and needs the file and the entry together. A new passphrase or turning it off makes old copies useless for the current key file | Not solved: accepted, opt-in and warned (ADR-0070). Tests: `a_wrong_key_another_file_or_a_damaged_slot_open_nothing`, `a_slot_from_before_a_passphrase_change_opens_nothing` |
| T169 | Make the app read the keychain after it locked | The keychain is read only when the app starts | Tested: `a_locked_app_never_reads_the_keychain` |
| T166 | Open the chats with an old copy of the key file and a passphrase that was changed | Every chat gets a new key, and the chats move to a new database. Old blocks on the disk survive (ADR-0059) | Tested: `an_old_key_file_opens_nothing_after_a_new_passphrase`, `a_power_failure_during_a_change_keeps_everything_under_one_passphrase` |
| T188 | Learn from an update who else got it | Each contact gets a copy of their own, with nothing about the others in it | Tested: `no_copy_says_who_else_got_it`, `an_update_reaches_the_chosen_and_nobody_else` |
| T189 | Match the copies of one update by their IDs | Every copy, and every piece of its picture, has new IDs | Tested: `no_copy_says_who_else_got_it` |
| T190 | Link the recipients of an update by when envelopes reach their mailboxes | Each copy leaves after its own random wait of 1 to 5 minutes | Not solved: a relay that watches for longer can still link mailboxes that often get envelopes in the same minutes. The wait (`copies_leave_at_their_own_random_times`) only makes it harder |
| T191 | Keep an update longer with a false time of writing | It ends a day after it arrived at the latest | Tested: `it_ends_a_day_after_it_arrived_even_if_the_author_says_later` |
| T192 | Send updates before being accepted | They are dropped, and such a contact cannot be chosen | Tested: `whoever_was_not_accepted_cannot_get_or_send_updates` |
| T193 | Learn who looked at an update | Nothing is sent when it is shown. Only "delivered", if allowed, as for messages | Tested: `looking_at_an_update_sends_nothing`, `the_author_sees_how_many_got_it_and_never_who_looked` |
| T194 | Keep an update by forwarding, answering or changing it | Each is refused, also when it arrives | Tested: `an_update_cannot_be_forwarded_answered_reacted_to_or_changed`, `a_forged_change_or_reaction_to_an_update_changes_nothing` |

## Starting from an invite

| ID | Attack | Defence | State |
|---|---|---|---|
| T200 | Collect the IP addresses of newcomers at a relay that invites pass on | Before the account exists, a note says whose relay it is, and that it sees the IP address unless it has an onion address. An onion relay means Tor | Tested: `a_newcomer_starts_from_an_invite_without_a_relay` |
| T201 | Become the one relay of a whole circle of friends, to watch or block it | No relay is built in, and typing another relay stays one press away. Changing the relay later is not possible yet | Planned: #116 |
| T202 | Compare at one shared relay when both sides of a chat drop off and fetch | Sealed twice and separate mailboxes (T63). Times are not hidden yet (T75) | Planned: #113 |
| T203 | Leave a half-made account behind with a damaged or expired invite | The invite is tried before anything is saved | Tested: `a_damaged_or_expired_invite_creates_no_account` |
| T204 | Send someone an invite to a relay that the attacker runs | The note names whose relay it is. The relay learns addresses and times, never content | Not solved: whoever we trust with an invite also chooses our first relay |

## Groups

Rules tested here means the exam in `tests/groups`, on the model of `docs/specs/2026-12-31-group-membership-rules.md`. The
group code that uses these rules comes with #35 and #36.

| ID | Attack | Defence | State |
|---|---|---|---|
| T160 | Send different messages to different members | Each message names the last ones its author saw, and the others see a note | Planned: #35 |
| T161 | Put someone into a group without asking | People are invited and agree first | Planned: #35 |
| T162 | Remove a member and have them add others during a split | Removal wins, and additions by a removed member do not count | Rules tested: `removal_wins_after_a_split`, `two_who_remove_each_other_are_both_removed`, `a_removal_beats_a_promotion_at_the_same_time`, `only_a_re_add_after_the_removal_brings_someone_back` |
| T163 | Take over a group by removing the other owners | Removing an owner needs two other owners | Rules tested: `removing_an_owner_needs_two_other_owners`, `every_client_checks_every_change_to_the_members` |
| T164 | Learn who belongs to a group from the files they fetch | Separate IDs and keys for each member, unused IDs, another relay over Tor | Not solved: a relay still sees how often and when a file is fetched |
| T165 | Learn from how often we look, when we were active or whom we wrote to | Only the mailbox that got an envelope speeds up. Writing, opening or reading speeds up no look. Pauses vary by chance (ADR-0057) | Tested: `only_the_mailbox_with_an_envelope_speeds_up`, `nothing_that_ana_does_speeds_up_her_looks`, `private_pauses_vary_by_chance_at_every_step` |
| T181 | A relay or a contact's device passes on keys of a device that the account does not list, to join a chat | A device invite counts only if its keys belong to a device in the signed list of the account it claims, whoever passed it on, and only the lower identity starts | Rules tested: `an_invite_with_keys_of_a_device_that_is_not_listed_is_refused`, `an_event_from_a_device_that_is_not_listed_is_not_shown` |
| T182 | A relay delivers a copy to the wrong device | Each copy is sealed for the session of one listed device, and a mailbox opens only what its own device sent. A test needs real sessions, which the test bed's plain crypto does not have | Planned: #103 |
| T183 | A device that is not ours changes or deletes our chats: a contact's device, or one that our list does not name, sends read, settings or deleted-chat events | Only events from our own listed devices change the state of a chat. Anything else is counted as unreadable and not applied. A deleted chat is remembered for 90 days, so that an older "contact added" or setting does not bring it back | Rules tested: `chats_change_only_through_our_own_listed_devices`, `a_deleted_chat_is_gone_on_every_device_and_an_offline_one_does_not_bring_it_back` |
| T184 | Keep reading a group after being removed | A removed member gets no copy of later texts; members see who has not yet seen the removal | Rules tested: `a_removed_member_reads_nothing_sent_after_the_removal`, `a_member_removed_while_away_is_not_heard_and_learns_it` |
| T185 | Sign a change after being removed that refers to the state before | A change that a removal had not seen is void | Rules tested: `a_backdated_change_by_a_removed_admin_is_void` |
| T186 | Steal one owner device, make two puppet owners and remove the real ones | Making an owner needs two owners when there are two or more | Rules tested: `one_owner_alone_cannot_make_puppet_owners` |
| T187 | Forge, change or send again a change to the members | Every signature and every right is checked against what the change had seen; a change counts once | Rules tested: `forged_changed_and_replayed_changes_are_refused` |

## Calls

| ID | Attack | Defence | State |
|---|---|---|---|
| T170 | Ring someone who never accepted us, or who did not allow calls | Offers from anyone else are dropped, and nothing is shown | Tested: `someone_who_is_not_a_contact_cannot_ring`, `calls_with_a_contact_are_off_until_allowed`, `a_stranger_cannot_ring`, `calls_are_off_until_allowed` |
| T171 | Ring to find out whether someone's device is there | Ringing and declining send nothing back | Tested: `ringing_and_declining_send_nothing_back`, `an_old_offer_does_not_ring`, `ringing_tells_the_caller_nothing` |
| T172 | Recognise words from the sizes and times of encrypted frames | Every frame has one size and leaves at one pace, also in silence | Rules tested: `silence_and_speech_look_the_same` |
| T173 | Play an old frame again, or change one on the way | A sealed counter, played only if newer | Rules tested: `an_old_or_changed_frame_is_refused`, `a_changed_frame_or_counter_is_refused` |
| T174 | Reflect our own frames back to us | One key for each direction | Rules tested: `each_direction_has_its_own_key` |
| T175 | Keep a meeting token to join a later call | Tokens work once and expire after 5 minutes; the relay limits size, pace, length and number of calls | Rules tested: `a_token_works_once`, `a_token_expires_after_five_minutes_without_an_answer`, `a_call_cannot_go_faster_than_the_pace` |
| T176 | Learn the IP address of the other side | Calls only through Tor to the onion relay, never a weaker route | Tested: `a_call_never_leaves_tor`, `a_call_waits_instead_of_using_a_weaker_route` |
| T177 | See that a call happens, when, and how long | None. The relay sees it, also through Tor | Not solved: the constant size hides words, not the length of a call |
| T178 | Match the two sides of a call by watching the whole network | None. That needs a mixnet with more delay | Not solved: out of scope of ADR-0069 |
