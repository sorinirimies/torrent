# Swarmline

A native BitTorrent protocol library in [Blood](https://github.com/anomalyco/blood).

**Status:** repository scaffold only. No protocol support yet.

## Development

Use the official Blood compiler. This scaffold was verified with Blood 0.0.29 on Linux x86-64. Blood is pre-alpha; compiler and standard library APIs may change.

```sh
blood check
blood lint
```

## Planned milestones

1. BitTorrent v1 metainfo (BEP 3): bounded bencode parsing, raw `info` hashing, and peer-wire codecs.
2. Working v1 transfers: tracker discovery, TCP peer sessions, verified piece storage, and seeding. Verify against an independent client.
3. Magnet metadata exchange, DHT, peer exchange, and BitTorrent v2/hybrid support. Track supported BEPs explicitly.
