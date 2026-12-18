# Prebaked Ubuntu 22.04 build environment for checks.yml and release.yml.
# Keeps glibc 2.35 compatibility for official Linux binaries while eliminating
# per-run apt-get, rustup and AppImage tool downloads.
FROM ubuntu:22.04

ARG RUST_TOOLCHAIN=1.100.1
ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    LUNITA_APPIMAGE_CACHE=/opt/lunita/appimage

COPY scripts/linux_dependencies.sh /tmp/linux_dependencies.sh
RUN apt-get update -o Acquire::Languages=none \
    && apt-get install -y --no-install-recommends \
       ca-certificates curl dpkg-dev git jq python3 \
    && LUNITA_EPHEMERAL_APT=1 bash /tmp/linux_dependencies.sh release \
    && rm -f /tmp/linux_dependencies.sh \
    && rm -rf /var/lib/apt/lists/* \
    && git config --system --add safe.directory '*' \
    && touch -d '2020-01-01T00:00:00Z' /usr/lib/x86_64-linux-gnu

RUN curl --fail --silent --show-error --location --proto '=https' \
      --retry 3 https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain "${RUST_TOOLCHAIN}" \
      --profile minimal --component clippy,rustfmt --no-modify-path \
    && chmod -R a+rX "${RUSTUP_HOME}" "${CARGO_HOME}"

RUN mkdir -p "${LUNITA_APPIMAGE_CACHE}" \
    && curl --fail --silent --show-error --location --proto '=https' --retry 3 \
       --output "${LUNITA_APPIMAGE_CACHE}/APPIMAGETOOL" \
       https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    && curl --fail --silent --show-error --location --proto '=https' --retry 3 \
       --output "${LUNITA_APPIMAGE_CACHE}/APPIMAGE_RUNTIME" \
       https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    && printf '%s  %s\n' \
       "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0" "${LUNITA_APPIMAGE_CACHE}/APPIMAGETOOL" \
       "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d" "${LUNITA_APPIMAGE_CACHE}/APPIMAGE_RUNTIME" \
       | sha256sum --check - \
    && chmod 0755 "${LUNITA_APPIMAGE_CACHE}/APPIMAGETOOL" "${LUNITA_APPIMAGE_CACHE}/APPIMAGE_RUNTIME" \
    && chmod 1777 "${LUNITA_APPIMAGE_CACHE}"

# Invoke rustc, cargo and rust-lld directly without rustup proxy overhead.
ENV PATH="/opt/rustup/toolchains/${RUST_TOOLCHAIN}-x86_64-unknown-linux-gnu/bin:/opt/rustup/toolchains/${RUST_TOOLCHAIN}-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
