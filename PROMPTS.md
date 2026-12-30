# Prompt history

This project was built with AI assistance (Claude, through Claude Code).

## Prompts used to build it

### 1. Author's request (2026-12-29)

> We plan to fast track candidates who complete an assignment to build a type of [AI-powered application](https://agents.cloudflare.com/) on Cloudflare. An AI-powered application should include the following components:
>
> * LLM (recommend using Llama 3.3 on Workers AI), or an external LLM of your choice
> * Workflow / coordination (recommend using Workflows, Workers or Durable Objects)
> * User input via chat or voice (recommend using Pages or Realtime)
> * Memory or state
>
> Find additional documentation [here](https://developers.cloudflare.com/agents/).
> Note: AI-assisted coding is encouraged, but you have to submit prompt history.
>
> help me do this. here's my idea:
> an AI based tool that allows rowing coaches to figure out the proper rigging numbers for their crews. consider the following input factors:
> boat size/type
> shell design (make/model of boat)
> rigger type
> Oar type
>
> Current rigging numbers
>
> strength of crew: erg data, subjective metrics, etc.
>
> Create a subprocess to handle this work, and loop me in on any blockers

### 2. Task brief written by a coordinating AI agent from that request

> Build an AI-powered rowing rigging advisor that meets the Cloudflare assignment requirements in the message: an LLM (Workers AI Llama 3.3 preferred, or an external LLM), workflow or coordination (Workflows, Workers, or Durable Objects), chat or voice input (Pages or Realtime), and memory or state. Inputs: boat size and type, shell make and model, rigger type, oar type, current rigging numbers, and crew strength from erg data and subjective metrics. Keep the prompt history, since the assignment requires it. Raise any blocker, such as missing account access or unclear rigging rules, with Roman in the thread.

The architecture, rigging rules, code and tests were produced by the AI from these two prompts. Add any later prompts below.

### 3. Continuous integration (2026-12-29)

From the author's project handoff:

> Read this handoff and the rigger-ai repo, then set up the continuous delivery loop below. Start with step 1 as a pull request.
>
> 1. CI on every pull request: npm ci, typecheck, test, build, test:e2e. Needs no Cloudflare credentials.

This produced `.github/workflows/ci.yml`. The author then protected `main` in GitHub so that a pull request with passing CI is required (the handoff's step 2). Staging and deploys are not built yet.

### 4. Standing requirement (2026-12-29)

> ensure this project remains 100% compatible with the initial requirements of the cloudflare prompt. here it is again:

The author then repeated the assignment quoted in prompt 1. No code changed for this prompt.

### 5. Feature submissions (2026-12-29)

> develop a system where I can put documents in a subfolder folder named "development/submissions" then they are  processed for development into new features, then are put in either "development/deployed" for features added  or  "development/declined" if its not added. use your best judgement for if to add or not add features, I can override your decision, though. when something is being developed but not done yet on it lives in "development/processing".
>
> after you do any initial development, ensure you debug and make fixes, run a security audit and make fixes. move something to production only when there are no bugs and there are no security issues with the code

The author then allowed Claude to merge finished features without asking, once tests and a security review pass, and chose a daily check over an API key to start processing.

This produced `development/`, `scripts/submissions.mjs` and their tests. Features built from submitted documents are logged below, each naming its document.
### 6. Staging environment (2026-12-29)

Step 3 of the author's project handoff, started by the project's coordinating AI agent:

> Add a staging environment with its own Worker name and its own Workflow name.

This added the `staging` environment in `wrangler.jsonc`. Nothing was deployed.

### 7. Deploy after merge (2026-12-29)

Steps 4 and 5 of the author's project handoff, started by the project's coordinating AI agent:

> 4. On merge to main: deploy staging, run a smoke test, wait for a manual approval, then deploy production.
> 5. Secrets in GitHub: CLOUDFLARE_API_TOKEN (Edit Cloudflare Workers, one account) and CLOUDFLARE_ACCOUNT_ID.

This added `.github/workflows/deploy.yml`, `test/smoke.mjs` and `docs/DEPLOY.md`. The secrets are the author's to add; nothing was deployed.

### 8. Feedback into the loop (2026-12-29)

Step 6 of the author's project handoff:

> seems like it worked. proceed  to step 6
>
> 6. Feed back into the loop: a small set of sample questions to score Llama's answers, alerts on workflow failures, dependency update pull requests.

This added the scoring, alert and Dependabot files described in `docs/FEEDBACK.md`.

### 9. Research and cite rigging guidance (2026-12-29)

> do some research and find rigging guidance online. look for blog posts, published websties, and also official documentation from national teams FISA collegiate programs and clubs that are available publicly for free, and i can legally incorporate their information into this tool. ensure we cite those sources, since our app is reliant on their information. i can grab anything that blocks an agent. just tell me how

This added `src/shared/sources.ts` and the citations shown in the app and README. No rigging numbers changed.

### 10. Chat bugs found by the scoring run (2026-12-29)

The first scoring run against real Llama failed three checks. Asked "Should I fix the three chat bugs?", the author answered:

> yes

This added `src/shared/reports.ts`, a reply for a repeated load report, and tests.

### 11. Follow Nolte (2026-12-29)

> Nolte knows his stuff. trust anything he says unless there is strong evidence against it

This changed `src/shared/rules.ts` where the app differed from Volker Nolte's articles: fading, sweep height, height in an oversized boat, and novice crews with a light load.

### 12. No copied wording (2026-12-29)

> cite the sources but dont plagiarize any information. facts are not copyrightable

This reworded app messages that stayed close to a source's phrasing. No numbers or rules changed.

### 13. Automatic release of requested work (2026-12-30)

> automatically approve pull requests and production deployments, if they are valid and come from specific instructions

This added `scripts/release-gate.mjs`, an approval job in the deploy workflow, and the matching rules.

### 14. Convert to Rust (2026-12-30)

> convert as much of this code as possible to rust

The rules, model calls, web page, tests and tools became Rust, replacing the TypeScript named in the entries above. Rigging numbers are unchanged: the old and new rules, report reading and update guard gave the same results on random inputs.

### 15. Keep the Agents SDK (2026-12-30)

Asked whether to keep Cloudflare's Agents SDK (TypeScript only) or merge an all-Rust agent, the answer on the decision card was:

> Keep the SDK (thin TypeScript agent)

The agent, Workflow and routing stayed TypeScript on the SDK and call the Rust for the rules, checks and model calls.

### 16. New chat, crew codes and filled-in rigging numbers (2026-12-30)

> Add a feature:
> Allow for resetting the chat/session without losing the crew data.
> Also, make a crew data code, that can be submitted to restore the configured settings. A coach would just put in the code from the previous run, make adjustments as needed, then save his previous code. Fill in all the missing rigging numbers —don’t just tell the user in the chat. Make numbers you add red to indicate they were ai generated.

This added a “New chat” button, `src/shared/code.rs` for crew codes, and the red filled-in fields. The filled numbers come from the rigging rules, not from the model.

### 17. App-wide daily AI limit (2026-12-30)

Sent with a list of four suggested next steps, the last being "Add login and account-wide limits before sharing it widely":

> do theese

This added the daily limit on requests that use Workers AI, shared by every workspace.

### 18. Login (2026-12-30)

The same request as entry 17:

> do theese

Claude asked which kind of login and built the recommended one, open sign-up, while waiting. This added accounts, sessions and the sign-in form.

## Prompts the app sends to Llama 3.3

These are in `src/shared/llm.rs`: the shared coaching system prompt (`COACH`), the explanation request (`explain`), the chat context (`answer`), and the structured-update extraction prompt and JSON schema (`extract_changes`).
