# Tradução da interface

Os textos do PeliGames ficam em catálogos JSON, um por área: `native/app/locales/<idioma>/<área>.json`. Inglês (`en`) é a referência e português brasileiro usa `pt-BR`. Uma mensagem ausente no idioma escolhido aparece em inglês.

O idioma é escolhido nas configurações do launcher. Dados fornecidos por jogos, nomes de mods, conversas e conteúdo de serviços externos mantêm o idioma original.

## Corrigir uma tradução

Edite a mensagem no catálogo do idioma, sem mudar a chave, e confira com o [Bun](https://bun.sh):

```sh
bun run i18n:check
bun run i18n:test
```

A verificação aponta chaves ausentes ou desconhecidas, textos vazios e variáveis diferentes das do inglês. Preserve variáveis como `{{name}}`, nomes de teclas e termos técnicos.

## Acrescentar um idioma

Use uma identificação BCP 47, como `es`, `fr` ou `zh-Hans`. Exporte um kit para uma pasta fora dos catálogos:

```sh
bun run i18n:export es /tmp/peligames-es-kit
```

Cada mensagem do kit contém `source`, para contexto, e `translation`, para preencher. Não altere `source`; se ele ficou desatualizado, exporte outro kit. No arquivo `language.json`, configure o nome nativo, a direção e os aliases:

```json
{
  "nativeName": "Español",
  "direction": "ltr",
  "aliases": ["es-ES"],
  "published": false
}
```

`published: false` permite guardar uma tradução em andamento. Mude para `true` depois da revisão; a validação passa a exigir todas as mensagens e as formas plurais do idioma. Importe e valide:

```sh
bun run i18n:import es /tmp/peligames-es-kit
bun run i18n:check
```

A importação verifica chaves, variáveis e metadados antes de gravar os catálogos. Os catálogos são embutidos no programa por `native/app/src/i18n.rs`, que hoje inclui inglês e português; um idioma novo também precisa ser acrescentado ali e no seletor de idioma.

## Usar mensagens no código

Acrescente a chave ao catálogo da área em todos os idiomas e leia a mensagem pela seção:

```rust
let label = self.i18n.section("settings", "language");
```

Uma área nova é um par de arquivos (`en` e `pt-BR`) registrado em `native/app/src/i18n.rs`. Use chaves estáveis e variáveis nomeadas, evitando montar frases traduzidas por concatenação. Erros técnicos devem preservar seus detalhes. Add-ons mantêm os próprios catálogos dentro do pacote.
