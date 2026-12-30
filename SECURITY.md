# Security

SnipScrub exists to stop leaks, so a leak caused by SnipScrub is the most serious bug it can have. That includes:

- something it should have covered but didn't, in a case it claims to handle
- covered text that can still be read or recovered from the output image
- the original, unredacted image being saved, cached or sent anywhere

## Reporting

Please report these privately, not in a public issue: use **Report a vulnerability** on this repo's Security tab.

Never include real secrets or personal data in a report. Reproduce the problem with fake values (for example the AWS documentation key `AKIAIOSFODNN7EXAMPLE`, or a token you've already revoked).

I aim to reply within a week.
