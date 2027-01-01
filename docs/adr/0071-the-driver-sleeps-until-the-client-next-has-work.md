# 0071. The driver sleeps until the client next has work

- **Status:** Accepted
- **Date:** 2027-01-01
- **Enforced by:** `an_idle_device_sleeps_until_it_has_work`, `a_due_look_leaves_at_its_moment`,
  `a_command_wakes_the_device_at_once`, `a_dropped_device_stops_sleeping_at_once`,
  `a_failed_save_is_tried_again_without_spinning`

## Context

The driver that runs a client in the desktop app and the command line woke every 50 ms to ask `Client::due` for
work: about 1,728,000 wake-ups a day for each account, also when nothing was due for minutes. Since ADR-0057, an idle
contact needs about 1,440 looks a day in fast mode, so almost every wake-up found nothing. Laptops and phones pay for
each wake-up with battery. `Client::next_due` (#233) names the first moment at which `due` may have work. It may be
early, never late, and is asked again after `due`, a command or an answer.

## Decision

- The background work of the driver sleeps until the moment that `next_due` names, at least 50 ms and at most 30 s.
  With nothing due, it sleeps 30 s.
- A command from the app, an answer, a read of a picture and the drop of the device wake it at once. After each wake
  it asks `next_due` again, and runs `due` at once if that moment has come. The app reads the chats through the same
  calls many times a second, so a wake that changed nothing costs only that question. A drop ends the background
  work within one wake.
- While changes are not saved, it tries again every 50 ms, as before. A moment in the past does not make it spin:
  50 ms is the shortest sleep.
- `due` only sends what is due, so waking never sends a look early, and a command does not line up the looks of
  several mailboxes (T75, ADR-0057). Looks that fell due in the same 50 ms now leave at their own moments.
- Nothing changes in the client, the message format, relays or the pauses of ADR-0057.

## Consequences

- An idle account wakes about once per due moment, at most every 30 s, instead of 20 times a second.
- The sleep uses the monotonic clock of the system, and `next_due` the wall clock. A clock that jumps, or a computer
  that was asleep, can make work up to 30 s late. Looks that fell due while the computer slept still leave together
  when it wakes, as before (T75, #113).
- Systems delay timers of background programs to save power (timer coalescing, App Nap). A mobile driver will need
  the scheduler of the system, not a thread.

## Alternatives

- **Keep the 50 ms tick.** Rejected: it costs battery and gains nothing, because `due` has nothing to do.
- **Sleep without an upper limit.** Rejected, because a wrong `next_due` or a clock jump could delay work for
  minutes.
- **A longer tick, for example 1 s.** Rejected: messages that someone writes would leave later, and idle wake-ups
  would still be many.
