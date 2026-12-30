# Deploying

A merge to `main` deploys staging, smoke tests it, waits for your approval if the release needs it, then deploys production and smoke tests that (`.github/workflows/deploy.yml`). Nothing runs until you finish the steps below.

## One-time setup

1. **Cloudflare address.** In the Cloudflare dashboard, open Workers & Pages once and choose a `workers.dev` subdomain if you have none.
2. **API token.** Manage account → Account API tokens → Create Token → the **Edit Cloudflare Workers** template, limited to your one account. Copy the token and your Account ID.
3. **GitHub staging environment.** Repository Settings → Environments → New environment `staging`.
   - Deployment branches and tags → Selected branches and tags → add `main`.
   - Add environment secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`.
4. **GitHub production environment.** Another environment, `production`, with the same branch rule and the same two secrets, plus:
   - Required reviewers → add yourself. Leave **Prevent self-review** unticked, or you cannot approve your own merges.
5. **Switch it on.** Settings → Secrets and variables → Actions → Variables → New repository variable `DEPLOY_ENABLED` = `true`.
6. Actions → Deploy → Run workflow (or merge anything).

The secrets go in the environments, not the repository, so pull request runs cannot read them. The workflow refuses to deploy if an environment has no branch limit, or if nothing has a required reviewer (`production`, or `production-approval` below). It does not check that the limit is `main`, so set that carefully.

## Releasing requested work without approval

While `production` has a required reviewer, every release waits for you. To let work you asked for go out by itself:

1. Settings → Environments → New environment `production-approval`. Tick **Required reviewers**, add yourself, leave **Prevent self-review** unticked, save. It needs no secrets.
2. Then open `production`, untick **Required reviewers**, save. Keep its branch rule and secrets.

After that, a release skips approval only if every commit since the last successful production deploy came from a merged pull request labelled `auto-release`, and no file under `.github/` or `.claude/`, nor `CLAUDE.md`, `development/PROCESS.md`, `tools/submissions.rs`, `tools/release_gate.rs`, their files in `tools/bin/`, `tools/lib.rs` or `tools/Cargo.toml`, changed. Anything else, including dependency updates, waits at `production-approval`. So does requested work merged after an unapproved change, because it would carry that change with it.

Claude adds the label when you asked for the work and its checks and security review passed. The label is Claude's word: nothing checks that you asked. Claude uses your GitHub account, so this guards against mistakes, not against someone who can already change the repository. To hold one release back, remove the label before the deploy run starts. To return to approving everything, tick **Required reviewers** on `production` again.

## Approving


Open the run under Actions and choose **Review deployments**. If `main` has moved on since, the older run refuses to deploy; approve the newest one.

To stop all deploys, set `DEPLOY_ENABLED` to `false`.

## Cost

Figures from Cloudflare's pricing pages on 2026-12-29; check them before relying on them.

- The API token is free. GitHub Actions is free for public repositories.
- The Workers Free plan covers Workers, SQLite Durable Objects and Workflows within daily limits.
- Workers AI includes 10,000 neurons a day. Past that, requests **fail** on the Free plan; on Workers Paid (from $5 a month) they cost $0.011 per 1,000.
- Each smoke test makes one Llama 3.3 call, roughly 125 neurons at most (more if it has to retry). A merge that reaches production runs two, so about 250.
- That allowance is shared by staging, production and local development, and both deployed addresses are public. Each browser workspace is rate limited, and each deployed Worker also stops calling the model after 150 requests in a UTC day (staging and production count separately). One request can make up to three model calls when a call is retried, so this bounds the spend but does not keep it inside the free allowance. A smoke test that runs after production's limit is used up fails, saying Workers AI did not answer.

## Undoing a bad release

Run `npx wrangler rollback --name cf-ai-rowing-rigger` (or `--name cf-ai-rowing-rigger-staging`), or revert the pull request and approve the new run. A rollback cannot cross a Durable Object migration.
