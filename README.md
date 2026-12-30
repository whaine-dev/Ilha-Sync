<div align="center">

<img src="ilha-sync/docs/logo.png" width="220" alt="Logo da Ilha Sync">

# Ilha Sync

**Seu GitHub numa ilha flutuante no topo da tela.**

[![Versão](https://img.shields.io/github/v/release/whaine-dev/Ilha-Sync?label=vers%C3%A3o&color=ff8a00)](https://github.com/whaine-dev/Ilha-Sync/releases)
[![Downloads](https://img.shields.io/github/downloads/whaine-dev/Ilha-Sync/total?color=ff3d00)](https://github.com/whaine-dev/Ilha-Sync/releases)
[![Stars](https://img.shields.io/github/stars/whaine-dev/Ilha-Sync?logo=github&color=ff0080)](https://github.com/whaine-dev/Ilha-Sync/stargazers)
[![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT-44cc11)](ilha-sync/LICENSE)

![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri_2-24C8DB?logo=tauri&logoColor=white)
![JavaScript](https://img.shields.io/badge/JavaScript-F7DF1E?logo=javascript&logoColor=black)
![Windows](https://img.shields.io/badge/Windows_10_|_11-0078D6)
![Open Source](https://img.shields.io/badge/open_source-%E2%9D%A4-ff0080)
![PRs](https://img.shields.io/badge/PRs-bem--vindos-44cc11)

[Sobre](#-sobre) · [🌐 Site](https://whaine-dev.github.io/Ilha-Sync/) · [Funcionalidades](#-funcionalidades) · [Como usar](#-como-usar) · [Executar o projeto](#-executar-o-projeto) · [Contribuir](#-contribuindo)

<img src="ilha-sync/docs/banner.png" width="850" alt="Ilha Sync recolhida e aberta, com calendário de contribuições e sequências">

</div>

## 🏝️ Sobre

Manter o hábito de programar é mais fácil quando o progresso está à vista. A **Ilha Sync** é um app desktop que fica no topo da tela como uma pequena pílula, mostrando sua sequência. Ao passar o mouse, ela se expande e revela calendário, estatísticas, repositórios, linguagens e comparações, sem precisar abrir o navegador.

Feita em **Rust** com **Tauri 2**, é distribuída como um único `.exe` para Windows.

## 🌐 Site

Conheça o Ilha Sync na página oficial: **[whaine-dev.github.io/Ilha-Sync](https://whaine-dev.github.io/Ilha-Sync/)**

Lá você baixa a versão mais recente para Windows.

## ✨ Funcionalidades

| | |
|---|---|
| 📅 **Contribuições** | Calendário por ano, totais de hoje, semana e mês, média diária e dia mais ativo |
| 🔥 **Sequências** | Sequência atual, maior sequência, meta diária ou semanal e comemoração de recorde |
| ⭐ **Perfil** | Estrelas, repositórios, seguidores, últimos commits e repositórios em destaque |
| 🧩 **Linguagens** | Distribuição percentual do seu código, incluindo SQL |
| ⚔️ **Comparação** | Seu ritmo lado a lado com o de outro desenvolvedor |
| 🔔 **Avisos** | Lembrete diário, estrelas, seguidores, forks, convites e horário de silêncio |
| 🎨 **Temas** | Claro e escuro, cores prontas ou personalizadas, com degradê opcional |
| 🖼️ **Exportação** | Gráfico em PNG, salvo e copiado para a área de transferência |

## 🖱️ Como usar

1. Baixe o `Ilha-Sync.exe` em [**Releases**](https://github.com/whaine-dev/Ilha-Sync/releases) e abra.
2. Informe seu usuário do GitHub e o e-mail usado nos commits.
3. Passe o mouse na ilha para abrir.

| Ação | Resultado |
|---|---|
| Passar o mouse e sair | Abre e fecha sozinha |
| Clicar em um botão | A ilha fica fixa, mesmo trocando de aba |
| Clicar fora ou apertar `Esc` | Fecha a ilha fixa |
| Arrastar | Muda a ilha de lugar |
| Ícone na bandeja | Mostra, oculta, configura ou encerra |

> O app não tem assinatura digital. Se o Windows avisar, clique em **Mais informações → Executar assim mesmo**. É necessário o WebView2, já presente no Windows 11.

O token do GitHub é **opcional**, serve apenas para avisar sobre convites e precisa somente da permissão `repo:invite`.

## 🚀 Executar o projeto

**Pré-requisitos:** [Git](https://git-scm.com), [Rust](https://rustup.rs) e [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```powershell
git clone https://github.com/whaine-dev/Ilha-Sync.git
cd Ilha-Sync/ilha-sync
cargo install tauri-cli --version "^2" --locked
cargo tauri dev      # modo de desenvolvimento
cargo tauri build    # gera o instalador
```

## 🧱 Estrutura

```text
ilha-sync/
├── src-tauri/
│   ├── src/        # aplicativo em Rust (GitHub, avisos, janela, bandeja)
│   ├── icons/      # ícones do app
│   └── vendor/     # webview2-com-sys adaptado para o .exe único
├── ui/             # interface em HTML, CSS e JavaScript
└── docs/           # imagens do README
```

## 🔒 Privacidade

Configurações e histórico ficam no seu computador, e o token no Gerenciador de Credenciais do Windows. O app consulta a API do GitHub e, para o calendário, a [github-contributions-api](https://github.com/grubersjoe/github-contributions-api), um serviço de terceiros que recebe seu nome de usuário.

## 🗺️ Próximos passos

- [ ] Métricas autênticas, separando commits automáticos
- [ ] Retomar de onde parei, com o estado dos repositórios locais
- [ ] Raio-X de portfólio

## 🤝 Contribuindo

Sugestões e correções são bem-vindas. Abra uma [issue](https://github.com/whaine-dev/Ilha-Sync/issues) ou faça um fork, crie uma branch e envie um pull request.

## 📄 Licença

Distribuído sob a licença [MIT](ilha-sync/LICENSE). Os componentes em `vendor` mantêm suas próprias licenças.

<div align="center">

Feito por [**whaine-dev**](https://github.com/whaine-dev). Se o projeto ajudou, deixe uma ⭐

</div>
