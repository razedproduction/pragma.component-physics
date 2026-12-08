# Contributing to Rapier

Thank you for wanting to contribute! Contribution can take many forms, including:
- Reporting a bug.
- Submitting a fix.
- Fixing typos.
- Improving the docs.
- [Donations on GitHub Sponsors](https://github.com/sponsors/dimforge).

It is strongly recommended to [open an issue](https://github.com/dimforge/rapier/issues) or to discuss
with us [on Discord][discord] before fixing complicated issues, or implementing new
features.


## Contributing to the Rust code
The Rust source code of the Rapier physics engines is available on our `rapier` repository
[on GitHub](https://github.com/dimforge/rapier).

1. Fork our `rapier` repository [on GitHub](https://github.com/dimforge/rapier).
2. Clone the repository and make the necessary changes.
3. In order to debug your changes and check that it works, do the following:
   - Run the tests: `cargo test`
   - Run the full local CI check list: `./run-ci-checks.sh`
4. Once you are satisfied with your changes, submit them by [opening a Pull Request](https://github.com/dimforge/rapier/pulls) on GitHub.
5. If that Pull Request does something you need urgently, or if you think it has been forgotten, don't hesitate
   to ask **@sebcrozet** directly [on Discord][discord] for a review.
6. Iterate with the reviewer until the PR gets merged.

[discord]: https://discord.gg/vt9DJSW
