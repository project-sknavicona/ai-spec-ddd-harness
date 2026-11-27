# sdh の通しの性能測定を、普段の設定の無い、きれいな環境で流すためのコンテナ。
# 起動は evals/flow/run_eval.bat（Windows、ダブルクリック）から。直接使うときは、リポジトリの根で：
#   docker build -t sdh-eval -f evals/flow/Dockerfile .
#   docker run --rm -e CLAUDE_CODE_OAUTH_TOKEN -e ANTHROPIC_API_KEY -v "$PWD/evals/flow/results:/work/evals/flow/results" sdh-eval --scenario evals/flow/scenarios/ordering --runs 1
# 認証は、claude setup-token で作ったトークン（CLAUDE_CODE_OAUTH_TOKEN）か、API キー（ANTHROPIC_API_KEY）で渡す。
ARG GO_IMAGE=golang:1.27-bookworm
ARG RUST_IMAGE=rust:1-bookworm

# 道具 sdh は Rust で書いている。別の段で作り、できた実行ファイルだけを測定の環境に写す
FROM ${RUST_IMAGE} AS sdh
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

# 測定の環境。Go は、試す AI が書く Go の場面（ordering・coupon-change・reading-log）のために入れる
FROM ${GO_IMAGE}

# Claude Code の版。比べるときは固定する（例：--build-arg CLAUDE_CODE_VERSION=2.1.329）
ARG CLAUDE_CODE_VERSION=latest

# Node の版。Vue の場面（reading-log）の Vite は、新しい Node が要る（Debian の nodejs は古い）
ARG NODE_VERSION=22.12.0
ARG TARGETARCH

RUN apt-get update \
 && apt-get install -y --no-install-recommends python3 git ca-certificates curl xz-utils openjdk-17-jdk-headless maven \
 && rm -rf /var/lib/apt/lists/* \
 && arch=$(case "${TARGETARCH:-amd64}" in arm64) echo arm64;; *) echo x64;; esac) \
 && curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-${arch}.tar.xz" | tar -xJ -C /usr/local --strip-components=1 \
 && npm install -g "@anthropic-ai/claude-code@${CLAUDE_CODE_VERSION}"

# 権限の確認なしで動かすので、root ではない利用者で動かす
RUN useradd -m eval
USER eval

# Vue と Go の場面（reading-log）で、部品を毎回取りに行かないよう、先に取っておく（取れなくても、実行の時に取りに行く）
RUN npm cache add vue@3.5 vite@6 @vitejs/plugin-vue@5 vitest@3 typescript@5 vue-tsc@2 @vue/test-utils@2 jsdom@25 vue-router@4 || true
RUN mkdir -p /tmp/gowarm && cd /tmp/gowarm \
 && printf 'module warm\n\ngo 1.22\n' > go.mod \
 && (go get modernc.org/sqlite@v1.34.4 || true) \
 && cd / && rm -rf /tmp/gowarm

USER root
COPY --chown=eval:eval . /work
WORKDIR /work
USER eval
COPY --from=sdh --chown=eval:eval /src/target/release/sdh /work/bin/sdh
RUN git config --global --add safe.directory '*' \
 && git config --global init.defaultBranch main

# Java の場面（ordering-java）で、Maven が JUnit と Surefire を毎回取りに行かないよう、先に取っておく
RUN cp -r evals/flow/scenarios/ordering-java/repo /tmp/warm \
 && mkdir -p /tmp/warm/src/test/java/warm \
 && printf 'package warm;\nclass WarmTest { @org.junit.jupiter.api.Test void ok() {} }\n' > /tmp/warm/src/test/java/warm/WarmTest.java \
 && (cd /tmp/warm && mvn -q -B test) \
 && rm -rf /tmp/warm

ENTRYPOINT ["python3", "evals/flow/run.py"]
