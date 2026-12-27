# GitHub Pages Deployment Configuration

The documentation website in `documentation/` is built with **VitePress** and deployed via `.github/workflows/deploy-docs.yml`.

## 1. One-Time Repository Setup

1. Push the repository to GitHub (e.g. `origin/main`).
2. Open **Settings → Pages** in the GitHub repository.
3. Under **Build and deployment → Source**, select **GitHub Actions**.
4. If your GitHub repository name is **not** `APIResilience-X`, update `base` in `documentation/.vitepress/config.mts` to `"/<your-repo-name>/"`.

## 2. Workflow Behaviour (`.github/workflows/deploy-docs.yml`)

- Triggers on pushes to `main` touching `documentation/**` or `.github/workflows/deploy-docs.yml`, plus manual `workflow_dispatch`.
- Uses minimum permissions: `contents: read`, `pages: write`, `id-token: write`.
- Runs `npm ci` and `npm run docs:build` inside `documentation/` (`ignoreDeadLinks: false` fails the build on any broken internal link).
- Uploads `documentation/.vitepress/dist` and deploys via `actions/deploy-pages@v4`.
