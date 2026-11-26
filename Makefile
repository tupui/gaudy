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
