#!/usr/bin/env bash
# Installs the policy tools for CI on Linux. Each download is verified by checksum.
set -euo pipefail

mkdir -p "$RUNNER_TEMP/tools"
cd "$RUNNER_TEMP/tools"

# fetch <binary> <repository> <release asset> <sha256>
fetch() {
  curl -fsSL --retry 3 -o "$1.tar.gz" "https://github.com/$2/releases/download/$3"
  echo "$4  $1.tar.gz" | sha256sum --check
  mkdir "$1.d"
  tar -xzf "$1.tar.gz" -C "$1.d"
  mv "$(find "$1.d" -type f -name "$1")" "$1"
  chmod +x "$1"
}

fetch cargo-deny EmbarkStudios/cargo-deny \
  0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz \
  f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c
fetch gitleaks gitleaks/gitleaks \
  v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz \
  551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb
fetch syft anchore/syft \
  v1.58.0/syft_1.58.0_linux_amd64.tar.gz \
  8bf6b1b9f1cd0b9eaca595f8f4b45f5d2815850a5b0f78d31fac0023772d24e8
fetch grype anchore/grype \
  v0.124.0/grype_0.124.0_linux_amd64.tar.gz \
  eac3d7bfde660dcf286c32da3e470e1dd957fe5fe31bf4b32967587b35fb28fe
fetch actionlint rhysd/actionlint \
  v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz \
  8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
fetch zizmor zizmorcore/zizmor \
  v1.33.1/zizmor-x86_64-unknown-linux-gnu.tar.gz \
  3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43

gh extension install github/gh-actions-lock --pin v0.4.1

echo "$PWD" >> "$GITHUB_PATH"
