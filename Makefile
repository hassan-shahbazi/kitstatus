PREFIX ?= $(HOME)
LIBEXEC := $(PREFIX)/.local/libexec/kitstatus
CONFIG_DIR ?= $(PREFIX)/.config/kitstatus
UNIT_DIR := $(PREFIX)/.config/systemd/user

# The modules of the other platform do not build here; flake.nix has the same lists.
ifeq ($(shell uname),Darwin)
OTHER := scratchpad sway
else
OTHER := display-lock slack spaceman
endif
CRATES := --workspace $(addprefix --exclude ,$(OTHER))

.DEFAULT_GOAL := help
.PHONY: help install uninstall test

help: ## Show this help (default)
	@grep -E '^[a-z]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}'

install: ## Install the bar and its modules; keeps an existing config
	@cargo build --release --locked --target-dir target $(CRATES)
	@mkdir -p "$(PREFIX)/.local/bin" "$(LIBEXEC)" "$(CONFIG_DIR)"
	@find target/release -maxdepth 1 -type f -perm -u+x -exec install -m 755 {} "$(LIBEXEC)" \;
	@install -m 755 kitstatus "$(PREFIX)/.local/bin"
	@for f in config.json kitty/panel.conf; do [ -e "$(CONFIG_DIR)/$${f##*/}" ] || install -m 644 "$$f" "$(CONFIG_DIR)"; done
ifneq ($(shell uname),Darwin)
	@install -m 755 modules/calendar/calendar-events.py "$(LIBEXEC)/calendar-events"
	@mkdir -p "$(UNIT_DIR)"
	@install -m 644 kitstatus.service "$(UNIT_DIR)"
endif

uninstall: ## Remove the bar and its modules; keeps the config
	@rm -rf "$(LIBEXEC)"
	@rm -f "$(PREFIX)/.local/bin/kitstatus" "$(UNIT_DIR)/kitstatus.service"

test: ## Run the unit tests of this platform's modules
	@cargo test --locked $(CRATES)
ifneq ($(shell uname),Darwin)
	@python3 modules/calendar/test_calendar_events.py
endif
