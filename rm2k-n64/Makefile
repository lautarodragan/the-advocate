BUILD_DIR = build
SOURCE_DIR = src
N64_MKDFS_ROOT = fs
include $(N64_INST)/include/n64.mk
N64_CFLAGS += $(EXTRA) -O2
all: $(NAME).z64
$(BUILD_DIR)/$(NAME).dfs: $(wildcard fs/*)
$(BUILD_DIR)/$(NAME).elf: $(patsubst src/%.c,$(BUILD_DIR)/%.o,$(wildcard src/*.c))
$(NAME).z64: N64_ROM_TITLE = "$(TITLE)"
$(NAME).z64: N64_ROM_SAVETYPE = sram256k
$(NAME).z64: $(BUILD_DIR)/$(NAME).dfs
# What each file includes, so that a header that changes builds them again.
-include $(wildcard $(BUILD_DIR)/*.d)
