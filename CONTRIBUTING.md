# Contributing

Thanks for helping with gdarch. Open an issue before a large change, so we can agree on the approach first.

The [contributor guide](https://tekrop.github.io/gdarch/contributing/) covers the setup and the steps to add a rule. In short:

1. Install [`just`](https://just.systems/), [`cargo-run-bin`](https://github.com/dustinblackman/cargo-run-bin) and [`uv`](https://docs.astral.sh/uv/), then run `just install-tools`.
2. Make your change on a branch.
3. Run `just check`. It runs the same checks as CI, except `just engine-names-check`, which needs the network, and the editor plugin's checks, and it changes no files. When you change `editor/`, also run `just plugin-test` and `just plugin-lint`.
4. Open a pull request.

To report a security problem, follow [SECURITY.md](SECURITY.md) and don't open a public issue.
