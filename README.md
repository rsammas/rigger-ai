# Rigging Advisor

An AI assistant that gives rowing coaches starting rigging numbers for a crew, explains them, and remembers the crew as the coach reports what happens on the water. Built on Cloudflare.

## The assignment's four parts

| Requirement | Where it is |
|---|---|
| LLM | Llama 3.3 70B on Workers AI (`src/server/llm.ts`) |
| Workflow / coordination | Cloudflare Workflows (`src/server/workflow.ts`) coordinated by a Durable Object agent (`src/server/agent.ts`) |
| User input via chat | React form and chat over WebSocket, served as Workers static assets (`src/client`) |
| Memory / state | Durable Object synced state plus SQLite history, one per coach workspace |

Workers static assets is used in place of Pages, so the UI and API deploy as one Worker.

## How it works

```
browser ── WebSocket ──> RiggingAgent (Durable Object: state, chat, history)
                              │ starts
                              v
                         RiggingWorkflow
                           1. calculate  (deterministic rules, src/shared/rules.ts)
                           2. explain    (Llama 3.3, retried, with a fallback)
                           3. save       (back to the agent, idempotent)
```

**The model never produces rigging numbers.** Rules in code do that, so results are repeatable and testable. Llama explains them, answers questions, and turns statements such as "the load felt heavy today" into a structured update. Code, not the model, decides what counts as a report: questions, hypotheticals and requests change nothing, and plain load and 2k reports are read directly (`src/shared/reports.ts`). The model reads the rest. An extracted number is accepted only if it appears in the coach's message, and every accepted change is shown in the chat.

## Run it

Needs Node 22+ and a Cloudflare account (the free plan is enough to try it). Workers AI calls go to your account even in local development.

```sh
npm install
npx wrangler login
npm run dev        # http://localhost:5173
npm run deploy     # publishes to <name>.<your-subdomain>.workers.dev
```

## Staging

`npm run deploy:staging` publishes a separate Worker, `cf-ai-rowing-rigger-staging`, with its own stored data and its own workflow, `rigging-workflow-staging`. It still calls Workers AI on your account. `npm run deploy` publishes production.

Merges to `main` can deploy by themselves, with your approval before production. Setup and costs are in [docs/DEPLOY.md](docs/DEPLOY.md). Answer scoring, failure alerts and dependency updates are in [docs/FEEDBACK.md](docs/FEEDBACK.md).

## Test it (no account needed)

```sh
npm test           # rigging rules and the chat-update guard
npm run typecheck
npm run build && npm run test:e2e   # production bundle in the local runtime with a stand-in model
```

The end-to-end test covers the workflow, chat-driven updates, persistence, workspace isolation, read-only client state and model outages. It uses a stand-in for Workers AI, so it does not measure the quality of Llama's answers.

GitHub Actions runs all of these checks on every pull request (`.github/workflows/ci.yml`).

## Try it

Enter an 8+, men, open, club, Smoothie blade, current spread 85, inboard 115, length 376, 2k of 6:30. Press **Recommend rigging**. Then type "The load felt heavy today" in the chat.

## Adding features

Put a document describing a feature into [`development/submissions/`](development/README.md). That page explains how it gets built or declined.

## Where the rigging numbers come from

- Sweep spread, inboard and oar length starting points: Volker Nolte, [A primer on sweep rigging numbers](https://www.rowingnews.com/a-primer-on-sweep-rigging-numbers/)
- Sculling span, inboard and length: [Rigging numbers for scullers](https://www.rowingnews.com/rigging-numbers-for-scullers/)
- Cross-checks and offsets for doubles, quads and women scullers: [Rowing NZ rigging table](https://rowingnz.kiwi/wp-content/uploads/2025/11/Rigging-table.pdf), [World Rowing intermediate rigging](https://worldrowing.com/wp-content/uploads/2020/12/Level3%EA%9E%89Chapter1%EA%9E%89IntermediateRigging_English.pdf), [Sykes standard measurements](https://cdn.shopify.com/s/files/1/1096/2066/files/Standard_Rigging_Measurements.pdf)
- Pitch range: [Concept2 rigging](https://concept2.com.au/node/87)

### Choices made by this app, not by a source

Each adjustment in the UI is labelled. These need a coach's judgment:

- Reference 2k times used to judge crew strength (`REFERENCE_2K`, plus offsets for juniors, masters and lightweights)
- 1 cm of oar length for each 6% of erg power above or below the reference, capped at 2 cm
- Junior crews get 2 cm shorter oars than the same level of open crew
- Heavyweight open men start at 18 cm height
- The size of each step for load, stroke length and fading (the sources mostly give the direction only)
- When load or stroke length is reported, the target is moved away from the **current** rig, not only from the baseline

## Limits

- Starting numbers only. Test on the water and change one thing at a time.
- No mixed crews, coxed pairs or per-seat plans.
- Shell make and model are recorded, but no manufacturer data is built in. Enter the hull's weight range to get a fit warning.
- Masters use one masters column regardless of level.
- There is no login. A random workspace id in the browser is what keeps one coach's data apart, and the request limit is per workspace. Add authentication and account-level rate limiting before wide release.
- Chat input only. Voice is not implemented.
