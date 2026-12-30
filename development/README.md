# Feature submissions

Put a document that describes a feature into [`submissions/`](submissions). Claude reads it, decides whether to add it, builds it, tests it, reviews its security and opens a pull request. **Claude merges a finished feature itself** once the checks and the security review pass. It also records a declined document without waiting, and tells you why, so you can overrule it. You merge removals and anything that touches the rules for what Claude may do ([the full conditions](PROCESS.md#merging)).

This repository is public, so anything you submit is public too. Leave out names, contacts and passwords.

## Submit a document

Claude looks for new documents once a day and does nothing when none are waiting. You can also ask for a run at any time. Either way of adding a document works:

- **In the chat:** attach the document in the Rigger AI project and ask Claude to add it to the submissions and process it.
- **On GitHub:** open `development/submissions`, choose **Add file**, then **Upload files**. `main` is protected, so GitHub puts the file on a new branch with a pull request. Merge that once its checks pass. The next daily check picks the document up.

Any file type Claude can read works (Markdown, text, PDF, Word, images). One feature per file is easiest to decide on.

## Where a document is

| Folder | Meaning |
|---|---|
| `submissions/` | Waiting to be looked at |
| `processing/` | Being built (on the feature's branch and its draft pull request) |
| `deployed/` | The feature is in the app: its pull request is merged into `main` |
| `declined/` | Not added |
| `records/` | What was decided for each document, when, and why |

"Deployed" means merged into `main`, which is not the same as live in production. Once you [switch deploys on](../docs/DEPLOY.md), a merge releases to staging by itself, then to production: by itself for work you asked for, once [set up](../docs/DEPLOY.md#releasing-requested-work-without-approval), and otherwise after you approve it. Until then, run `npm run deploy` to publish it.

## Overrule a decision

You can simply tell Claude. Without Claude:

- **Add something that was declined:** move the file from `declined/` back into `submissions/` (on GitHub, edit a text file and change the folder in its name).
- **Remove something that was deployed:** ask Claude, which takes the code out and moves the document to `declined/`.
- **Stop something before it is merged:** tell Claude, or close its pull request while it is still a draft. Claude then records it as declined.

An override decides *whether* a feature is wanted. It does not skip the tests or the security review.

Only ever add or move files into `submissions/` by hand. The other folders are managed by `npm run submissions` (`tools/submissions.rs`), and the tests fail if a file in them was moved or edited by hand.
