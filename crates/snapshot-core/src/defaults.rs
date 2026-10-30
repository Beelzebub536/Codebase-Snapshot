/// Built-in ignore patterns in gitignore syntax. Lowest precedence: any ignore file can re-include with `!`.
pub const DEFAULT_IGNORES: &str = "\
.git/
node_modules/
.next/
.vercel/
__pycache__/
.venv/
venv/
dist/
build/
target/
.cache/
coverage/
.DS_Store
.env
.env.*
!.env.example
*.log
package-lock.json
yarn.lock
pnpm-lock.yaml
next-env.d.ts
favicon.ico
codebase_snapshot.md
codebase_snapshot.txt
";
