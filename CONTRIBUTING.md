# Contributing

## Bugs

Look through the open issues first. If yours is not there, open one with:

- the app version (Settings, **About**) and the Windows or Android version
- the steps that cause it
- what happened and what you expected

A small note that shows the problem helps a lot. Remove anything private from it.

Do not open an issue for a security problem: see [SECURITY.md](SECURITY.md).

## Ideas

Open an issue and describe what you are trying to do. [docs/limits.md](docs/limits.md) lists what the app cannot do today.

## Pull requests

For anything bigger than a small fix, open an issue before writing the code.

Set up the project with [docs/development.md](docs/development.md). The rules for the code are in
[AGENTS.md](AGENTS.md#rules); they apply to people too.

Before opening the pull request, run:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test -p mkii-core
npm run check
npm test
```

None of them may give errors or warnings. If you changed the interface, also try it in the app and run `npm run test:app`.

- One change per pull request.
- Add a test for what you fix or add.
- Interface texts go in `ui/src/lib/i18n.svelte.ts`, in Italian and English.
- Update the page in `docs` if it no longer matches.
- After adding or updating a dependency, run `npm run notices`. Its licence must be compatible with GPL 3.0.

Never test on your real notes: set `MKII_DATA_DIR` to an empty folder.

Contributions are released under the [GPL-3.0](LICENSE), like the rest of the project.
