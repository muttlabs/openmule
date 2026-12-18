# UX principles and common tasks

eMule and aMule can do almost everything, but common tasks often take
expert knowledge: ports, LowID, server lists, `nodes.dat`, IP filters,
categories. openmule keeps every capability and makes the **common path
simple** for newcomers, without slowing veterans down.

## Principles

1. **Works out of the box.** A first start with no configuration ends with
   the client connected, both networks up, ports checked and sensible limits
   set. Every default is chosen for the typical user.
2. **Task first, settings second.** Users say what they want ("download this
   link", "share this folder", "why is this stuck?") and openmule handles
   the steps. Settings exist to change defaults, not as a precondition.
3. **Progressive disclosure, never removal.** Each view has a simple surface
   with an "Advanced" layer behind it. Veterans find every eMule/aMule knob
   (columns, per-file priorities, server management, Kad internals) one click
   away, and can make the advanced layer the default.
4. **Plain language first, technical term second.** "You can't receive
   connections (LowID)", "Open ports on the router automatically (UPnP)".
   Newcomers understand it, and veterans still recognize the terms they know.
5. **Explain, then offer the fix.** Problems come with a diagnosis in one
   sentence and a button that fixes them, or exact instructions. Automatic
   decisions are visible and can be overridden ("Category set to Films
   because it's a video; change").
6. **Undo over confirm.** Most actions run immediately and offer undo
   (removing a download keeps the part files for a while). Confirmation
   dialogs are reserved for real data loss.
7. **Fast for experts.** Keyboard shortcuts everywhere, a command palette
   (⌘K / Ctrl+K), multi-select bulk actions, a density setting (compact rows
   like eMule), saved column sets.
8. **Same simplicity everywhere.** The simple tasks are engine/API operations,
   not UI tricks. The web UI, the remote GUI, the CLI and the MCP server get
   them for free (for example, "add any link" and "diagnose download"
   endpoints).

## Common tasks

| Task | eMule/aMule today | openmule |
|---|---|---|
| First start | Wizard asks for ports and nick; user hunts for `server.met`/`nodes.dat`; LowID is a mystery | Automatic: bundled trusted server list and Kad bootstrap, UPnP/PCP mapping, live port test, upload limit from a quick line test. Ends with a "you're ready" summary and fixes for anything that failed |
| Coming from eMule/aMule | Manual copy of config/temp folders | Detects existing installs and imports downloads (part files), credits, Kad contacts, servers, categories and shared folders in one step |
| Add a download | Paste into a dedicated dialog | Paste anywhere (⌘V), drag and drop, browser `ed2k://`/magnet handler, clipboard detection (opt-in); category and folder chosen by file type, shown and changeable |
| Search | Choose the network, type and method first; fakes everywhere | One box searching all networks at once; results merged by hash, ranked by trust, likely fakes hidden behind "show hidden"; "already have it" markers; one-click download |
| "Why is it slow/stuck?" | Read the source list, interpret colors | **Diagnosis** per download in plain language: "No one online has part 12; Kad will keep looking", "Queued at 14 sources, about 40 min wait", "You're LowID: only 30% of sources can reach you. Fix it" |
| Fix LowID | Forum guides | Guided fix: UPnP/PCP retry, a port test, router-specific forwarding instructions, a VPN/port-forward hint, re-test button |
| Share files | Shared folders dialog; risky to share the home folder | Drag a folder in; private file types (documents, keys, wallets, configs) excluded by default; warnings for home or system folders; progress while hashing |
| Bandwidth | Numeric limits in KB/s | Presets ("Use all", "Keep my connection usable", "Night mode"), limits in Mbit/s or MB/s, optional schedule; exact numbers in Advanced |
| Servers and Kad | Manual list maintenance, fake servers | Self-maintained server list from trusted sources, fake server detection, automatic Kad bootstrap; manual management stays in Advanced |
| IP filter | Download `ipfilter.dat` manually | One toggle with auto-updating list sources (HTTPS only) |
| When a download finishes | Appears in Incoming | Notification with Open / Show in folder; optional rules (move by category, rename template) |
| Remote access (server use) | Configure web server, password, ports | One toggle; pairing with a QR code for phone/remote GUI; secure defaults (ADR 0005) |
| Priorities | Manual per file | Auto by default (rarity, completion, release); manual override per file |
| Updates | Manual | Automatic or notify-only; `openmuled` follows the container tag |

## Measuring it

- Usability tests at M4 with two groups: veteran eMule/aMule users and
  newcomers who have never used eD2K. Each group gets the same tasks (first
  download, fix LowID, share a folder, find out why a download is stuck).
- Targets: newcomers finish the first download without help; veterans find
  every setting they used before in under 30 seconds (with ⌘K).
