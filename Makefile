.PHONY: dev test lint bench web wasm wasm-bench wasm-check bench-web probe smoke ledger-check e2e contracts nft-smoke campaign-dev campaign-smoke

# GAUDY_NETWORK picks the network a build compiles in: testnet unless .env
# says mainnet. Deployed builds are always mainnet.
-include .env
export GAUDY_NETWORK

# The page on http://localhost:8644/, and what it needs: the module and the wallet kit.
dev: wasm
	cd web && bun install && bun run build && bun dev.ts

# The contracts' tests import the placeholder's Wasm, so it is built first.
test:
	cargo test --workspace
	cd web && bun test src
	cd contracts && stellar contract build --package gaudy-placeholder -q && cargo test

# The module again for the browser, whose kernels only compile there.
lint:
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy -p gaudy-web --features bench --target wasm32-unknown-unknown -- -D warnings
	cargo fmt --all --check
	cd contracts && stellar contract build --package gaudy-placeholder -q \
		&& cargo clippy --all-targets -- -D warnings && cargo fmt --all --check
	cd worker && bun install && bun run check

bench:
	cargo bench -p vanity-fast

# The site, into web/out, from web/ and the module `make wasm` left in web/pkg:
# every file but the pages named by a hash of its content, every URL relative,
# and the CSP in _headers (web/build.ts).
web:
	cd web && bun install && bun build.ts

# Builds the browser module, 32-bit limbs and SIMD128 (.cargo/config.toml):
# $(call module,<cargo flags>,<output directory>).
wasm_features := --enable-bulk-memory --enable-multivalue --enable-mutable-globals \
	--enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext --enable-simd
define module
cargo build -q --profile web --target wasm32-unknown-unknown -p gaudy-web $(1)
wasm-bindgen --target web --no-typescript --out-name gaudy --out-dir $(2) \
	$(or $(3),target)/wasm32-unknown-unknown/web/gaudy_web.wasm
wasm-opt -O3 $(wasm_features) $(2)/gaudy_bg.wasm -o $(2)/gaudy_bg.wasm
endef

# The shipped module, into web/pkg/ for the page, its workers and the tests.
wasm:
	$(call module,,web/pkg)
	@printf 'web/pkg/gaudy_bg.wasm %d bytes, %d gzipped\n' $$(wc -c < web/pkg/gaudy_bg.wasm) $$(gzip -9c web/pkg/gaudy_bg.wasm | wc -c)

# The same module with the bench's exports, in a target directory of its own,
# so that it can never end up in web/pkg/.
wasm-bench:
	$(call module,--features bench --target-dir target/bench,web/bench/pkg,target/bench)

# The module as the browser runs it, in V8 (Node) and JavaScriptCore (Bun).
# First, that its randomness comes from the browser alone, and that a broken
# generator stops it. Then its kernels: every hit of a few short hunts
# derived again the slow way, and as many hits as the odds give.
wasm-check: wasm-bench
	node web/bench/random.js
	bun web/bench/random.js
	node web/bench/check.js
	bun web/bench/check.js

# The bench page on every interface, so a phone on the same network can run it.
bench-web: wasm-bench
	bun web/bench/serve.ts

# The site is the whole content of the `pages` branch, which Radicle Pages
# serves at gaudy.dev and consulting-manao.radicle.page/gaudy/. That branch is
# checked out once as an orphan worktree in `pages/`, so a deployment is the
# build in web/out copied there, committed and pushed. The build holds only
# what is served, and only a mainnet build is published: the check loads the
# built module and asks it its network.
pages_dir := pages
site ?= https://gaudy.dev/
out_network = cd web/out && bun -e 'const [glue] = new Bun.Glob("gaudy-*.js").scanSync(), \
	[wasm] = new Bun.Glob("pkg/*.wasm").scanSync(); const m = await import("./" + glue); \
	m.initSync({ module: await Bun.file(wasm).bytes() }); console.log(m.site().network)'

.PHONY: pages-init deploy-pages live

pages-init:
	rad id update --title "Configure the pages canonical branch" \
		--description "Radicle Pages serves the site from refs/heads/pages" \
		--payload xyz.radicle.crefs rules \
		'{"refs/heads/pages": {"allow": "delegates", "threshold": 1}}'
	rad sync
	git worktree add --orphan -b $(pages_dir) $(pages_dir)

deploy-pages:
	@test -e $(pages_dir)/.git || { echo "run 'make pages-init' first"; exit 1; }
	@test -z "$$(git status --porcelain)" \
		|| { echo "commit first: a publish names the commit it was built from"; exit 1; }
	$(MAKE) wasm web
	@net=$$($(out_network)) && test "$$net" = mainnet \
		|| { echo "web/out is a $$net build: run 'make deploy-pages GAUDY_NETWORK=mainnet'"; exit 1; }
	find $(pages_dir) -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
	cp -R web/out/. $(pages_dir)/
	git -C $(pages_dir) add -A
	git -C $(pages_dir) commit -q -m "Publish $(shell git rev-parse --short HEAD)" \
		|| echo "the build is identical, publishing it again"
	git -C $(pages_dir) push rad $(pages_dir)

# Whether the site serves what `pages` holds, a minute of cache aside: the
# page, which names every hashed file, and the page's bundle it names.
live:
	@app=$$(grep -o 'app-[a-z0-9]*\.js' $(pages_dir)/index.html) \
		&& curl -fsS $(site) | cmp -s - $(pages_dir)/index.html \
		&& curl -fsS $(site)$$app | cmp -s - $(pages_dir)/$$app \
		&& echo "live is the pages branch" || { echo "live differs from the pages branch"; exit 1; }

# Every RPC, Horizon and Kraken endpoint the page calls, before a deploy.
probe:
	cd scripts && bun install && bun probe-rpc.ts

# Real sales on testnet through the module and the page's sale code, with a
# throwaway friendbot wallet.
smoke: wasm
	cd scripts && bun install && bun smoke.ts

# The campaign's contracts, for Soroban, in a workspace of their own.
contracts:
	cd contracts && stellar contract build

# The campaign's contracts on testnet with the real registry, freshly
# deployed: a C and a G sale, their tokens and names, a consent that never
# came, a taken word, a squatted name, no transfers, the supply's end.
nft-smoke: contracts
	cd scripts && bun install && bun nft-smoke.ts

# The campaign's server, ready for `wrangler dev` on testnet: a throwaway
# operator that the NFT contract's admin adds, in worker/.dev.vars. The
# server itself runs as the launch configuration `campaign`, on port 8645.
campaign-dev: wasm
	cd scripts && bun install && bun campaign-dev.ts
	cd worker && bun install

# Campaign sales on testnet through that server, which must be running.
campaign-smoke:
	cd scripts && bun install && bun campaign-smoke.ts

# `gaudy ledger sync` on testnet's own sales, which `make smoke` adds to.
ledger-check:
	cargo test -p gaudy-cli --test ledger -- --ignored

# The built site end to end in headless Chromium, under its CSP, on testnet:
# G and C bought at either end with a stub wallet, BOUGHT and RECEIPT, the
# real wallet picker, no call before a grab, every RPC down; and the GPU, its
# finds sold, or left out when it is wrong.
e2e: wasm web
	cd web/e2e && bun install && bunx playwright test
