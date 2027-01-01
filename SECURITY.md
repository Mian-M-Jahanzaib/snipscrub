# Security

SnipScrub exists to stop leaks, so a leak that it causes is the most serious bug it can have:

- covered text that can still be read or recovered from the output image
- the original, unredacted image being saved, cached or sent anywhere

If it only missed something, that's a mistake we want to hear about too, but not a secret one: see [Report a mistake](docs/report-a-mistake.md).

## Reporting

Please report these privately, not in a public issue: use **Report a vulnerability** on this repo's Security tab.

Never include real secrets or personal data in a report. Reproduce the problem with fake values (for example the AWS documentation key `AKIAIOSFODNN7EXAMPLE`, or a token you've already revoked).

I aim to reply within a week.
