CARGO ?= cargo
CARGO_TARGET_DIR ?= target
# Keep the target directory intact when it contains spaces.
CARGO_OUTPUT := $(if $(filter /%,$(firstword $(CARGO_TARGET_DIR))),$(CARGO_TARGET_DIR),$(CURDIR)/$(CARGO_TARGET_DIR))
quote_path = '$(subst ','"'"',$(1))'
cargo_binary = CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) PYTHONDONTWRITEBYTECODE=1 \
	python3 tools/cargo_binary.py $(1) $(CARGO) build --offline $(2) --bin $(1)
BUILD_DIR := build
TARGET := $(BUILD_DIR)/dwm-port
ROM := Dragon_Warrior_Monsters.gbc
ROM_INPUTS := $(ROM) tools/extract_monsters.py tools/atomic_output.py
STORY_INPUTS := tools/extract_story.py tools/extract_graphics.py tools/rom_lz.py

.PHONY: all check check-quiet clean run format lint FORCE

all: $(TARGET)

# Cargo tracks Rust, extractor, ROM, and data inputs. FORCE lets Cargo perform
# that incremental check even when this compatibility executable already exists.
$(TARGET): FORCE
	@set -e; \
	executable=$$($(call cargo_binary,dwm-port,--release)); \
	mkdir -p "$(BUILD_DIR)"; \
	if test -x "$@" && cmp -s "$$executable" "$@"; then exit 0; fi; \
	stage=$$(mktemp "$@.new.XXXXXX"); \
	trap 'rm -f -- "$$stage"' EXIT; \
	install -m755 "$$executable" "$$stage"; \
	mv -fT -- "$$stage" "$@"

FORCE:

run: all
	"./$(TARGET)"

check:
	CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) test --offline
	@set -e; \
	probe=$$($(call cargo_binary,combat-probe,)); \
	DWM_COMBAT_PROBE="$$probe" PYTHONDONTWRITEBYTECODE=1 python3 -m tests
	SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy SDL_RENDER_DRIVER=software CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) test --offline -- --ignored --test-threads=1

check-quiet:
	CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) test --offline -q
	@set -e; \
	probe=$$($(call cargo_binary,combat-probe,-q)); \
	DWM_COMBAT_PROBE="$$probe" PYTHONDONTWRITEBYTECODE=1 python3 -m tests
	SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy SDL_RENDER_DRIVER=software CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) test --offline -q -- --ignored --test-threads=1

format:
	$(CARGO) fmt --all

lint:
	CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) clippy --offline --all-targets -- -D warnings

clean:
	rm -f -- $(call quote_path,$(TARGET))
	CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) clean --offline -p dwm-port
	CARGO_TARGET_DIR=$(call quote_path,$(CARGO_OUTPUT)) $(CARGO) clean --offline -p dwm-port --release

data/monster_species.json: $(ROM_INPUTS)
	python3 tools/extract_monsters.py $(ROM) --output $@

data/enemy_stats.json: $(ROM_INPUTS) tools/extract_enemy_stats.py
	python3 tools/extract_enemy_stats.py $(ROM) --output $@

data/progression.json: $(ROM_INPUTS) tools/extract_progression.py
	python3 tools/extract_progression.py $(ROM) --output $@

data/skills.json: $(ROM_INPUTS) tools/extract_skills.py
	python3 tools/extract_skills.py $(ROM) --output $@

data/breeding.json: $(ROM_INPUTS) data/monster_species.json tools/extract_breeding.py
	python3 tools/extract_breeding.py $(ROM) data/monster_species.json --output $@

data/gate_generation.json: $(ROM_INPUTS) tools/extract_gate_data.py tools/extract_battle_text.py $(STORY_INPUTS)
	python3 tools/extract_gate_data.py $(ROM) --output $@

data/items.json: $(ROM_INPUTS) tools/extract_items.py
	python3 tools/extract_items.py $(ROM) --output $@

data/battle_text.json: $(ROM_INPUTS) tools/extract_battle_text.py $(STORY_INPUTS)
	python3 tools/extract_battle_text.py $(ROM) --output $@

