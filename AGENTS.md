<!-- craftguild:common:start -->
Use Craftguild standards 0.1.0 with the fixed engine in standards/engine.json.
Run `make prime` (or `python3 standards/launcher.py prime`) before adoption.
Read relevant topics with `make prime PRIME_ARGS="--topic NAME"`.
Follow the repo-local craftguild-standardize Skill. Run `make check`.
Update explicitly with `craftguild-standards init [--force]`; follow its dependency revision guidance.
<!-- craftguild:common:end -->

## Product contracts

Read docs/design/architecture.md and docs/design/verification.md before changing receiver behavior.
Rust owns USB, the wire parser and DSP; browser signal processing stays in Wasm.
Chigiri controls/status use GraphQL; unsigned eight-bit I/Q uses the bounded binary WebSocket.
Preserve generation isolation, exclusive USB ownership, application-drop diagnostics and transient transition history.
Do not persist transient receiver state.
Recording uses SeaORM/SQLite with frozen initial models, official named migrations, transactional history and RecordingRun Header/Output Details.

Keep Chigiri's CLI, runtime revision and generated contract aligned.
Edit graphql/schema.graphql and regenerate with make contracts; never hand-edit generated/radio or web/generated/recording.
Retain canonical ownership checking and isolated reproduction.

Apply engineering-principles, design-baselines, code-size and readme-guide as relevant.
Tests use their component's implementation language.
Ordinary tests use synthetic I/Q and must not claim physical USB.
Physical acceptance requires explicit KANADE_HARDWARE=1 opt-in.
Run make check and relevant acceptance after implementation changes.
Do not stage, commit, push or publish without a separate request.

## Documentation and private history

Keep public guides and design documents in concise English and describe current behavior.
Preserve significant design decisions in numbered docs/adr records with context, rationale, alternatives, consequences, status and supersession links.
Use the recorded date for retrospective ADRs rather than inventing the original decision date; avoid ADRs for routine UI changes or trial runs.
Preserve DSP method citations and distinguish published equations from local adaptations.
Maintainers use bd for private task tracking, measurements, listening trials and experiment history; use bd prime for the local workflow when that workspace is available.
Beads data, local tool integrations, raw conversations, captures, comparison audio and dated verification snapshots are excluded from the public source tree.
Do not copy private task records or local machine paths into public documentation.
