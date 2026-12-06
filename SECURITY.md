# Security policy

## Supported versions

Security fixes go into the latest release of pyrorust. Before 1.0.0, that is the latest 0.x
minor release.

## Reporting a vulnerability

Please report vulnerabilities privately, through
[GitHub's private vulnerability reporting](https://github.com/xcyclonev3/pyrorust/security/advisories/new),
not in a public issue. Include what is affected, how to reproduce it, and its impact.

You will get an answer within a week. Once a fix is released, the advisory is published, and
sent to the [RustSec advisory database](https://rustsec.org) when it affects the published
crates.

## Scope

Of most interest are issues where data from the network or from other Telegram users can:

- crash a client, or make it use unbounded memory or CPU;
- get around the checks of the MTProto protocol (message keys, message ids, Diffie-Hellman
  parameters);
- read or change session data, such as the auth key.

Session files and session strings give full access to their account: a program that leaks them is
outside pyrorust's control, but a way for pyrorust itself to leak them is in scope.
