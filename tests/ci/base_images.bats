#!/usr/bin/env bats
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 100monkeys.ai
#
# scripts/ci/base-images.sh: every third-party image comes from
# ghcr.io/100monkeys-ai/mirror, pinned by digest. These tests name that
# rule. The script on this commit still allows public.ecr.aws, so the
# tests that require the mirror are red.

GUARD="$BATS_TEST_DIRNAME/../../scripts/ci/base-images.sh"

setup() {
    DIR="$(mktemp -d)"
}

teardown() {
    rm -rf "$DIR"
}

dockerfile() {
    printf '%s\n' "$@" >"$DIR/Dockerfile"
}

@test "a short name is refused, naming the file and line" {
    dockerfile "# base" "FROM ubuntu:24.04"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
    [[ "$output" == *"file=$DIR/Dockerfile,line=2::FROM ubuntu:24.04"* ]]
}

@test "docker.io named in full is refused" {
    dockerfile "FROM docker.io/library/debian:bookworm-slim@sha256:7c7b2c966bc9ee8cedfeef67e0e279108992c77681fa595db4a9d65c06ccc587"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
}

@test "a user image on Docker Hub is refused" {
    dockerfile "FROM someone/tool:1.0"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
}

@test "a base ARG defaulting to docker.io is refused" {
    dockerfile "ARG PYTHON_IMAGE=docker.io/library/python:3.11-slim" "FROM \${PYTHON_IMAGE}"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
    [[ "$output" == *"ARG PYTHON_IMAGE"* ]]
}

@test "a FROM naming an undeclared ARG is refused" {
    dockerfile "FROM \${BASE_IMAGE}"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
}

@test "a later stage, scratch, --platform, a declared ARG, our image and a pinned mirror pass" {
    dockerfile \
        "ARG BASE_IMAGE=ghcr.io/100monkeys-ai/mirror/public.ecr.aws/docker/library/debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e" \
        "FROM --platform=linux/amd64 ghcr.io/100monkeys-ai/mirror/public.ecr.aws/docker/library/rust:1.98.1@sha256:a8a5f0a1e5fe7dfe1d352591e4a1c7dd2c08fd70475cae872cf3458ba0df0546 AS builder" \
        "FROM \${BASE_IMAGE} AS runtime" \
        "FROM builder" \
        "FROM scratch" \
        "FROM ghcr.io/100monkeys-ai/aegis-runtime:latest" \
        "FROM localhost/aegis-pgbouncer:ci"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 0 ]
    [ -z "$output" ]
}

@test "a pinned image from any other registry is refused and its mirror is named" {
    dockerfile \
        "FROM public.ecr.aws/docker/library/node:22-alpine@sha256:1111111111111111111111111111111111111111111111111111111111111111" \
        "FROM quay.io/example/tool:1@sha256:2222222222222222222222222222222222222222222222222222222222222222" \
        "FROM ghcr.io/someone-else/tool:1@sha256:3333333333333333333333333333333333333333333333333333333333333333"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
    [[ "$output" == *"line=1::FROM public.ecr.aws/docker/library/node:22-alpine@sha256:1111111111111111111111111111111111111111111111111111111111111111 is not from ghcr.io/100monkeys-ai/"* ]]
    [[ "$output" == *"use ghcr.io/100monkeys-ai/mirror/public.ecr.aws/docker/library/node@sha256:1111111111111111111111111111111111111111111111111111111111111111"* ]]
    [[ "$output" == *"line=2::FROM quay.io/example/tool:1@sha256:2222222222222222222222222222222222222222222222222222222222222222 is not from ghcr.io/100monkeys-ai/"* ]]
    [[ "$output" == *"line=3::FROM ghcr.io/someone-else/tool:1@sha256:3333333333333333333333333333333333333333333333333333333333333333 is not from ghcr.io/100monkeys-ai/"* ]]
}

@test "an unpinned mirror image is refused" {
    dockerfile "FROM ghcr.io/100monkeys-ai/mirror/public.ecr.aws/docker/library/node:22-alpine"
    run bash "$GUARD" "$DIR/Dockerfile"
    [ "$status" -eq 1 ]
    [[ "$output" == *"is not pinned by digest"* ]]
}

@test "setup-buildx with no image is refused" {
    printf '%s\n' "      - uses: docker/setup-buildx-action@v3" >"$DIR/ci.yml"
    run bash "$GUARD" "$DIR/ci.yml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"docker/setup-buildx-action pulls moby/buildkit from docker.io"* ]]
}

@test "setup-qemu with no image is refused" {
    printf '%s\n' "      - uses: docker/setup-qemu-action@v3" >"$DIR/ci.yml"
    run bash "$GUARD" "$DIR/ci.yml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"docker/setup-qemu-action pulls tonistiigi/binfmt from docker.io"* ]]
}

@test "with no arguments every Dockerfile under the directory is checked" {
    mkdir -p "$DIR/docker" "$DIR/target"
    echo "FROM ubuntu:24.04" >"$DIR/docker/Dockerfile.runtime"
    echo "FROM ubuntu:24.04" >"$DIR/target/Dockerfile"
    run bash -c "cd '$DIR' && bash '$GUARD'"
    [ "$status" -eq 1 ]
    [[ "$output" == *"docker/Dockerfile.runtime"* ]]
    [[ "$output" != *"target/Dockerfile"* ]]
}

@test "a workflow's service image on docker.io is refused, naming the line" {
    printf '%s\n' "jobs:" "  test:" "    services:" "      postgres:" \
        "        image: postgres:15-alpine@sha256:f7d23353e1b15400d22ebe31189f4d314b87a4c129cc400c8c2d8d4ca127bf81" >"$DIR/ci.yml"
    run bash "$GUARD" "$DIR/ci.yml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"file=$DIR/ci.yml,line=5::image: postgres:15-alpine"* ]]
}

@test "a workflow image from another registry is refused, and an expression passes" {
    printf '%s\n' "jobs:" "  test:" "    container:" \
        "      image: \"public.ecr.aws/docker/library/postgres:16@sha256:a58e0deb74f7f4e9241cabc21dc18b9ba9d1e6d311fe099edbfd52fc8692c811\"" \
        "    services:" "      x:" "        image: \${{ matrix.image }}" >"$DIR/ci.yaml"
    run bash "$GUARD" "$DIR/ci.yaml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"is not from ghcr.io/100monkeys-ai/"* ]]
    [[ "$output" == *"use ghcr.io/100monkeys-ai/mirror/public.ecr.aws/docker/library/postgres@sha256:a58e0deb74f7f4e9241cabc21dc18b9ba9d1e6d311fe099edbfd52fc8692c811"* ]]
    [[ "$output" != *"matrix.image"* ]]
}

@test "with no arguments the workflows are checked too" {
    mkdir -p "$DIR/.github/workflows"
    printf '%s\n' "      postgres:" "        image: postgres:16" >"$DIR/.github/workflows/ci.yml"
    run bash -c "cd '$DIR' && bash '$GUARD'"
    [ "$status" -eq 1 ]
    [[ "$output" == *".github/workflows/ci.yml,line=2"* ]]
}

@test "a runtime registry's short name is refused" {
    printf '%s\n' "spec:" "  runtimes:" "    python:" "      \"3.11\":" "        image: \"python:3.11-slim\"" >"$DIR/runtime-registry.yaml"
    run bash "$GUARD" "$DIR/runtime-registry.yaml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"line=5::image: python:3.11-slim"* ]]
}

@test "a template is checked for the literal it falls back to" {
    printf '%s\n' "      image: '{{{default input.build_image \"node:24-bookworm\"}}}'" \
        "      image: \"{{input.test_image}}\"" \
        "      image: '{{{default input.build_image \"public.ecr.aws/docker/library/node:24-bookworm\"}}}'" >"$DIR/wf.yaml"
    run bash "$GUARD" "$DIR/wf.yaml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"line=1::image: falls back to node:24-bookworm"* ]]
    [[ "$output" != *line=2* ]]
    [[ "$output" == *"line=3::image: falls back to public.ecr.aws/docker/library/node:24-bookworm"* ]]
    [[ "$output" == *"ghcr.io/100monkeys-ai/mirror/"* ]]
}

@test "an image input's default is checked, another input's is not" {
    printf '%s\n' "  inputs:" "      container_image:" "        type: string" "        default: python:3.12-slim" \
        "      language:" "        default: python" >"$DIR/wf.yaml"
    run bash "$GUARD" "$DIR/wf.yaml"
    [ "$status" -eq 1 ]
    [[ "$output" == *"line=4::the default image python:3.12-slim"* ]]
    [[ "$output" != *line=6* ]]
}

@test "a Rust const naming an image is checked" {
    printf '%s\n' '    const DEFAULT_IMAGE: &'"'"'static str = "alpine/git:latest";' \
        'pub const MODEL_IMAGE_PREFIX: &str = "model:";' \
        'const GIT_IMAGE: &str = "ghcr.io/100monkeys-ai/aegis-git:2.49@sha256:0000000000000000000000000000000000000000000000000000000000000000";' >"$DIR/lib.rs"
    run bash "$GUARD" "$DIR/lib.rs"
    [ "$status" -eq 1 ]
    [[ "$output" == *"line=1::const DEFAULT_IMAGE = alpine/git:latest"* ]]
    [[ "$output" != *line=2* && "$output" != *line=3* ]]
}
