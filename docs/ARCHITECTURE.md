# Arquitetura Detalhada - Antigravity Mobile

## 1. Visão Geral
O **Antigravity Mobile** transforma o smartphone Android em um ambiente de agente autônomo com privilégios de sistema reais. Diferente de aplicações de chat convencionais, o assistente possui:
1. Shell Linux completo com ferramentas GNU (`coreutils`, `bash`, `curl`, etc.).
2. Execução de comandos no próprio sistema Android como `shell (UID 2000)` via Shizuku.
3. Servidor local em Rust operando de forma autônoma sem depender de nuvens externas para a orquestração do loop agente.

---

## 2. Camadas do Sistema

### 2.1 Camada Android (Host)
* **`MainActivity.java`**:
  * Configura o WebView com suporte a aceleração por hardware, Service Worker desativado para estabilidade local, e injeção do objeto `AdbBridge`.
  * Gerencia o ciclo de vida do Shizuku: escuta o evento `OnRequestPermissionResultListener` e atualiza a interface imediatamente ao conceder permissões.
  * Realiza o Health Check no endpoint `/api/health` antes de redirecionar a tela de splash para a interface web.
* **`AntigravityService.java`**:
  * Roda como um Foreground Service com notificação persistente (`START_STICKY`) para prevenir que o Android mate o processo em background.
  * Descompacta os assets essenciais no primeiro boot:
    * Rootfs Linux em `files/usr/`
    * Scripts e binários do Shizuku (`rish` e `rish_shizuku.dex`)
    * Wrapper estático do ADB redirecionado para Shizuku
  * Inicia o binário do servidor Rust (`libagy_server.so`) e monitora sua integridade (Watchdog).
* **`AdbBridge.java`**:
  * Expõe métodos nativos para o JavaScript:
    * `isShizukuRunning()`: Verifica se o Shizuku Server está ativo via Binder (`Shizuku.pingBinder()`).
    * `hasShizukuPermission()`: Checa permissão concedida.
    * `requestShizukuPermission()`: Dispara a janela de permissão nativa do Shizuku.
    * `hasStoragePermission()` e `requestStoragePermission()`: Gerencia o acesso ao `/sdcard`.

---

### 2.2 Camada Servidor (Rust / Axum)
* Localizado em `server/src/main.rs`.
* Escuta em `127.0.0.1:3000`.
* Gerencia:
  * `/api/health`: Checagem rápida de prontidão.
  * `/api/chat`: Orquestrador com chamadas de ferramentas e streaming Server-Sent Events (SSE).
  * `/api/adb/status`: Informações em tempo real sobre a conexão do Shizuku e hardware do dispositivo.
  * `/api/adb/action`: Execução de ações rápidas (`screenshot`, `battery`, `apps`, etc.).
  * `/api/files`: Gerenciador de arquivos para leitura e escrita no `/sdcard` e na workspace do agente.

---

### 2.3 Integração Shizuku (Zero-Pairing ADB Bridge)
* No Android tradicional, comandos privilegiados exigem ADB via cabo ou Pareamento Wi-Fi (que desconecta ao mudar de rede ou desligar tela).
* O Antigravity utiliza o Shizuku via Binder IPC:
  * O wrapper `tools/adb-bridge.sh` substitui chamadas clássicas como `adb shell <cmd>` por `rish -c "<cmd>"`.
  * Isso garante estabilidade contínua sem depender de portas de rede nem consumir bateria com escaneamento mDNS.
