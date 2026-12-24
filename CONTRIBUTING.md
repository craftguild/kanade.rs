# Contributing

Start with the [development guide](docs/guides/development.md) for the pinned toolchain, build and generated contracts.
Keep changes focused on an observable behavior, with tests in the owning component's language.
Describe the problem, resulting behavior and checks performed in a pull request.

## Bug reports

Include the kanade version, operating system, browser and source mode (`--loopback`, `--connect` or `--standalone`).
For reception problems, include the receiver/tuner model, frequency, demodulation, bandwidth, Audio mode and relevant source/filter settings.
For recording problems, include the format and the reported state/error, distinguishing manual and scheduled runs.
Explain what happened and what you expected, with concise reproduction steps.
Share only captures and other material you are permitted to distribute.

## Validation

After dependency preparation:

```sh
make check
make acceptance
```

Ordinary tests use synthetic I/Q and temporary recording storage.
Physical receiver checks require the explicit opt-in described in [verification](docs/design/verification.md#physical-acceptance).
Report executed checks and skipped cases, including the host and receiver used.

## Source and documentation

Edit the canonical GraphQL SDL and regenerate contracts rather than editing generated files.
Preserve receiver generation isolation, shared-device ownership and transactional recording history.
For Web changes, consult the documentation bundled with the pinned Next.js package in `web/node_modules/next/dist/docs/`.
Retain DSP method citations and distinguish published equations from implementation-specific adaptations.
Document current behavior with reproducible instructions.
Retain the project and third-party license notices.
