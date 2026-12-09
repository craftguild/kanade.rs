include standards/make/common.mk

.PHONY: deps tools contracts web-test
deps:
	cargo fetch --locked
	npm --prefix web ci
	npm --prefix web run codegen
contracts:
	.tools/chigiri rust update --manifest chigiri.toml
	.tools/chigiri rust check --manifest chigiri.toml
	npm --prefix web run codegen
web-test:
	npm --prefix web run test:e2e
tools:
	node web/scripts/setup-tools.mjs
