# End-to-end tests

## Purpose

Whole conversations between people, through real encryption and real relay code.

## Public interface

`World` simulates people, relays, a bad network and time. A test reads like a story:

```rust
let mut world = World::new(seed, Conditions::POOR);
let relay = world.add_relay();
let (ana, ben) = (world.add_person("Ana", relay), world.add_person("Ben", relay));
world.introduce(ana, ben);
world.write(ana, ben, "hello");
world.run_until("Ben has it", |world| world.received(ben, ana) == ["hello"]);
```

| To | Use |
|---|---|
| Wait for something | `run_until`. Never a fixed time, except to show that nothing happens (`run_for`) |
| Break the network | `network.set_conditions`, `network.split`, `network.heal` |
| Take a route away, or go offline | `set_routes` |
| Restart a relay without its memory | `restart_relay` |
| See everything an observer sees | `wire` |
| Step through quiet time one step at a time | `set_jumps(false)`. Skipping it changes nothing but the speed |

## Rules

- Everything follows from the seed. A failure names it, and prints the last network events. Repeat it with
  `ALKANET_SEED=<seed> cargo test --package e2e-tests <test>`.
- A new kind of failure in the real world becomes a scenario here first.
- Simulated days take milliseconds. Tests that need real processes stay few.

## Tests

`cargo test --package e2e-tests`
