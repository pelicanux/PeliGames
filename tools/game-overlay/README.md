# Camada de overlay PeliGames

Camada Vulkan em Rust para os controles MAKO dentro do jogo. É experimental, começa oculta e usa F8 por padrão para abrir e fechar. O painel pode ser arrastado pelo cabeçalho.

Para ativação, requisitos e limites, consulte o [guia de uso](../../docs/in-game-overlay.md).

## Compilar e verificar o módulo

As dependências estão fixadas no `Cargo.lock`. Com o toolchain Rust e as dependências disponíveis:

```sh
cargo test --locked --manifest-path tools/game-overlay/Cargo.toml
```

Os testes automatizados não substituem a validação gráfica com jogo, Proton e compositor. A compilação do launcher (`native/core/game_overlay.rs`) gera a camada, o executor `peligames-overlay-run` e a biblioteca de `audit/` e os incorpora ao executável, sem arquivos extras nos pacotes. Cada jogo que ativa o overlay usa a cópia instalada em `components/Overlay`. `PELIGAMES_OVERLAY_BUNDLE` permite fornecer um conjunto previamente compilado da mesma arquitetura.

Os [avisos de terceiros](NOTICES.md) devem acompanhar a distribuição.
