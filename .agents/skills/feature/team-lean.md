# The lean team: product codes, design builds the front end, QA comes at the end

The five steps are the ones in `SKILL.md`. This page says who holds each. Three roles: the **maker**
(product and engineering in one person), the **designer** (design and front end in one person), and **QA**,
who sees the finished feature once. Until then, agents that did not do the work and scripts take QA's
place. They look for what goes wrong; whether it is the right feature stays with people.

| Step | Who leads | What they do with their agent | Who says yes | Done when |
|---|---|---|---|---|
| 1. Align | Maker | `spec`, with its Risks table | - | `scripts/spec.sh check` passes |
| 1, challenge | A new agent | `../spec/challenge-brief.md`. The maker takes or strikes each gap | The designer reads and approves the spec | The spec is merged |
| 1, for a new flow | Designer | Prototypes first, from the real UI kit. The chosen one's captures go in `docs/specs/<slug>/` | Designer | The images are in the same pull request |
| 2. Slice | Maker | `slice`. The last slice is `Polish: …` and claims the `person` examples | Designer | `scripts/spec.sh ready <slug>` passes |
| 3. Build | Maker | `orchestrate`. Service, rules, tests, and a plain screen from the UI kit's own parts | The lanes | The gate is green, and both reviews: `review-brief.md` and `risk-brief.md` |
| 4. Verify, each slice | A new agent | `verify`: the flows, then the attempt to break it | - | `scripts/spec.sh trace <slug> S<n>` has nothing missing |
| 3, the polish slice | Designer | Layout, words, empty, loading and error states, small screens, keyboard | Designer | The rules below |
| QA | QA | The whole feature on staging, after the polish: uses it as a customer would, with the evidence at hand | **QA** | QA has no blocking bug left |
| Release | Maker | - | - | - |
| 5. Improve | Whoever corrected something | `improve` | Another person than the author | `scripts/corrections.sh due` is empty |

- **The maker never approves their own spec.** One person who misreads the need writes the same mistake
  into the spec, the code and the tests. The designer reads three things: the problem, "Not in scope" and
  the examples. That is ten minutes, and it is the only human check before the end.
- **What QA finds at the end was missed earlier.** Each bug becomes a step in a flow, and is logged with
  `scripts/corrections.sh add`, so the same kind is caught by a script the second time.
- **Auth, money, tenancy, deletes and migrations do not wait for QA.** They are the owner lane: a person
  reads the evidence before the merge (`.agents/risky-paths`).
- **A new flow is designed before it is built.** Changing the path after the build is a rebuild, and
  polish cannot repair it. For an existing pattern the maker starts at once.
- **The plain screen has no styling of its own.** Only the UI kit's parts. If one is missing, the designer
  adds it to the kit, or approves the maker's.
- **The polish slice changes no rule and no API.** Prove it:
  `scripts/guard-diff.sh <base> --scope '^(web/src|verify|docs/features)/'`, with the paths of this project.
  The service's tests pass unchanged. A rule that is wrong goes back to the spec.
- **The same polish three times is a missing part.** Put it in the UI kit, so the next plain screen has it.
