FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
 && apt-get install -y \
      build-essential \
      pkg-config \
      git \
      curl \
      ca-certificates \
      xz-utils \
      libgtk-4-dev \
      libadwaita-1-dev \
      libdbus-1-dev \
      xvfb \
      dbus-x11 \
      at-spi2-core \
      python3-gi \
      gir1.2-atspi-2.0 \
      libnss3 \
      libatk1.0-0t64 \
      libatk-bridge2.0-0t64 \
      libcups2t64 \
      libdrm2 \
      libxkbcommon0 \
      libxcomposite1 \
      libxdamage1 \
      libxrandr2 \
      libgbm1 \
      libasound2t64 \
      libpangocairo-1.0-0 \
      libpango-1.0-0 \
      libxtst6 \
 && rm -rf /var/lib/apt/lists/*

ENV NODE_VERSION=24.22.3 \
    COREPACK_HOME=/opt/corepack

RUN mkdir -p ${COREPACK_HOME} \
 && cd /tmp \
 && curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" -O \
 && curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/SHASUMS256.txt" -O \
 && grep " node-v${NODE_VERSION}-linux-x64.tar.xz$" SHASUMS256.txt | sha256sum -c - \
 && tar -xJf "node-v${NODE_VERSION}-linux-x64.tar.xz" -C /usr/local --strip-components=1 \
 && rm -f "node-v${NODE_VERSION}-linux-x64.tar.xz" SHASUMS256.txt \
 && corepack enable \
 && corepack prepare pnpm@10.34.7 --activate \
 && node --version \
 && pnpm --version

ENV RUST_VERSION=1.100.1 \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/rustup-init.sh \
 && sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain ${RUST_VERSION} \
 && rm /tmp/rustup-init.sh \
 && rustup component add rustfmt clippy \
 && rustc --version \
 && cargo --version

RUN cargo install rust-anything --version 5.1.0 --locked \
 && rust-anything --version

RUN userdel -r ubuntu \
 && { groupdel ubuntu || true; } \
 && groupadd --gid 1000 dev \
 && useradd --uid 1000 --gid 1000 --home-dir /home/dev --create-home --shell /bin/bash dev \
 && chown -R dev:dev /home/dev ${RUSTUP_HOME} ${CARGO_HOME} ${COREPACK_HOME}
