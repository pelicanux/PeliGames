<p align="center">
  <img src="public/images/readme-header.svg" alt="PeliGames" width="900" />
</p>

<p align="center"><strong>Português</strong> · <a href="README.en.md">English</a></p>

<p align="center">
  <a href="https://discord.gg/78XSB9bHst"><img src="https://img.shields.io/discord/1088170837921779812?logo=discord&amp;style=for-the-badge&amp;color=5865F2&amp;label=Discord" alt="Pessoas online no Discord" /></a>
  <a href="https://matrix.to/#/%23pelicanux%3Amatrix.org"><img src="https://img.shields.io/matrix/pelicanux%3Amatrix.org?fetchMode=summary&amp;logo=matrix&amp;style=for-the-badge&amp;color=0DBD8B&amp;label=Matrix" alt="Membros no Matrix" /></a>
</p>

Launcher de jogos para Linux. Reúne sua biblioteca num só lugar, instala jogos e programas do Windows com Proton e aplica mods e melhorias em poucos cliques, sem terminal.

<p align="center">
  <img src="native/app/assets/welcome/library.jpg" alt="Biblioteca do PeliGames, com os jogos recentes no topo e todos os jogos em capas" width="1200" />
</p>

> **Versão 0.6:** interface nativa, feita em Rust. Baixe em [Releases](https://github.com/pelicanux/PeliGames/releases) e veja [o que mudou](docs/releases/0.6.2.md). A captura de gameplay ainda não está disponível nela.

## O que ele faz

- **Biblioteca única:** mostra os jogos da Steam, da Epic Games para Linux, do Heroic, do Lutris, do Bottles e do Faugus, além dos que você instala pelo PeliGames.
- **Jogos e programas do Windows:** escolha o instalador (`.exe` ou `.msi`) e siga os passos. O PeliGames sugere o nome e a capa, baixa o Proton se faltar e encontra o executável do jogo.
- **Launchers do Windows:** instala EA app, Battle.net, Ubisoft Connect e Epic Games, e os jogos instalados por eles entram sozinhos na biblioteca, prontos para mods.
- **Ajustes por jogo:** Proton, variáveis, bibliotecas do Wine, desempenho e cópias do mesmo jogo com configurações separadas.
- **Mods e melhorias:** instalados como [add-ons](#add-ons), só o que você quiser usar. Jogos com mods ligados ganham o botão **Com mods** na capa.
- **Tela cheia:** interface grande para usar no sofá, com teclado ou controle. Dá para adicionar o PeliGames à Steam e abrir direto nela.
- **PeliSocial:** publicações com imagens, GIFs e vídeos, comentários, amigos, conversas e salas de voz temporárias entre os membros, com a sua conta Matrix.
- **Discos:** automontagem de HDs e SSDs.
- **Comunidade:** Discord e chat Matrix, com canais de voz e transmissão de tela, dentro do launcher.
- **Temas:** cores e fundos para mudar a cara do launcher, como Pixel Valley, Cartucho e 16 Bits.

## Tela cheia e controle

Aperte **F11** ou use o botão na barra de título. O nome **PeliGames**, no topo, abre o menu com o Add-on Hub, as Configurações e as outras telas.

| Ação | Teclado | Controle |
|---|---|---|
| Mover | Setas | Direcional ou analógico esquerdo |
| Escolher | Enter | A |
| Voltar | Esc | B |
| Favoritar | F | Y |
| Menu | F10 | Start |
| Voltar para a janela | F11 | **Opções → Voltar para a janela** |

Nas telas comuns do launcher, o analógico esquerdo move um ponteiro, **A** clica e o analógico direito rola a página. Em **Opções** você liga ou desliga os sons e escolhe se os botões aparecem no estilo Xbox ou PlayStation. Na tela cheia, dá para digitar pelo controle com o teclado na tela.

## Add-ons

Os add-ons são instalados pelo **Add-on Hub**, no menu lateral. Cada um tem a tela **Gerenciar**, para baixar e atualizar o que ele usa, e aparece nos detalhes dos jogos em que pode ser usado. O código e os pacotes ficam no repositório [pg-addons](https://github.com/pelicanux/pg-addons).

| Add-on | Para que serve |
|---|---|
| **Nexus Mods** | Instalar e organizar mods do Nexus Mods |
| **DLSSNR · Mochizuki** | Neural Rendering em placas AMD RX 9000 |
| **OptiScaler** | Trocar o upscaling do jogo por outro compatível com a sua placa |
| **Apex Neural Rendering (ANR)** | Geração neural de quadros |
| **AFMF** e **MAKO** | Geração de quadros |
| **MangoHud** | FPS e desempenho na tela do jogo |
| **GPU Screen Recorder** | Gravar a tela e os jogos |

> **Jogos online:** mods, geração de quadros e overlays podem ser interpretados como trapaça por sistemas anti-cheat e levar ao banimento da conta. O uso em jogos online é por conta e risco de quem joga.

O suporte a mods do Nexus cobre **239 jogos**. Veja a [lista completa e o estado de cada um](https://github.com/pelicanux/pg-addons/blob/main/docs/supported-games.md).

## Instalação

Baixe AppImage, RPM ou DEB em [Releases](https://github.com/pelicanux/PeliGames/releases). É preciso glibc 2.39 ou mais nova: Ubuntu 24.04, Linux Mint 22, Debian 13, Fedora 40 e posteriores, openSUSE Tumbleweed, Arch, CachyOS, Nobara e Bazzite.

- **AppImage:** dê permissão de execução e abra. Ele funciona direto; se preferir, clique em **Instalar agora** quando o PeliGames perguntar, para ter o atalho no menu e o comando `peligames`, sem senha.
- **RPM e DEB:** instalam o PeliGames e o Pelinstall em `/opt/PeliGames`. O PeliGames aparece no menu de aplicativos e o Pelinstall em "Abrir com", nos arquivos `.exe` e `.msi`.

Para abrir um instalador do Windows direto pelo terminal, use `peligames --install /caminho/programa.exe`.

### Onde ficam seus dados

Configurações, componentes, mods e registros ficam em `~/.config/PeliGames`. Jogos e prefixos ficam nas pastas que você escolher.

- **Remover o AppImage instalado:** **Configurações → Manutenção → Desinstalar AppImage**. Jogos, contas e configurações permanecem.
- **Começar do zero:** **Configurações → Manutenção → Redefinir PeliGames**. Você escolhe o que preservar.

## Se algo não funcionar

Use **Reportar erro**, nos detalhes do jogo. O PeliGames reúne os ajustes e os logs, mostra o texto para você revisar e só envia depois da sua confirmação. Os logs do launcher ficam em **Configurações → Manutenção**.

## Guias

- [Cópias de jogos](docs/game-copies.md)
- [Overlay dentro do jogo](docs/in-game-overlay.md)
- [Opções de inicialização e PeliRun](docs/steam-launch-runtime.md)
- [Chat Matrix](docs/matrix-community.md)
- [Navegação nas configurações](docs/interface-navigation.md)

## Compilar a partir do código

A compilação é feita em Ubuntu 24.04 ou mais novo, no sistema ou em um contêiner. Depois de instalar os [requisitos](docs/compilation.md#o-que-o-contêiner-precisa-ter):

```sh
git clone https://github.com/pelicanux/PeliGames.git
cd PeliGames
scripts/build-release.sh none                # somente os executáveis
scripts/build-release.sh deb,rpm,appimage    # também os pacotes
```

O resultado fica em `Release/`. O [guia de compilação](docs/compilation.md) explica cada etapa.

Para contribuir, veja a [organização do código](native/README.md), o [kit para criar add-ons](addons/_infra/README.md) e o [guia de tradução](docs/translations.md).

## Créditos e licença

PeliGames é desenvolvido por Pelicano e distribuído sob [GNU GPL 3.0](LICENSE). Versões derivadas distribuídas devem disponibilizar o código-fonte correspondente sob a mesma licença.

Os componentes de terceiros mantêm suas próprias licenças. Os [créditos e avisos completos](licenses/README.md) acompanham o programa e podem ser consultados na janela **Sobre**.

## Agradecimentos especiais

Obrigado aos desenvolvedores e às comunidades dos projetos que tornam possível jogar no Linux e dão suporte às ferramentas utilizadas pelo PeliGames:

- [GE-Proton — GloriousEggroll](https://github.com/GloriousEggroll/proton-ge-custom)
- [Proton CachyOS — equipe CachyOS](https://github.com/CachyOS/proton-cachyos)
- [UMU Launcher — Open Wine Components](https://github.com/Open-Wine-Components/umu-launcher)
- [Wine](https://www.winehq.org/) e [Proton — Valve e colaboradores](https://github.com/ValveSoftware/Proton)
- [DXVK](https://github.com/doitsujin/dxvk)
- [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton)
- [Winetricks](https://github.com/Winetricks/winetricks)

Conheça e apoie esses projetos. Nosso agradecimento também a quem testa, relata problemas e contribui para melhorar os jogos no Linux.
