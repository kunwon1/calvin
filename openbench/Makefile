# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# How OpenBench builds Calvin: `make EXE=NAME`, in this folder, leaves the
# program NAME here. With EVALFILE=FILE, that network is built in, in place of
# the best one. To build Calvin yourself, use `cargo build --release`.

EXE ?= calvin-openbench
SUFFIX :=
ifeq ($(OS),Windows_NT)
SUFFIX := .exe
endif
NAME := $(patsubst %.exe,%,$(EXE))

export EVALFILE

.PHONY: build
build:
	cargo build --release --locked --package calvin --features tuning --manifest-path ../Cargo.toml --target-dir ../target
	cp ../target/release/calvin$(SUFFIX) $(NAME)$(SUFFIX)
