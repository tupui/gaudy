.PHONY: test lint bench serve smoke web

test:
	cargo test --workspace

lint:
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --all --check

bench:
	cargo bench -p vanity-fast

# Testnet, from .env (copy .env.example). Release: the curve code is far too slow in debug.
serve: web
	cargo run --release -p vanity-server -- serve

# End to end on testnet with throwaway plaintext keys. Writes a testnet .env if there is none.
smoke:
	cd scripts && bun install && bun smoke.ts

web:
	@if [ -f web/package.json ]; then cd web && bun install && bun run build; else echo "web/ has no package.json"; fi

# The site is the whole content of the `pages` branch, which Radicle Pages
# serves at gaudy.dev and consulting-manao.radicle.page/gaudy/. That branch is
# checked out once as an orphan worktree in `pages/`, so a deployment is the
# page copied there, committed and pushed. Only the static allowlist is copied:
# the mock, lockfiles and screenshots are never served.
pages_dir := pages
site ?= https://gaudy.dev/
site_files := index.html theme.css app.js strkey.js splash.js art-painter.js dist assets legal

.PHONY: pages-init deploy-pages live

pages-init:
	rad id update --title "Configure the pages canonical branch" \
		--description "Radicle Pages serves the site from refs/heads/pages" \
		--payload xyz.radicle.crefs rules \
		'{"refs/heads/pages": {"allow": "delegates", "threshold": 1}}'
	rad sync
	git worktree add --orphan -b $(pages_dir) $(pages_dir)

deploy-pages: web
	@test -e $(pages_dir)/.git || { echo "run 'make pages-init' first"; exit 1; }
	@test -z "$$(git status --porcelain -- web Makefile)" \
		|| { echo "commit web/ first: a publish names the commit it was built from"; exit 1; }
	find $(pages_dir) -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
	cd web && cp -R $(site_files) ../$(pages_dir)/
	git -C $(pages_dir) add -A
	git -C $(pages_dir) commit -q -m "Publish $(shell git rev-parse --short HEAD)" \
		|| echo "the build is identical, publishing it again"
	git -C $(pages_dir) push rad $(pages_dir)

# Whether the site serves what `pages` holds, a minute of cache aside.
live:
	@curl -fsS $(site)app.js | cmp -s - $(pages_dir)/app.js \
		&& curl -fsS $(site)dist/wallet.js | cmp -s - $(pages_dir)/dist/wallet.js \
		&& echo "live is the pages branch" || { echo "live differs from the pages branch"; exit 1; }
