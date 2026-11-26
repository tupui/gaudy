.PHONY: test lint bench web wasm wasm-bench bench-web probe smoke

# GAUDY_NETWORK picks the network a build compiles in: testnet unless .env
# says mainnet. Deployed builds are always mainnet.
-include .env
export GAUDY_NETWORK

test:
	cargo test --workspace

lint:
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --all --check

bench:
	cargo bench -p vanity-fast

web:
	@if [ -f web/package.json ]; then cd web && bun install && bun run build; else echo "web/ has no package.json"; fi

# The browser module, in the four builds the phase-1 speed gate compares:
# 64- or 32-bit field limbs, with or without SIMD128. Each build has its own
# target dir, since RUSTFLAGS differ. Output: web/bench/pkg/<build>/.
wasm_builds := field64 field64-simd field32 field32-simd
wasm_features := --enable-bulk-memory --enable-multivalue --enable-mutable-globals \
	--enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext

wasm-bench:
	@for b in $(wasm_builds); do \
		flags='--cfg getrandom_backend="wasm_js"'; opt="$(wasm_features)"; feat="--features bench"; \
		case $$b in *-simd) flags="$$flags -C target-feature=+simd128"; opt="$$opt --enable-simd";; esac; \
		case $$b in field32*) feat="--features bench,field32";; esac; \
		RUSTFLAGS="$$flags" cargo build -q --release --target wasm32-unknown-unknown -p gaudy-web $$feat \
			--target-dir target/wasm-$$b || exit 1; \
		wasm-bindgen --target web --no-typescript --out-name gaudy --out-dir web/bench/pkg/$$b \
			target/wasm-$$b/wasm32-unknown-unknown/release/gaudy_web.wasm || exit 1; \
		wasm-opt -O3 $$opt web/bench/pkg/$$b/gaudy_bg.wasm -o web/bench/pkg/$$b/gaudy_bg.wasm || exit 1; \
		printf '%-14s %7d bytes, %6d gzipped\n' $$b $$(wc -c < web/bench/pkg/$$b/gaudy_bg.wasm) \
			$$(gzip -9c web/bench/pkg/$$b/gaudy_bg.wasm | wc -c); \
	done

# The shipped module: 32-bit limbs and SIMD128, into web/pkg/ for the page,
# its workers and the Node smoke test.
wasm:
	RUSTFLAGS='--cfg getrandom_backend="wasm_js" -C target-feature=+simd128' cargo build -q --release \
		--target wasm32-unknown-unknown -p gaudy-web --features field32 --target-dir target/wasm-field32-simd
	wasm-bindgen --target web --no-typescript --out-name gaudy --out-dir web/pkg \
		target/wasm-field32-simd/wasm32-unknown-unknown/release/gaudy_web.wasm
	wasm-opt -O3 $(wasm_features) --enable-simd web/pkg/gaudy_bg.wasm -o web/pkg/gaudy_bg.wasm
	@printf 'web/pkg/gaudy_bg.wasm %d bytes, %d gzipped\n' $$(wc -c < web/pkg/gaudy_bg.wasm) $$(gzip -9c web/pkg/gaudy_bg.wasm | wc -c)

# The bench page on every interface, so a phone on the same network can run it.
bench-web: wasm-bench
	bun web/bench/serve.ts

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

# Every RPC, Horizon and Kraken endpoint the page calls, before a deploy.
probe:
	cd scripts && bun install && bun probe-rpc.ts

# Real sales on testnet through the module and the page's sale code, with a
# throwaway friendbot wallet.
smoke: wasm
	cd scripts && bun install && bun smoke.ts
