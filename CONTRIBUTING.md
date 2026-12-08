# Contributing

Thank you for considering a contribution to File Explorer Lite.

## Before you start

- Check existing GitHub issues and pull requests to avoid duplicate work.
- For substantial changes, open an issue first to discuss the proposed approach.
- Keep changes focused and explain the user-visible impact.
- Do not include private files, credentials, access tokens, personal paths, or unrelated generated artifacts.

## Bug reports

A useful bug report includes:

- Application version or commit.
- Windows version and architecture.
- Build target (MSVC or GNU), if known.
- Exact steps to reproduce.
- Expected behavior and actual behavior.
- Relevant error messages or logs, with private information removed.
- Whether the issue is consistently reproducible.

Never include personal documents or sensitive system data in an issue.

## Development checks

Run the checks relevant to your change:

```bash
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

If a check cannot run on your machine, state that clearly in the pull request.

For filesystem-related changes, use isolated temporary test directories. Do not test destructive behavior against real user folders, system directories, or production data.

## Pull requests

A pull request should:

1. Explain the problem and the proposed solution.
2. Link related issues.
3. Include regression tests where practical.
4. Describe any platform-specific behavior.
5. Include screenshots for meaningful UI changes, where useful.
6. Report which commands were run and their actual results.

Keep compatibility in mind. Do not claim a Windows version is supported unless the change has been tested on that version.

## Code and safety expectations

- Prefer clear, idiomatic Rust.
- Handle filesystem and operating-system errors explicitly.
- Avoid panics in normal application flows.
- Avoid unnecessary dependencies.
- Do not silently change or remove existing features.
- Treat filenames, paths, imported settings, and external command arguments as untrusted input.
- Do not introduce telemetry, network communication, or data collection without clear documentation and maintainer approval.

## License and contribution terms

This repository currently has no LICENSE file. Before accepting external contributions or publishing the project under an open-source license, the maintainer should choose and add an appropriate license and clarify contribution terms.
