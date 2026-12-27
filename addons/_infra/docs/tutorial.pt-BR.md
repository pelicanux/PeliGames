# Seu primeiro add-on

[English](tutorial.md)

Neste tutorial você cria um add-on com uma tela, muda essa tela e a abre no PeliGames.
A tela tem uma lista em que a pessoa escolhe uma saudação e um texto que acompanha a
escolha e o idioma do PeliGames.

Você precisa de Linux, PeliGames, [Rust](https://rustup.rs) e Git. Execute os comandos
em um terminal, na ordem em que aparecem.

## 1. Instale a ferramenta

```sh
cargo install --git https://github.com/pelicanux/PeliGames --tag addon-kit-v0.1.0 --features tool peligames-addon-kit
```

Isso instala o `peligames-addon`, que cria, verifica e empacota add-ons. A última linha
da saída diz que o executável `peligames-addon` foi instalado.

## 2. Crie o projeto

```sh
peligames-addon new my-addon
cd my-addon
```

```text
Created my-addon in my-addon
```

O nome da pasta também é o identificador do add-on. Ele usa letras minúsculas, números e
hifens, e não pode mudar depois que as pessoas começarem a usar o add-on.

| Arquivo | Para que serve |
| --- | --- |
| `manifest.json` | Nome, versão, autoria e onde o add-on aparece no PeliGames |
| `service/src/screen.rs` | A tela e o que cada controle faz |
| `service/src/settings.rs` | O que o add-on lembra |
| `ui/locales/` | Os textos, um arquivo para cada idioma |
| `service/src/main.rs` | A conversa com o PeliGames; você raramente muda |
| `store.json` | A página do add-on no Hub |
| `LICENSE` | A licença que vai dentro do pacote |

Abra o `manifest.json` e preencha `name`, `summary`, `author` e `repository` com os seus
dados. Depois escreva no `store.json` o que as pessoas veem na página do add-on. Ele começa
assim:

```json
{
  "summary": {
    "en": "Shows a greeting in the style you choose.",
    "pt-BR": "Mostra uma saudação no estilo que você escolher."
  },
  "description": {
    "en": ["Pick a casual or a formal greeting. The add-on remembers your choice."],
    "pt-BR": ["Escolha uma saudação informal ou formal. O add-on lembra da sua escolha."]
  },
  "requirements": {
    "en": ["Nothing besides PeliGames."],
    "pt-BR": ["Nada além do PeliGames."]
  },
  "icon": "glyph:menu-gamepad"
}
```

Em `icon`, use `glyph:` e o nome de um [ícone do PeliGames](controls.md#how-controls-work)
escrito só com letras minúsculas, números e hifens. **Um add-on importado de arquivo ainda
não pode ter ícone nem imagens próprias.** O PeliGames ignora imagens `https://` nessas
páginas.

## 3. Teste

```sh
cargo test
```

```text
test result: ok. 3 passed; 0 failed
```

A primeira vez demora mais, porque o Rust baixa e compila as bibliotecas. Os testes
escolhem cada saudação e conferem se a tela muda nos dois idiomas.

## 4. Gere o pacote

```sh
peligames-addon build
```

```text
my-addon 0.1.0: ready to import (1 screen checked)
Package: dist/my-addon-0.1.0-linux-x86_64.pg
```

Isso compila o add-on, junta tudo o que ele precisa em um arquivo `.pg`, inicia o add-on
como o PeliGames faz e verifica a tela. Quando algo está errado, a mensagem diz o quê e
onde.

## 5. Abra no PeliGames

1. Abra o **Add-on Hub** e escolha **Importar pacote**.
2. Escolha **Importar add-on local** e selecione o arquivo da pasta `dist`.
3. Confira o nome e escolha **Importar e habilitar**.
4. Abra a página do add-on no Hub, com os textos do `store.json`, e escolha
   **Configurar**.

Escolha outra saudação: o texto muda. Feche o PeliGames e abra de novo: a sua escolha
continua lá. Com o PeliGames em inglês, os textos ficam em inglês.

## 6. Mude o add-on

Acrescente uma terceira saudação. Em `service/src/screen.rs`:

```diff
-pub const STYLES: [&str; 2] = ["casual", "formal"];
+pub const STYLES: [&str; 3] = ["casual", "formal", "pirate"];
```

Em `ui/locales/en.json`:

```diff
   "style_formal": "Formal",
+  "style_pirate": "Pirate",
   "message_casual": "Hi! Ready to play?",
+  "message_pirate": "Ahoy! Where are we sailing today?",
```

Em `ui/locales/pt-BR.json`:

```diff
   "style_formal": "Formal",
+  "style_pirate": "Pirata",
   "message_casual": "Oi! Bora jogar?",
+  "message_pirate": "Ahoy! Para onde navegamos hoje?",
```

O PeliGames nunca substitui uma versão que já tem, então cada pacote importado precisa de
uma versão nova. Em `manifest.json`:

```diff
-  "version": "0.1.0",
+  "version": "0.2.0",
```

Teste e gere o pacote de novo:

```sh
cargo test
peligames-addon build
```

```text
my-addon 0.2.0: ready to import (1 screen checked)
Package: dist/my-addon-0.2.0-linux-x86_64.pg
```

Importe o arquivo novo como no passo 5. A lista agora tem três saudações.

Para verificar um pacote mais tarde, por exemplo um que você recebeu de alguém em quem
confia:

```sh
peligames-addon check dist/my-addon-0.2.0-linux-x86_64.pg
```

```text
my-addon 0.2.0: ready to import (1 screen checked)
```

Isso inicia o add-on, que roda como um programa comum, com as suas permissões.

## Próximos passos

Estas páginas estão em inglês.

- [Controles](controls.md): tudo o que uma tela pode mostrar.
- [Manifesto e protocolo](protocol.md): telas dentro dos jogos, tarefas demoradas e
  arquivos.
- [Abrir jogos por um add-on](launch.md).
- [Distribuir o add-on](publishing.md): como outras pessoas podem usá-lo.
