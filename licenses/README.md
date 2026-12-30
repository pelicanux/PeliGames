# Licenças e avisos de terceiros

O código do PeliGames usa a [GNU GPL 3.0](../LICENSE) (`GPL-3.0-only`). Os componentes de terceiros distribuídos com o launcher mantêm as próprias licenças, e seus avisos originais acompanham os pacotes. No programa, eles ficam em **Sobre → Licenças**.

| Componente | Aviso |
| --- | --- |
| Bibliotecas Rust do launcher, do PeliRun e do overlay | `generated/Rust-Dependencies.txt`, gerado ao empacotar |
| osslsigncode, OpenSSL e zlib, usados para conferir a assinatura dos instaladores | `generated/Installer-Verifier-Notices.txt` e o código-fonte do osslsigncode, gerados ao empacotar |
| Código adaptado no overlay (vkBasalt/vkDaedalus, MangoHUD, Khronos) | [Atribuições](PeliGames-Overlay-NOTICES.md) |
| WebRTC e LiveKit, usados na transmissão de tela | [Avisos](LiveKit-WebRTC-Third-Party.md) |
| musl libc, no auxiliar estático do PeliRun | [Copyright](Musl-COPYRIGHT.txt) |
| Bibliotecas nativas do AppImage | [Avisos dos pacotes](AppImage-Native-Notices.txt) |
| Fontes Jersey 10, Inter e Oxanium | SIL OFL 1.1: [Jersey 10](../native/app/assets/fonts/jersey-10/OFL.txt), [Inter](../native/app/assets/fonts/inter/OFL.txt) e [Oxanium](../native/app/assets/fonts/oxanium/OFL.txt) |
| Emojis: fonte Twemoji Mozilla, da Mozilla, com os desenhos do [Twemoji](https://github.com/twitter/twemoji), sem modificações | [Apache 2.0 (código) e CC BY 4.0 (desenhos)](../native/app/assets/fonts/twemoji/LICENSE.md) |
| Ícone do Nexus Mods, do Vortex | [GPL-3.0](upstream/Vortex-Nexus-Icon/LICENSE.md) |
| Ícones do Lutris e do Faugus Launcher | [Lutris](upstream/Lutris/LICENSE) e [Faugus](upstream/Faugus-Assets/LICENSE) |

`scripts/license-notices.sh` gera os avisos das dependências a partir das versões fixadas nos `Cargo.lock`. Quando um pacote não traz o texto da licença, o gerador usa o texto original guardado em `upstream/<pacote>/`; se faltar algum, a compilação para.

O código-fonte das dependências MPL-2.0 está disponível, sem modificações, no endereço do crates.io indicado para cada versão nos avisos Rust.

Proton, UMU, Winetricks e os backends DLSSNR são baixados à parte e mantêm as próprias licenças; não fazem parte do pacote do PeliGames.
