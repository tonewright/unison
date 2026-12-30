# Reporting a security issue

This policy covers `main` and the latest tagged release.

## Report privately

1. Open [Unison security](https://github.com/tonewright/unison/security).
   If **Report a vulnerability** is available, follow
   [GitHub's private reporting instructions](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).
2. Otherwise, contact a maintainer privately. If you have no direct contact
   and can safely make a visible request, open the
   [issue form](https://github.com/tonewright/unison/issues/new?template=issue.yml&title=Private%20contact%20request)
   to ask for a private contact. The request and your username are visible to everyone who
   can read the repository. Wait for a private channel before sharing details.
   In the issue form, choose **Other** and write only “Please provide a private way to contact a maintainer.”

## What to include

Include the commit, Rust version, target platform, affected API, observed
impact and a minimal synthetic example. Remove credentials, machine paths,
personal data and original assets. Keep sensitive details out of issues,
pull requests and build logs.

Maintainers should reproduce the issue privately, agree on a fix and
regression test, and coordinate updates with affected consumers.
