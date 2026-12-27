# Publishing

For the maintainer. Do step 1 first; the others are independent.

## 1. GitHub release (app, extension files and terminal command)

```bash
git tag v0.1.0
git push origin v0.1.0
```

The [Release workflow](../.github/workflows/release.yml) builds everything for Windows, macOS and Linux and creates the release. The download links in the README work from then on.

## 2. VS Code Marketplace

1. Sign in at <https://marketplace.visualstudio.com/manage> with a Microsoft account and choose **Create publisher**. The ID must be `beelzebub536`, the `publisher` in [package.json](../extensions/vscode/package.json). If it is taken, pick another, change that field and release again.
2. Choose **New extension → Visual Studio Code** and upload the four `snapshot-vscode-*.vsix` files from the GitHub release, one after the other. Each is one platform of the same version.

No access token is needed for this. To publish from GitHub Actions later, use **Trusted Publishing** on the same page.

## 3. Open VSX (Cursor, Windsurf, VSCodium)

1. Create an account at <https://accounts.eclipse.org> with your GitHub username filled in, log in at <https://open-vsx.org> with GitHub, and accept the Publisher Agreement under Settings.
2. Create an access token under Settings → Access Tokens, then, in the folder with the `.vsix` files:

```bash
read -rs OVSX_PAT && export OVSX_PAT
npx ovsx create-namespace beelzebub536
npx ovsx publish -i snapshot-vscode-*.vsix
```

## 4. crates.io (`cargo install codebase-snapshot`)

Log in at <https://crates.io> with GitHub, create a token, then:

```bash
cargo login
cargo publish -p codebase-snapshot-core
cargo publish -p codebase-snapshot
```

## Next versions

Change the version in `Cargo.toml` (and the `codebase-snapshot-core` dependency in `crates/snapshot-cli/Cargo.toml`), `extensions/vscode/package.json`, `apps/desktop/package.json` and `apps/desktop/src-tauri/tauri.conf.json`, add a section to `CHANGELOG.md`, commit, and push a new tag. The workflow stops if a version doesn't match the tag.
