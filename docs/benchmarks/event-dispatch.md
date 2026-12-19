# Event dispatch

Measured 2026-12-19 on the Mac, release build, with every catalog plugin started:

```bash
cargo test --release -p astral-core --test core plugin_start_costs -- --ignored --nocapture
```

## Subscriber checks

Each plugin keeps a bitset of the events it subscribes to (`Plugin::event_mask`). The host keeps the union of those bitsets in one atomic. An event nobody listens to now returns before the host lock is taken. Otherwise only the plugins whose bit is set are visited.

| check | with the bitset | scanning every plugin's callbacks, as before |
| --- | --- | --- |
| `share.receive`, no subscriber | 1 ns | 442 ns |
| `message.create`, 2 subscribers | 93 ns | 265 ns |
| `gateway`, 29 subscribers | 86 ns | 144 ns |

## Message frames

`MESSAGE_CREATE` and `MESSAGE_UPDATE` frames that no plugin takes as raw gateway events, and that don't mention the signed-in user, skip the full parse. sonic-rs `get_many` reads the 11 fields astral needs, and the frame isn't read at all when nothing listens to `message.create` or `message.filter`. A filtered message is parsed whole, because the rewritten frame needs every field.

| a 1,378-byte `MESSAGE_CREATE` | time |
| --- | --- |
| through the gateway hook, no plugin running | 1.1 µs |
| `serde_json` parse of the whole frame, which the old path did for every message | 9.8 µs |
| through the gateway hook with the catalog's 29 gateway subscribers | 271 µs, almost all of it their Lua |
