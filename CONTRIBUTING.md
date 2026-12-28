# Contributing to SnapKit

Thanks for your interest in SnapKit. Bug reports, feature ideas, documentation fixes, and code are all welcome.

## Report a bug or suggest a feature

[Open an issue](https://github.com/MichelGSS/snapkit/issues/new/choose) and pick the template that fits. For bugs, include:

- What you were doing, what you expected, and what happened.
- Your operating system and its version, the number of monitors, and their scaling.
- A screenshot or a short recording, if it helps. Remember to hide anything private.

Please search the existing issues first.

## Improve the documentation

The user guide lives in [`docs/`](docs/README.md) and follows the [Diátaxis](https://diataxis.fr) framework:

| Folder | Content | Write it as… |
|---|---|---|
| `docs/tutorials/` | Learning-oriented lessons | A guided lesson with a concrete result |
| `docs/how-to/` | Goal-oriented procedures | Numbered steps for one task |
| `docs/reference/` | Facts to look up | Tables and lists, no instructions |
| `docs/explanation/` | Background and reasons | Discussion, no steps |

Follow the [Microsoft Writing Style Guide](https://learn.microsoft.com/style-guide/welcome/):

- Address the reader as **you**, and use active voice and the present tense.
- Use sentence case for titles, headings, table headers, and link text.
- Use the serial comma. Don't use dashes to join parts of a sentence or for ranges: write "25% to 400%".
- Write UI labels in **bold**, exactly as they appear in the English interface.
- Use **select** for buttons, menus, and options, **press** for keys, and **drag** for mouse drags.
- Write key combinations as **Ctrl+Shift+S**.
- Keep one action per numbered step.

## Contribute code

### Set up

1. Install [Rust](https://rustup.rs) (stable) and the [prerequisites for your system](docs/how-to/build-from-source.md#prerequisites): Windows, macOS, or Linux.
2. Fork and clone the repository.
3. Run `cargo run` to build and start SnapKit.
4. Optionally, [add OCR and video](docs/how-to/build-from-source.md#add-ocr-and-video).

### Make a change

1. Create a branch from `main`.
2. Keep the change focused on one thing.
3. Add or update tests next to the code you change (`#[cfg(test)] mod tests` at the end of each file).
4. Run the tests:

   ```bash
   cargo test
   ```

5. Update the user guide in `docs/` if the change affects what users see or do.
6. Open a pull request that explains the problem and the solution.

### Code guidelines

- **No new network access.** SnapKit is 100% local. The update check is the only connection it makes, and features that need a server don't fit the project.
- **Every user-facing text in both languages.** Write it with the `t!` or `tf!` macro, Portuguese first and English second: `t!("Copiar", "Copy")`. See [`src/i18n.rs`](src/i18n.rs).
- **Comments in English**, explaining why rather than what.
- **Match the surrounding style.** The code isn't run through `cargo fmt`, so keep lines and layout consistent with the file you're editing.
- **Operating system calls** go in the platform layer: [`src/platform/windows.rs`](src/platform/windows.rs) for Windows, [`src/platform/macos.rs`](src/platform/macos.rs) for macOS, and [`src/platform/linux.rs`](src/platform/linux.rs) for Linux, each `unsafe` block with a `SAFETY:` comment. The rest of the code uses the shared API in [`src/platform/mod.rs`](src/platform/mod.rs).
- **Original work only.** Don't copy code, icons, texts, or layouts from other screen capture products.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).

Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
