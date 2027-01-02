# torrent-blood

Native Blood library. Consult the [shared roadmap](../ROADMAP.md) for parity and Humbra integration.

## Blood capability matrix

| Namespace | Implemented |
| --- | --- |
| `torrent.bencode` | Bounded canonical decoding with raw byte spans; integer, string, list, and dictionary encoding |
| `torrent.metainfo` | BEP 3 single- and multi-file metainfo, exact raw `info` SHA-1, piece and path checks |
| `torrent.peer_wire` | Incremental BEP 3 handshakes, keepalives, and message IDs 0–8 |
| `torrent.peer_stream`, `torrent.transport` | TCP framing, swarm handshake validation, bounded reads and writes |
| `torrent.session` | Fetch or serve one verified v1 piece, or download and seed an in-memory v1 torrent (up to 64 MiB) over one directly connected, handshaken peer stream |
| `torrent.tracker` | HTTP announce query and compact response codecs; live BEP 15 UDP connect and announce against a resolved endpoint; IPv4 and IPv6 peer decoding |
| `torrent.download` | Convert compact tracker peers to socket addresses and download through a bounded list of caller-approved peers, with sequential failover that retains the verified piece prefix across connections |
| `torrent.magnet` | Magnet URI parsing for v1 and v2 topics, names, and tracker URLs |
| `torrent.piece` | Single-piece block scheduling, reassembly, and SHA-1 verification |
| `torrent.storage` | Verify a v1 piece and map it to byte ranges across files; caller owns filesystem I/O |

Not yet implemented: live HTTP(S) tracker support, UDP retry and reannounce scheduling, automatic tracker selection and endpoint policy, a multi-peer swarm scheduler, safe filesystem storage, independent-client interoperability verification, DHT, peer exchange, metadata exchange, or v2/hybrid transfers. Parsing v2 magnet topics does not imply v2 protocol support. HTTP tracker decoding currently requires canonical bencode and compact peers.

TCP callers provide Blood's `Net` and `Tasks` services and must discard sockets after failed framed I/O. Timeout behavior depends on concurrent task execution and is not a hard deadline under task-pool exhaustion. Metainfo path screening does not replace filesystem containment or target-specific collision checks. SHA-1 is used for v1 protocol compatibility, not authentication. Independent client interoperability has not been verified.

## Install

```sh
blood pkg add https://github.com/sorinirimies/torrent --branch=main --path=blood --name=torrent_blood --caps=Net,Scheduler
```

Blood 0.0.29 restricts fetched dependency names to lowercase letters, digits, and underscores, so the manifest and dependency identifier use `torrent_blood`. Public source namespaces remain `torrent.*`. Run the install command against a branch that contains the split layout.

The capability grant is required to type-check the transport module when installed as a dependency.

## Develop

From `blood/`, run `blood check`, `blood lint`, and `blood test`. The native test runner builds and executes the library through its callers; no C ABI is exported. Shared fixture tests read `../fixtures/` from the checkout. From the repository root, `just check-blood` adds release and guard lanes; `just fuzz-blood` reports VM fuzz edges and `just asan-blood` runs the native sanitizer suite. These are not source-line coverage figures.
