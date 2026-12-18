# ADR 0001 – License: GPL-3.0-or-later

## Context
eMule and aMule are licensed "GPL version 2, or (at your option) any later
version". openmule ports protocol logic, constants and formulas from them, so
it is a derivative work and must be GPL-compatible. The choice is between
GPL-2.0-or-later and GPL-3.0-or-later.

## Decision
**GPL-3.0-or-later.**

1. Upstream's "or any later version" clause allows it.
2. The Rust ecosystem is mostly MIT/Apache-2.0. Apache-2.0 is incompatible
   with GPL-2.0-only and its compatibility with GPLv2-or-later binaries is
   only achieved by effectively choosing GPLv3 anyway. Declaring GPLv3 makes
   the shipped binaries' license honest and simple.
3. GPLv3 adds an explicit patent grant and anti-tivoization terms, both
   desirable for a P2P client.
4. Candidate UI/runtime dependencies (e.g. Slint's community license, MPL/
   LGPL libraries) are all GPLv3-compatible.

## Consequences
- Every source file carries `SPDX-License-Identifier: GPL-3.0-or-later`
  (to be added with the first public release) and the workspace `license`
  field says so.
- Code cannot flow back verbatim into upstream eMule/aMule unless its
  authors relicense it (upstream is v2-or-later, so v3 code cannot be
  merged there). Contributions meant for upstream should be written there.
- Dependencies must be GPLv3-compatible (`cargo deny` check planned).

## Alternatives
- **GPL-2.0-or-later**: maximum upstream compatibility, but forbids
  Apache-2.0-only dependencies in practice and leaves the effective license
  of binaries murky.
- **Permissive (MIT/Apache)**: impossible as long as logic is ported from GPL code.

*Status: accepted; flagged to the owner for confirmation before the first public release.*
