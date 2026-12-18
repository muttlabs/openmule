# ADR 0006 – Data files: upstream-compatible formats, TOML config, no database (yet)

## Decision
- Persist protocol state in the **same formats eMule/aMule use**
  (`server.met`, `known.met`, `known2_64.met`, `*.part.met`, `clients.met`,
  `nodes.dat`, `ipfilter.dat`). Users can point openmule at an existing
  eMule/aMule temp folder and continue downloads, keep their credits and
  Kad contacts; tools around these formats keep working.
- Writes are atomic (write temp → fsync → rename) with `.bak` copies, as
  eMule does for part.met.
- Settings in a human-editable **`openmule.toml`** (+ importer for
  `preferences.ini` / `amule.conf`).
- New openmule-only state (search history, statistics history, UI layout)
  starts as small JSON/TOML files. A database (SQLite or redb) is only
  introduced when a feature needs queries — recorded in a new ADR.

## Consequences
Smooth migration from upstream; formats are well understood and already
implemented with tests. Met files are rewritten whole, which is fine at their
typical sizes (≤ a few MB).
