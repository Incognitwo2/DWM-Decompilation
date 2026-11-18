CARGO ?= cargo
CARGO_TARGET_DIR ?= target
CARGO_OUTPUT := $(abspath $(CARGO_TARGET_DIR))
BUILD_DIR := build
TARGET := $(BUILD_DIR)/dwm-port
ROM := Dragon_Warrior_Monsters.gbc

.PHONY: all check clean run format lint FORCE

all: $(TARGET)

# Cargo tracks Rust, extractor, ROM, and data inputs. FORCE lets Cargo perform
# that incremental check even when this compatibility executable already exists.
$(TARGET): FORCE
	CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) build --offline --release --bin dwm-port
	@mkdir -p "$(BUILD_DIR)"
	install -m755 "$(CARGO_OUTPUT)/release/dwm-port" "$@.new"
	mv -f "$@.new" "$@"

FORCE:

run: all
	"./$(TARGET)"

check:
	CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) test --offline
	CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) build --offline --bin combat-probe
	DWM_COMBAT_PROBE="$(CARGO_OUTPUT)/debug/combat-probe" PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p 'test_*.py'
	SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) test --offline -- --ignored --test-threads=1

format:
	$(CARGO) fmt --all

lint:
	CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) clippy --offline --all-targets -- -D warnings

clean:
	rm -rf "$(BUILD_DIR)"
	CARGO_TARGET_DIR="$(CARGO_OUTPUT)" $(CARGO) clean

data/monster_species.json: $(ROM) tools/extract_monsters.py
	python3 tools/extract_monsters.py $(ROM) --output $@

data/enemy_stats.json: $(ROM) tools/extract_enemy_stats.py
	python3 tools/extract_enemy_stats.py $(ROM) --output $@

data/progression.json: $(ROM) tools/extract_progression.py
	python3 tools/extract_progression.py $(ROM) --output $@

data/skills.json: $(ROM) tools/extract_skills.py
	python3 tools/extract_skills.py $(ROM) --output $@

data/breeding.json: $(ROM) data/monster_species.json tools/extract_breeding.py
	python3 tools/extract_breeding.py $(ROM) data/monster_species.json --output $@

data/gate_generation.json: $(ROM) tools/extract_gate_data.py tools/rom_lz.py
	python3 tools/extract_gate_data.py $(ROM) --output $@

data/items.json: $(ROM) tools/extract_items.py tools/extract_monsters.py
	python3 tools/extract_items.py $(ROM) --output $@

data/battle_text.json: $(ROM) tools/extract_battle_text.py tools/extract_story.py
	python3 tools/extract_battle_text.py $(ROM) --output $@

