# Compilar o PeliGames

## No contêiner

Com o contêiner Ubuntu 24.04 de desenvolvimento já preparado e o projeto acessível no mesmo caminho dentro dele, abra um terminal na raiz do projeto:

```sh
./compilar.sh
```

O comando usa `ubuntu-24-dev`, iniciando-o se estiver parado. Gera os executáveis **peligames** e **pelinstall** e o **AppImage** na pasta `Release/`. Não publica nada no GitHub.

Outras opções:

```sh
./compilar.sh --bin                 # somente os executáveis
./compilar.sh --all                 # executáveis, AppImage, DEB e RPM
./compilar.sh --jobs 4              # reduzir tarefas paralelas (padrão: 8)
./compilar.sh --container NOME      # outro contêiner já preparado
./compilar.sh --help
```

### O que o contêiner precisa ter

- Rust com os alvos `x86_64-unknown-linux-gnu` e `x86_64-unknown-linux-musl`, Clang 21 ou superior e Bun. O Bun reúne os avisos de licença das dependências e lê a versão fixada do verificador de instaladores.
- Pacotes de desenvolvimento: `build-essential cmake git pkg-config libglib2.0-dev libasound2-dev liblzma-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libssl-dev libudev-dev zlib1g-dev`. Com `libva-dev`, a transmissão de tela também pode usar a codificação de vídeo da GPU.
- As dependências Rust no cache, pois o Cargo compila sem acessar a rede:

  ```sh
  for manifest in native/Cargo.toml */launch-runtime/Cargo.toml \
      tools/game-overlay/Cargo.toml tools/game-overlay/audit/Cargo.toml; do
    cargo fetch --locked --manifest-path "$manifest"
  done
  ```

- Internet durante a compilação: a dependência de áudio e vídeo do LiveKit baixa a biblioteca WebRTC pronta, com cerca de 160 MB. Na primeira compilação, também é baixado o código do osslsigncode, que confere a assinatura dos instaladores do EA app, Battle.net e Ubisoft Connect. Ele tem o SHA-256 conferido e fica em `~/.cache/PeliGames-build/installer-verifier`.
- `/tmp` em memória RAM (tmpfs). A compilação fica toda nele e é apagada no fim.
- Para os pacotes, as ferramentas da tabela abaixo. Se faltar alguma, a compilação para antes de começar.

| Formato | Ferramentas |
| --- | --- |
| DEB | `dpkg-dev` |
| RPM | `rpmbuild`, no contêiner ou, com Distrobox, no sistema hospedeiro |
| AppImage | `squashfs-tools`, `patchelf`, `binutils` e o runtime do AppImage |

O runtime é o pequeno programa que abre o AppImage. Baixe-o uma vez; o SHA-256 é conferido em toda compilação:

```sh
curl --fail --location --create-dirs \
  -o ~/.cache/PeliGames-build/appimage/runtime-x86_64-20251108 \
  https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
```

Para usar outra cópia do runtime, informe o caminho em `PELIGAMES_APPIMAGE_RUNTIME`; nesse caso o SHA-256 não é conferido.

Para `--all`, o hospedeiro também precisa de `bsdtar`, usado para gerar os hashes dos executáveis de cada pacote.

## Resultado e erros

O terminal mostra o início e a conclusão. A saída detalhada fica em `Release/compilacao.log`; a execução anterior fica em `Release/compilacao-anterior.log`. Se ocorrer um erro, o terminal mostra as últimas linhas e retorna um código diferente de zero. Uma segunda compilação simultânea no mesmo projeto é recusada.

| Arquivo em `Release/` | Conteúdo |
| --- | --- |
| `peligames`, `pelinstall` | Executáveis. O `pelinstall` abre o `peligames` da mesma pasta |
| `PeliGames-x86_64.AppImage` | AppImage, sem a versão no nome porque as atualizações o substituem no lugar |
| `PeliGames_<versão>_amd64.deb` | Debian, Ubuntu e derivados |
| `PeliGames-<versão>-1.x86_64.rpm` | Fedora, openSUSE e derivados |
| `PeliGames_<versão>_binaries.sha256` | Hashes dos executáveis de cada pacote, gerados com `--all` |
| `SHA256SUMS-local.txt` | Hashes dos executáveis e do AppImage do modo escolhido |
| `licenses/` | Licenças e avisos que acompanham os pacotes |

A versão vem de `native/Cargo.toml`. Cada compilação substitui os arquivos do modo escolhido; os pacotes de outros formatos e versões permanecem na pasta.

Para acompanhar o log, em outro terminal:

```sh
tail -f Release/compilacao.log
```

## Sem o contêiner

`scripts/build-release.sh` faz a mesma compilação no sistema atual, com os mesmos requisitos, e recebe os formatos separados por vírgula:

```sh
scripts/build-release.sh deb,rpm        # executáveis e os formatos escolhidos
scripts/build-release.sh none           # somente os executáveis
```

O overlay dos jogos, em `tools/game-overlay`, é compilado e incorporado junto com o launcher, em Linux x86_64. Para usar arquivos já compilados, informe a pasta em `PELIGAMES_OVERLAY_BUNDLE`; ela precisa conter `peligames-overlay-run`, `libpeligames_game_overlay.so` e `libpeligames_overlay_audit.so` da mesma versão.

Para reaproveitar uma cópia extraída da biblioteca WebRTC, em vez de baixá-la a cada compilação, informe a pasta em `LK_CUSTOM_WEBRTC`.

O programa exige a glibc do sistema em que foi compilado ou mais nova. O DEB e o AppImage usam os pacotes do sistema para descobrir dependências e copiar bibliotecas, por isso precisam ser gerados em Debian ou Ubuntu.

## Pacotes

Os arquivos ficam em `packaging/`: um script por formato, os atalhos em `linux/` e os ícones em `icons/`. DEB e RPM instalam os executáveis em `/opt/PeliGames`, com comandos em `/usr/bin`. O AppImage leva as bibliotecas que os executáveis usam, menos as que precisam combinar com os drivers, o áudio e a tela do sistema.

Os testes montam cada pacote com executáveis de mentira em uma pasta temporária e conferem arquivos, dependências, nomes e a substituição da versão anterior, sem instalar nada:

```sh
cargo test --manifest-path packaging/tests/Cargo.toml                         # DEB e RPM
cargo test --manifest-path packaging/tests/Cargo.toml -- --include-ignored    # também o AppImage
```
