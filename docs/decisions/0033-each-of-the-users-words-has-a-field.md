# 0033 - Each of the user's words has a field of its own

- Status: accepted
- Date: 2027-01-01

## Context

In the settings, the user's own words were one text with one word per line ([0023](0023-settings-are-a-file-on-this-pc.md)). On first sight, that's a big empty box, and nothing in it says what belongs there, or how much of it. Whoever types "Dana, Berg" into it has nothing hidden: the app looks for exactly that, with the comma.

## Decision

- Each word or phrase has a field with a number, and a button that removes it. Below the last one, there's a button that adds another.
- As long as they're empty, the first three fields say what they're for: "Your first name", "Your last name", "A client or a project". That also shows that a name is two words, and each is hidden wherever it stands.
- **Enter** goes to the next field. If a list with one word per line is pasted into a field, each line gets its own, as before.
- The words come first in the dialog, as they're the one setting that's different for everybody. The button that closes the dialog is always in sight.
- In the file, nothing changes.

This changes what 0023 says about how the words are typed.

## Consequences

- A long list makes the dialog long, and the other settings are below it.
- What's typed is only checked for being there. A word in a script that Windows' text recognition doesn't know in the user's language isn't found in a picture, and the dialog doesn't say so.
