#!/usr/bin/env bash
set -euo pipefail

POD_NAME="valint-rattle"
CONTAINER_NAME="valint-rattle-dev"
IMAGE="ghcr.io/silent-wolf-labs/swl-rattle:v0.1.2"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if ! podman pod exists "${POD_NAME}"; then
  podman pod create --name "${POD_NAME}"
fi

if ! podman container exists "${CONTAINER_NAME}"; then
  podman run -d \
    --pod "${POD_NAME}" \
    --name "${CONTAINER_NAME}" \
    --platform linux/amd64 \
    -v "${REPO_DIR}:/work/valint-rattle" \
    -w /work/valint-rattle \
    "${IMAGE}" \
    sleep infinity
else
  podman pod start "${POD_NAME}" >/dev/null || true
  podman start "${CONTAINER_NAME}" >/dev/null || true
fi

echo "Pod '${POD_NAME}' and container '${CONTAINER_NAME}' are running."
echo "Enter with: podman exec -it ${CONTAINER_NAME} bash"
