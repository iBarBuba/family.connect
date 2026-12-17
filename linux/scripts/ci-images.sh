#!/usr/bin/env bash
# Family Connect for Linux — the Docker images of ci.yml's `linux` job, kept between runs (#203).
#
#   FC_CI_IMAGES=ghcr.io/<owner>/<repository>/linux-ci scripts/ci-images.sh amd64|arm64
#
# Building them on every run made CI red whenever snapshot.ubuntu.com or Docker Hub was down or
# slow. So each is pulled from the registry if it is there, and otherwise built as scripts/dev.sh,
# package.sh and package-rpm.sh build it, then pushed for the next run. They end up under the names
# those scripts use, which is what FC_PACKAGE_SKIP_IMAGE=1 expects:
#
#   fc-linux-dev, fc-linux-dev:<arch>   docker/Dockerfile: the tests, the .deb and the .tar.gz
#   fc-linux-rpm:<arch>                 docker/Dockerfile.fedora: the .rpm
#   fc-linux-ubuntu:<arch>              the pinned Ubuntu base: the .deb is installed in it
#   fc-linux-fedora:<arch>              the pinned Fedora base: the .rpm is installed in it
#
# A kept image's name carries a hash of what it is made from, so a change to docker/ asks for a new
# name and a stale image is never used. Fedora's archive has no snapshots — its image holds the
# packages of the day it was built — so that name carries the month too, and CI meets a newer
# Fedora within a month rather than at the release.
#
# The registry only saves time: without it, or with one that does not answer, everything is built.
# release-linux.yml does not use it and builds from the pinned sources every time.
#
# FC_CI_TOKEN, when set, signs in to the registry for the run of this script.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"   # linux/

say() { printf '%s\n' "ci-images: $*" >&2; }
die() { say "$*"; exit 1; }
# shellcheck source=package-lib.sh
. "$ROOT/scripts/package-lib.sh"

arch="${1:-}"
case "$arch" in amd64 | arm64) ;; *) die "usage: scripts/ci-images.sh amd64|arm64" ;; esac
# Image names are lower case; a fork's owner need not be.
kept="$(printf '%s' "${FC_CI_IMAGES:-}" | tr '[:upper:]' '[:lower:]')"
[ -n "$kept" ] || die "FC_CI_IMAGES names no registry to keep the images in"

hash12() { openssl dgst -sha256 -r | cut -c1-12; }
# The whole of docker/, which is the build context: whatever a Dockerfile comes to copy is in it.
recipe="$(cd "$ROOT/docker" && for f in *; do printf '%s\n' "$f"; cat "$f"; done | hash12)"

# The base image a Dockerfile pins, as name:tag@sha256:digest.
pinned() {
    local base
    base="$(sed -n 's/^FROM \([a-z]*:[0-9.]*@sha256:[0-9a-f]*\).*$/\1/p' "$ROOT/docker/$1")"
    [ -n "$base" ] || die "docker/$1 does not pin its base image by digest"
    printf '%s' "$base"
}

if [ -n "${FC_CI_TOKEN:-}" ]; then
    host="${kept%%/*}"
    # Quiet unless it fails: docker warns that the sign-in is stored unencrypted, and the trap
    # removes it as soon as the images are here, before anything of the tree's runs.
    trap 'docker logout "$host" >/dev/null 2>&1 || true' EXIT
    if ! output="$(printf '%s' "$FC_CI_TOKEN" | docker login "$host" -u "${GITHUB_ACTOR:-ci}" --password-stdin 2>&1)"; then
        say "could not sign in to $host, so nothing built here is kept: $output"
    fi
fi

# image LOCAL NAME BUILD…: LOCAL pulled as NAME, or made by running BUILD… and pushed as NAME.
image() {
    local tag="$1" name="$kept:$2" output
    shift 2
    if output="$(docker pull --quiet --platform "linux/$arch" "$name" 2>&1)"; then
        docker tag "$name" "$tag"
        say "$tag is $name"
        return
    fi
    say "$tag is built here, as $name could not be pulled: $output"
    "$@"
    docker tag "$tag" "$name"
    if output="$(docker push --quiet "$name" 2>&1)"; then
        say "$tag is kept as $name"
    else
        say "$tag could not be kept, and the next run builds it again: $output"
    fi
}

build() { docker buildx build --platform "linux/$arch" --load -t "$2" -f "$ROOT/docker/$1" "$ROOT/docker"; }

ubuntu="$(pinned Dockerfile)"
fedora="$(pinned Dockerfile.fedora)"
image "fc-linux-ubuntu:$arch" "ubuntu-$arch-$(printf '%s' "$ubuntu" | hash12)" \
    base_image "$ubuntu" "$arch" "fc-linux-ubuntu:$arch"
image "fc-linux-fedora:$arch" "fedora-$arch-$(printf '%s' "$fedora" | hash12)" \
    base_image "$fedora" "$arch" "fc-linux-fedora:$arch"
image "fc-linux-dev:$arch" "dev-$arch-$recipe" build Dockerfile "fc-linux-dev:$arch"
docker tag "fc-linux-dev:$arch" fc-linux-dev
image "fc-linux-rpm:$arch" "rpm-$arch-$recipe-$(date -u +%Y-%m)" build Dockerfile.fedora "fc-linux-rpm:$arch"
