# Contributing to TinySquosh

## Report a bug

Include your OS and CPU, TinySquosh version, and the steps that reproduce the
problem. Say whether it happens in the desktop UI or through MCP. For an image
issue, try **Try a sample batch** first. If the bug depends on the input,
a small synthetic image that reproduces it is ideal. Keep private images,
location metadata, workspace databases and MCP tokens out of public issues.

## Develop a change

1. Install the [platform prerequisites and toolchain](README.md#run-locally).
2. Read [CONSTRAINTS.md](CONSTRAINTS.md) for the local-processing and resource limits.
3. Run `bun install --frozen-lockfile --ignore-scripts` and `bun run tauri dev`.
4. Run `bunx playwright install chromium` once, then `bun run format:check`,
   `bun run check` and `bun run test`.

In a pull request, describe the user-visible change and how you verified it.
For an interface change, include a screenshot using the sample batch.
