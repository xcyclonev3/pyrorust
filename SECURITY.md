# Security policy

## Supported versions

pyrorust is used from its main branch: security fixes go there.

## Reporting a vulnerability

Please report vulnerabilities privately, through
[GitHub's private vulnerability reporting](https://github.com/xcyclonev3/pyrorust/security/advisories/new),
not in a public issue. Include what is affected, how to reproduce it, and its impact.

You will get an answer within a week. Once the fix is on main, the advisory is published.

## Scope

Of most interest are issues where data from the network or from other Telegram users can:

- crash a client, or make it use unbounded memory or CPU;
- get around the checks of the MTProto protocol (message keys, message ids, Diffie-Hellman
  parameters);
- read or change session data, such as the auth key.

Session files and session strings give full access to their account: a program that leaks them is
outside pyrorust's control, but a way for pyrorust itself to leak them is in scope.
