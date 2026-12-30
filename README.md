# belajar.ai

A learning app for school students: ask questions, follow guided lessons and practise, with every
answer taken from the student's own textbooks and linked to the page it came from.

- `rust/` — the server (Rust, axum): the `/v1` API and the built web app.
- `web/` — the web app (React, Vite, Tailwind).

## Run it

You need [bun](https://bun.sh), Rust, and podman or docker. No key is needed: `rust/crates/fake-upstream`
stands in for the learning API and answers from a few made-up book pages.

```bash
cp .env.example .env && set -a && . ./.env && set +a
scripts/dev-db.sh                                                   # Postgres in a container
(cd web && bun install && bun run build)
cargo run --manifest-path rust/Cargo.toml -p belajar-server --bin seed-demo
cargo run --manifest-path rust/Cargo.toml -p belajar-fake-upstream &
cargo run --manifest-path rust/Cargo.toml -p belajar-server --bin belajar-server
```

Open http://127.0.0.1:8080 and sign in as `demo` with the password `belajar123`. If a port is taken, change
`BELAJAR_ADDR` (8080), or `BELAJAR_UPSTREAM_URL` together with a `FAKE_UPSTREAM_ADDR` line (8090), in `.env`.

## Check it

| Question | Command |
|---|---|
| Is the code well formed, and do its tests pass? | `scripts/check.sh` |
| Does it work in a browser? | `scripts/verify.sh`. The first time: `web/node_modules/.bin/playwright install chromium` |

`scripts/verify.sh` starts its own server with a new database, so it touches nothing you have running. It
leaves a recording and a capture of each screen in `.evidence/`. CI runs both on every pull request and
keeps that folder with the run.

## Add a feature

Tell your agent: "Load the feature skill. I want <what a student should be able to do>." It goes one step
at a time, and a person decides between the steps:

| Step | What comes out | Who says yes |
|---|---|---|
| Spec | `docs/specs/<name>.md`: what must happen, good and bad cases, with the screens | The designer, not the one who wrote it |
| Slice | The spec cut into parts that each work by themselves | The designer |
| Build | One pull request for each part, with its tests | The scripts and two reviews by other agents |
| Verify | A browser flow in `verify/`, with recordings | A person looks at the recordings |
| QA | The whole feature, before the release | QA |

- `scripts/spec.sh list` shows where every spec stands, and `scripts/feature-map.sh list` every feature
  that has a browser flow.
- `docs/spec.md` describes the product as a whole.

Rules for people and agents who change code here: `AGENTS.md`.

This repository follows the [RantAI engineering guidelines](https://github.com/RantAI-dev/guidelines),
version 0.1.0 (`.agents/guidelines-version`).
