# Shortcuts over cargo. Cargo is the build system; nothing here is needed
# to build, test or package the app.
#
# JOBS caps cargo's parallel jobs: unlimited builds of this workspace have
# run out of memory. Override with `make test JOBS=12`.

JOBS ?= 6
CARGO := cargo
CARGO_FLAGS := -j $(JOBS) --locked

.PHONY: help build release test frames lint fmt dev-install package hooks clean

help:
	@echo "make build        debug build of the workspace"
	@echo "make release      release build of nexusd and nexusctl"
	@echo "make test         every test, including the golden frames"
	@echo "make frames       regenerate the golden frames after a deliberate change"
	@echo "make lint         rustfmt check and clippy, as CI runs them"
	@echo "make fmt          format the code"
	@echo "make dev-install  build and run this checkout as your user service"
	@echo "make package      build the Arch package into target/dist (no root)"
	@echo "make hooks        use the repository's git hooks (pre-push runs lint and test)"
	@echo "make clean        cargo clean"

build:
	$(CARGO) build $(CARGO_FLAGS) --workspace

release:
	$(CARGO) build $(CARGO_FLAGS) --release -p nexusd -p nexusctl

test:
	$(CARGO) test $(CARGO_FLAGS) --workspace

frames:
	NEXUS_UPDATE_FRAMES=1 $(CARGO) test $(CARGO_FLAGS) -p nexus-core --test frames

lint:
	$(CARGO) fmt --all --check
	$(CARGO) clippy $(CARGO_FLAGS) --workspace --all-targets -- -D warnings

fmt:
	$(CARGO) fmt --all

dev-install:
	CARGO_BUILD_JOBS=$(JOBS) scripts/nexusd-dev-install.sh

package:
	CARGO_BUILD_JOBS=$(JOBS) packaging/nexusd/arch/build-local.sh

hooks:
	git config core.hooksPath scripts/hooks

clean:
	$(CARGO) clean
