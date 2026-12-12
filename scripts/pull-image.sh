#!/bin/sh
# `sh scripts/pull-image.sh <image>`: pulls a Docker Hub image for a CI job (the db jobs' `pre-pull
# postgres` in ci.yml and super.yml), so that an outage of Docker Hub's token service fails no job.
# On 2026-12-11 both db jobs of a super run on `_staging` failed in `docker pull postgres:16`, before
# their suites ran, on `auth.docker.io/token` answering 500 and 504 (#6611); the run held staging's
# promotion until a person ran it again.
#
# Each round pulls <image> from Docker Hub and, failing that, the same image from Google's read-through
# cache of Docker Hub (mirror.gcr.io; an official image such as `postgres:16` is
# `mirror.gcr.io/library/postgres:16`), which it then tags <image>, so the suites' `docker run <image>`
# finds it locally and pulls nothing. Between rounds it waits each of $PULL_WAITS seconds in turn
# (default `5 15 45`, so four rounds over about a minute of waiting), and it fails, naming the image,
# only when every round failed: a registry still down by then is an outage for a person to see, not a
# blip. Nothing here changes what the suites test: the image is the same image either way.
set -u

image=${1:?usage: sh scripts/pull-image.sh <image>}
waits=${PULL_WAITS-5 15 45}

case "$image" in
  */*) mirror="mirror.gcr.io/$image" ;;
  *) mirror="mirror.gcr.io/library/$image" ;;
esac

# One round: Docker Hub, then the mirror, tagged as Docker Hub's name.
round() {
  docker pull "$image" && return 0
  echo "pull-image: $image failed on Docker Hub; trying $mirror" >&2
  docker pull "$mirror" && docker tag "$mirror" "$image"
}

round && exit 0
for delay in $waits; do
  echo "pull-image: $image failed on both registries; trying again in ${delay}s" >&2
  sleep "$delay"
  round && exit 0
done
echo "pull-image: could not pull $image from Docker Hub or $mirror" >&2
exit 1
