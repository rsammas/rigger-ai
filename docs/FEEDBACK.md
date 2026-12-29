# What feeds back into the loop

## Scoring Llama's answers

`.github/workflows/eval.yml` runs `scripts/eval.mjs` against staging every Monday, and whenever you choose Actions → Score Llama answers → Run workflow. It sends sample questions and reports from the water, then checks with plain code that:

- questions do not change the crew, and reports are recorded correctly;
- the model answers, and does not introduce numbers it was never given;
- the explanation stays short.

The run page shows a table. It fails if a required check fails or fewer than 80% pass. Model answers vary, so read the failed row before changing anything. These checks do not judge whether the coaching advice is good; that still needs a rowing coach.

To add a sample, add a `question(...)` or `report(...)` line in `scripts/eval.mjs`.

## Workflow failure alerts

`.github/workflows/alerts.yml` asks Cloudflare every 6 hours for errored Workflow runs in production and staging. If there are any it opens an issue assigned to you, or comments on the open one. It reads the secrets from the `staging` environment. A run can be listed twice, because each check looks back 7 hours. Each check also appears in GitHub's list of `staging` deployments, although nothing is deployed.

If Llama is unavailable, the app shows the numbers without an explanation and the workflow still succeeds, so that does not raise an alert. The weekly scoring and the deploy smoke test catch it.

GitHub can delay scheduled runs, and turns schedules off in a public repository after 60 days with no activity.

## Dependency updates

`.github/dependabot.yml` opens pull requests weekly. CI runs on them and you decide what to merge. Merging one deploys staging like any other merge. New major versions of `@cloudflare/vite-plugin` and `typescript` are left alone.

## Cost

No API keys and no new secrets. GitHub Actions and Dependabot are free for this public repository. Each scoring run uses roughly 1,200 of Workers AI's 10,000 free neurons a day at most (an estimate from the token limits, not a measurement). The failure check uses no AI.
