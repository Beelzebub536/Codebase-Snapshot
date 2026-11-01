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
*.log
package-lock.json
yarn.lock
pnpm-lock.yaml
next-env.d.ts
favicon.ico
codebase_snapshot.*
";

/// Secrets and credentials, in gitignore syntax. Never listed, so no rule, flag, config or override can include them.
pub const NEVER: &str = "\
.env
.env.*
!.env.example
!.env.sample
!.env.template
*.pem
*.key
*.p12
*.pfx
*.jks
*.keystore
*.kdbx
id_rsa
id_dsa
id_ecdsa
id_ed25519
.ssh/
**/.aws/credentials
.npmrc
.pypirc
.netrc
.git-credentials
.htpasswd
*.tfstate
*.tfstate.*
";
