# ardios-sync-link

Carries Ardios sync between your own devices with no company in the middle. One side serves a folder of sealed sync
files, the other, a phone or another computer, reads and writes it. The same server runs in two places:

- **My computer**: the desktop app serves its sync folder while it runs.
- **Own server**: `ardios-sync-server` runs in Docker on a NAS, a home computer or a VPS.

## What protects what

| Threat | What stops it |
| --- | --- |
| The server, its disk or its backups are read | Every file is sealed with AES-256-GCM before it leaves a device (`packages/sync/sync.md`). The server never gets the key. |
| Someone listens on the network, or runs the relay | QUIC with TLS 1.3 between the two devices, with X25519MLKEM768 preferred. A relay forwards packets it can't open. |
| A fake server | The server's public key is in the invitation. A connection to any other key fails. |
| A stranger connects | Only device keys the owner approved are served. Others are cut off before they can ask for anything. |
| Someone photographs the invitation | It has a 256-bit token that works once, for 2 minutes. The owner also compares a 6-digit code taken from that very connection, then approves. Five wrong tokens close the invitation. |
| Something clicks Approve while the owner is away | Approving always asks for Touch ID, Windows Hello or the password. A check made a moment ago for the recovery phrase doesn't count, and approving doesn't unlock the phrase. |
| A lost phone | Removing it closes its connections at once and refuses its key. It keeps what it had already synced, and it still knows the recovery phrase, so start a new phrase if the phone was unlocked. |
| An approved device turns bad | It can only name files in the sealed layout, can't replace a file, can't remove a folder and can't leave the served folder, also not through links. It can delete sealed files; the other devices keep their own copies. |
| Someone floods the server | Requests, bodies, waits, streams, pairings and storage are all bounded, and an unproven address gets back at most three times what it sent. |

What still shows: the relay and the network see both IP addresses, times and amounts of data. The server also sees device
names, and how many files there are and how big.

`Reach::Anywhere` uses the public relays of number 0, who make iroh, to find a path between two networks and to carry
sealed traffic when no direct path opens. `Reach::Through` uses your own relays and `Reach::Nearby` uses none.

## Run your own server

```sh
docker compose -f crates/ardios-sync-link/compose.yaml up -d --build
docker exec -it ardios-sync ardios-sync-server invite
```

Scan the code in Ardios on a phone, or paste it in Settings › General › Sync › Your own server on a computer. Compare the 6 digits, type `yes`. `devices` lists devices and `remove <id>` cuts one off.

| Variable | Default | Meaning |
| --- | --- | --- |
| `ARDIOS_SYNC_DATA` | `/data` | Where the key, the device list and the sealed files are. Back it up. |
| `ARDIOS_SYNC_PORT` | `4717` | The UDP port. |
| `ARDIOS_SYNC_PUBLIC` | none | The addresses the outside sees, such as `203.0.113.7:4717`. Set it on a VPS for the fastest path. |
| `ARDIOS_SYNC_QUOTA_GB` | `20` | The most the sealed files may take. |
| `ARDIOS_SYNC_RELAY` | `default` | `default`, `off`, or your own relays as `https://` URLs with commas. |

A container's port is closed to devices on other networks unless you open it or leave the relay on. You never have to
open a port on your router: with the relay on, both sides dial out.

## Choices that look like mistakes

- The server never asks a client to prove its address with a QUIC retry. A phone knocks by every path at once (Wi-Fi, VPN,
  relay), the proof is tied to one of them, and more than half the connections failed.
- Segmentation offload is off. Some Android networks refuse it, which cost the first packets and a second on every connection.
- An invitation is written two ways. The picture holds the short one (`ARDIOS-LINK:2:`, packed bytes and the four most
  useful addresses), because a computer with many IPv6 addresses made a picture phones couldn't read. Copy Code still gives
  the long one (`ardios-link:1:`), so 0.4.1-nightly.1 can paste it. A device reads both.
