# Security policy

openmule talks to strangers on the internet by design, so we take security reports
seriously and are grateful for them.

## Supported versions

Security fixes go into the latest release. openmule is pre-1.0, so older versions are not
patched; please update.

## Reporting a vulnerability

Please **do not open a public issue**. Instead, report it privately through GitHub:
**Security → Report a vulnerability** on this repository
([direct link](https://github.com/muttlabs/openmule/security/advisories/new)). If that is
not possible, write to **info@muttlabs.io**.

Include what you found, how to reproduce it, and the version and system you tested. We aim
to acknowledge reports within a week, keep you updated while we work on a fix, and credit
you in the release notes unless you prefer otherwise.

## Scope

Examples of what we want to hear about:

- crashes, hangs or unbounded memory use caused by data from the network or from imported
  files (eMule/aMule `.met` files, collections, links);
- ways to read, write or delete files outside the folders openmule is meant to use;
- bypasses of API authentication or of access-token scopes;
- problems with update signing or the update download.

Reports about the eD2K and Kad protocols themselves (for example, that peers can see your
IP address, or that obfuscation is not strong encryption) are known limitations of those
networks rather than vulnerabilities in openmule.
