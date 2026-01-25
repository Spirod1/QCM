# Makefile for QCM native library with SIMD support
# Build standalone tests for the native library

CC = gcc
NASM = nasm
CFLAGS = -Wall -Wextra -O3 -std=c11 -Iinclude
NASMFLAGS = -f elf64
LDFLAGS = 

# Enable ASM by default (set ENABLE_ASM=0 to disable)
ENABLE_ASM ?= 1

# Source files
C_SRCS = src/base64_32.c src/ct_eq.c src/expk.c src/cpuid_detect.c
C_OBJS = $(C_SRCS:.c=.o)

# Assembly files
ASM_SRCS = src/simd_ct_eq_32.asm src/simd_base64.asm
ASM_OBJS = $(ASM_SRCS:.asm=.o)

# Test files
TEST_SRCS = tests/test_simd.c
TEST_OBJS = $(TEST_SRCS:.c=.o)

# Library output
LIBNAME = libqcm_native.a
TESTBIN = tests/test_simd

# Conditional assembly compilation
ifeq ($(ENABLE_ASM),1)
    CFLAGS += -DQCM_NATIVE_ASM
    ALL_OBJS = $(C_OBJS) $(ASM_OBJS)
else
    ALL_OBJS = $(C_OBJS)
endif

.PHONY: all clean test

all: $(LIBNAME)

# Compile C sources
%.o: %.c
	$(CC) $(CFLAGS) -c $< -o $@

# Compile ASM sources
%.o: %.asm
	$(NASM) $(NASMFLAGS) $< -o $@

# Create static library
$(LIBNAME): $(ALL_OBJS)
	ar rcs $@ $^
	@echo "Built $(LIBNAME) with ENABLE_ASM=$(ENABLE_ASM)"

# Build test binary
$(TESTBIN): $(TEST_OBJS) $(LIBNAME)
	$(CC) $(CFLAGS) $< -L. -lqcm_native -o $@

test: $(TESTBIN)
	@echo "Running native tests..."
	./$(TESTBIN)

clean:
	rm -f $(C_OBJS) $(ASM_OBJS) $(TEST_OBJS) $(LIBNAME) $(TESTBIN)

# Rebuild everything
rebuild: clean all

# Show build configuration
info:
	@echo "Build Configuration:"
	@echo "  CC:         $(CC)"
	@echo "  NASM:       $(NASM)"
	@echo "  CFLAGS:     $(CFLAGS)"
	@echo "  ENABLE_ASM: $(ENABLE_ASM)"
	@echo "  C_SRCS:     $(C_SRCS)"
	@echo "  ASM_SRCS:   $(ASM_SRCS)"
	@echo "  ALL_OBJS:   $(ALL_OBJS)"
