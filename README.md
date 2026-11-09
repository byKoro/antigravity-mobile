# Antigravity Mobile 🚀

Agente de Inteligência Artificial autônomo rodando localmente no Android, com capacidades de execução de ferramentas completas (bash/coreutils), privilégios de sistema via Shizuku (ADB nativo) e interface mobile-first elegante e responsiva.

---

## 🏗 Arquitetura do Sistema

O projeto é composto por 3 camadas integradas:

```
┌─────────────────────────────────────────────────────────────┐
│ Android Native Host (Java / WebView)                        │
│ - MainActivity (Fullscreen WebView, Shizuku IPC lifecycle)   │
│ - AntigravityService (Foreground daemon, asset unpacker)    │
│ - AdbBridge (JavascriptInterface para Shizuku & Storage)    │
└───────────────────────────┬─────────────────────────────────┘
                            │ HTTP (127.0.0.1:3000)
┌───────────────────────────▼─────────────────────────────────┐
│ Rust Daemon Backend (Axum / Tokio / Statically Linked)      │
│ - Gerenciador de Sessões de Chat e Mensagens                │
│ - Proxy com streaming para Gemini API (Google AI Studio)    │
│ - Executor de Ferramentas (Shell / Coreutils / ADB Shizuku) │
│ - Gerenciador de Mídia, Screenshots e Uploads               │
└───────────────────────────┬─────────────────────────────────┘
                            │ Execução Local (POSIX)
┌───────────────────────────▼─────────────────────────────────┐
│ Rootfs POSIX Embutido (Termux Bootstrap) + Shizuku Binder   │
│ - /data/data/com.antigravity.mobile/files/usr/bin/bash       │
│ - coreutils, curl, jq, git, python                           │
│ - Shizuku UID 2000 (Shell nativo sem portas ou Wi-Fi)       │
└─────────────────────────────────────────────────────────────┘
```

---

## 📁 Estrutura do Repositório

```
antigravity-mobile/
├── android/               # Código Java do aplicativo Android
│   ├── AndroidManifest.xml# Configurações, permissões e Shizuku provider
│   ├── build-termux.sh    # Script de build nativo no Android/Termux
│   ├── res/               # Ícones, strings e estilos visuais
│   ├── shizuku-libs/      # Bibliotecas JAR do Shizuku (API + Provider)
│   └── src/               # Código fonte Java (MainActivity, Service, Bridge)
│
├── server/                # Servidor Backend em Rust (Axum / Tokio)
│   ├── Cargo.toml         # Dependências Rust
│   └── src/main.rs        # API REST, streaming SSE, proxy Gemini e executor
│
├── web/                   # Interface Frontend Web (PWA / Mobile-First)
│   ├── index.html         # Layout responsivo com Superpoderes e Chips rápidos
│   ├── style.css          # Tema dark mode, touch pills e animações
│   ├── app.js             # Lógica cliente, SSE streaming, Markdown, Shizuku
│   └── icons/             # Ícones em alta resolução para PWA e Android
│
├── tools/                 # Ferramentas auxiliares e bridges
│   ├── rish               # Script client do Shizuku
│   ├── rish_shizuku.dex   # DEX companion do Shizuku (Android 14+)
│   └── adb-bridge.sh      # Wrapper transparente que converte 'adb shell' -> 'rish -c'
│
└── docs/                  # Documentação técnica detalhada
    └── ARCHITECTURE.md    # Detalhamento de cada subsistema
```

---

## 🛠️ Como Desenvolver no PC

### 1. Servidor Rust (`server/`)
Você pode compilar e testar o servidor localmente no seu computador (Linux, macOS ou Windows):

```bash
cd server
cargo run
```
O servidor iniciará em `http://127.0.0.1:3000/`.

Para compilar para Android ARM64 (`aarch64-linux-android`):
```bash
rustup target add aarch64-linux-android
cargo build --release --target aarch64-linux-android
```
O binário resultante pode ser embutido como `libagy_server.so` dentro do APK.

### 2. Frontend Web (`web/`)
O frontend é 100% estático (Vanilla JS + CSS moderno + Marked + Mermaid). Qualquer alteração nos arquivos de `web/` é servida imediatamente pelo servidor Rust na rota `/`.

### 3. Aplicativo Android (`android/`)
Você pode importar a pasta `android/` no **Android Studio** ou compilar diretamente via terminal usando as ferramentas do Android SDK (`aapt`, `d8`, `javac`, `apksigner`).

---

## 🔒 Segurança e Credenciais
* As chaves de assinatura (`release.keystore`) e tokens pessoais (`antigravity-oauth-token`) estão listados no `.gitignore` e não devem ser enviados para repositórios públicos.
* Os arquivos pesados binários (como o `bootstrap-aarch64.zip`) são instalados em tempo de compilação ou extraídos no primeiro boot do app.
