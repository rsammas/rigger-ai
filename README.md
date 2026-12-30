# Rigging Advisor

An AI assistant that gives rowing coaches starting rigging numbers for a crew, explains them, and remembers the crew as the coach reports what happens on the water. Built on Cloudflare.

## The assignment's four parts

| Requirement | Where it is |
|---|---|
| LLM | Llama 3.3 70B on Workers AI (`src/shared/llm.rs`) |
| Workflow / coordination | Cloudflare Workflows (`src/server/workflow.ts`) coordinated by an agent on the [Cloudflare Agents SDK](https://developers.cloudflare.com/agents/) (`src/server/agent.ts`) |
| User input via chat | Form and chat over a WebSocket, served as Workers static assets (`src/client`) |
| Memory / state | Agent (Durable Object) state, synced to the browser, plus SQLite history, one crew workspace per account |

Workers static assets is used in place of Pages, so the UI and API deploy as one Worker.

## Written mostly in Rust

The rigging rules, the input checks, everything said to the model, the web page (Leptos, compiled to WebAssembly), the tests and the tools are Rust. What is left in other languages:

- `src/server/*.ts`: the agent, the Workflow and the Worker's routing. They use the Cloudflare Agents SDK, which is TypeScript only. They keep state, order the steps and call the Rust (`src/server/lib.rs`, compiled to WebAssembly).
- `test/fake-ai/index.js`: the 18-line stand-in for Workers AI in the end-to-end test.
- HTML, CSS and configuration, and `wrangler` (with the npm scripts that call it) for local runs and deploys.

## How it works

```
browser ── WebSocket ──> RiggingAgent (Durable Object: state, chat, history)
                              │ starts
                              v
                         RiggingWorkflow
                           1. calculate  (deterministic rules, src/shared/rules.rs)
                           2. explain    (Llama 3.3, retried, with a fallback)
                           3. save       (back to the agent, idempotent)
```

**The model never produces rigging numbers.** Rules in code do that, so results are repeatable and testable. Llama explains them, answers questions, and turns statements such as "the load felt heavy today" into a structured update. Code, not the model, decides what counts as a report: questions, hypotheticals and requests change nothing, and plain load and 2k reports are read directly (`src/shared/reports.rs`). The model reads the rest. An extracted number is accepted only if it appears in the coach's message, and every accepted change is shown in the chat.

## Run it

Needs Rust (the version in `rust-toolchain.toml`; [rustup](https://rustup.rs) picks it up), Node 22+ and a Cloudflare account (the free plan is enough to try it). Workers AI calls go to your account even in local development.

```sh
rustup toolchain install
cargo install --locked wasm-pack@0.15.2 trunk@0.22.3
npm install
npx wrangler login
npm run dev        # builds, then serves on http://localhost:8787
npm run deploy     # publishes to <name>.<your-subdomain>.workers.dev
```

## Staging

`npm run deploy:staging` publishes a separate Worker, `cf-ai-rowing-rigger-staging`, with its own stored data and its own workflow, `rigging-workflow-staging`. It still calls Workers AI on your account. `npm run deploy` publishes production.

Merges to `main` can deploy by themselves. Production waits for approval unless the release is all requested work and you have allowed that. Setup and costs are in [docs/DEPLOY.md](docs/DEPLOY.md). Answer scoring, failure alerts and dependency updates are in [docs/FEEDBACK.md](docs/FEEDBACK.md).

## Test it (no account needed)

```sh
npm test           # rigging rules and the chat-update guard
npm run typecheck
npm run build && npm run test:e2e   # the built app in the local runtime with a stand-in model
```

The end-to-end test covers the workflow, chat-driven updates, persistence, workspace isolation, read-only client state and model outages. It uses a stand-in for Workers AI, so it does not measure the quality of Llama's answers.

GitHub Actions runs all of these checks on every pull request (`.github/workflows/ci.yml`).

## Try it

Choose a username and password, then **Create account**. Enter an 8+, men, open, club, Smoothie blade, current spread 85, inboard 115, length 376, 2k of 6:30. Press **Recommend rigging**. Then type "The load felt heavy today" in the chat.

## Keeping a crew

- **Crew code.** After a recommendation, the page shows a code that holds what you entered about the crew. Save it, paste it back later, change what is different, and save the new one. The code is decoded in the browser and checked like the form. It is encoded, not encrypted, so it can be read by anyone you give it to.
- **New chat** clears the conversation and keeps the crew, its numbers and its history. **Erase memory** removes all of them.
- **Red numbers.** Current-rig fields you leave blank show the rules' recommended value in red, marked “(AI)”. They are never treated as measurements of your boat unless you type over them.

## Accounts

A coach creates an account with a username and password, and only that account can reach its crew. A crew set up before accounts existed moves into the account created in the same browser. Passwords are stored as salted PBKDF2 hashes, the session is an `HttpOnly` cookie that lasts 30 days, and ten wrong passwords lock the account for 15 minutes (`src/server/auth.ts`, `src/server/agent.ts`).

## Adding features

Put a document describing a feature into [`development/submissions/`](development/README.md). That page explains how it gets built or declined.

## Where the rigging numbers come from

The app restates facts and numbers from these publications in its own words and code. Their publishers have not reviewed or endorsed it. The same list is shown in the app (`src/shared/sources.rs`), and each adjustment links to the source behind it.

- Volker Nolte, Rowing News, [A primer on sweep rigging numbers](https://www.rowingnews.com/a-primer-on-sweep-rigging-numbers/): sweep spread, inboard, oar length and height, and the changes for load, stroke length, fading and wind
- Volker Nolte, Rowing News, [Rigging numbers for scullers](https://www.rowingnews.com/rigging-numbers-for-scullers/): sculling span, inboard, oar length and height
- Rowing New Zealand, [Rigging table](https://rowingnz.kiwi/wp-content/uploads/2025/11/Rigging-table.pdf): length differences for doubles, quads and women scullers, and a wider spread for weaker technique
- Sykes Racing, [Standard rigging measurements](https://cdn.shopify.com/s/files/1/1096/2066/files/Standard_Rigging_Measurements.pdf): shorter oars for junior, lightweight and women's crews
- Waikato Rowing Association and Laszlo Boats NZ, [The Kiwi Guide to Rigging](https://www.rowingwaikato.co.nz/site_files/18704/upload_files/blog/TheKiwiGuidetoRigging.pdf?dl=1): lighter gearing for novices
- World Rowing, [Intermediate rigging](https://worldrowing.com/wp-content/uploads/2020/12/Level3%EA%9E%89Chapter1%EA%9E%89IntermediateRigging_English.pdf): cross-check of club sweep numbers
- Concept2, [Oar rigging](https://concept2.com.au/node/87): pitch range and usual settings
- Concept2, [Pace-to-watts calculator](https://concept2.com/training/watts-calculator): turning a 2k time into watts

### Choices made by this app, not by a source

Each adjustment in the UI is labelled. These need a coach's judgment:

- Reference 2k times used to judge crew strength (`REFERENCE_2K`, plus offsets for juniors, masters and lightweights)
- 1 cm of oar length for each 6% of erg power above or below the reference, capped at 2 cm
- Junior crews get 2 cm shorter oars than the same level of open crew
- Treating openweight open-age men as Nolte's “heavyweight men” (19 cm sweep height)
- Shorter sculls for women, and longer ones for doubles and quads: Nolte's scull article gives one length per blade and level, so these come from Rowing NZ and Sykes
- The 1 cm step for load and fading (the source gives the direction only), and scaling the stroke-length steps to sculling
- Counting a masters crew with solid or advanced technique as “skilled”
- Where Volker Nolte and another source differ, the app follows Nolte
- When load or stroke length is reported, the target is moved away from the **current** rig, not only from the baseline

## Limits

- Starting numbers only. Test on the water and change one thing at a time.
- No mixed crews, coxed pairs or per-seat plans.
- Shell make and model are recorded, but no manufacturer data is built in. Enter the hull's weight range to get a fit warning.
- Masters use one masters column regardless of level.
- Anyone can create an account. Signing in keeps one coach's crews private; it does not restrict who may use the app. There is no password reset (a saved crew code brings the settings back), no way to delete an account (**Erase memory** removes its crew data), and another open tab stays signed in until reloaded.
- Each workspace can make 60 requests an hour, and the whole app 150 requests a day that use Workers AI (`src/server/agent.ts`; the `DAILY_AI_LIMIT` variable overrides it). Past the daily limit the rigging numbers and plain load and 2k reports still work, without the model's explanations and answers. It resets at midnight UTC. Anyone can use up the day's requests, so it limits cost, not access.
- Chat input only. Voice is not implemented.
