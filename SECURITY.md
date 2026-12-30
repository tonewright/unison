# Reporting a security issue

This policy covers `main` and the latest tagged release.

## Report privately

On the [Security page](https://github.com/tonewright/unison/security), choose **Report a vulnerability**.
If the button is unavailable, follow
[Tonewright’s reporting instructions](https://github.com/tonewright/.github/blob/main/SECURITY.md) to request a private contact.

## What to include

Include the commit, Rust version, target platform, affected API, observed
impact and a minimal synthetic example. Remove credentials, machine paths,
personal data and original assets. Keep sensitive details out of issues,
pull requests and build logs.

Maintainers should reproduce the issue privately, agree on a fix and
regression test, and coordinate updates with affected consumers.
