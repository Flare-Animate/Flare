# Flare do estúdio (fork de tiagosaadanimator)

Este repositório é o fork do [Flare](https://github.com/Flare-Animate/Flare) mantido para o estúdio
de animação de Tiago Saad. O objetivo é ter um substituto próprio do Adobe Animate, com as
ferramentas de animação de personagem do estúdio e efeitos que o Animate não tem.

As regras de código do projeto estão em [AGENTS.md](AGENTS.md) e valem aqui também: leia esse arquivo
antes de mexer no código. Este arquivo só acrescenta o que é específico do estúdio.

## Como falar com o Tiago

- Responda em português do Brasil, em linguagem simples. Ele é animador, não programador: explique
  o que muda na prática, sem jargão. Nomes de arquivo, comandos e código ficam como estão.
- Ele roda Windows 10/11 x64 e instalou o Claude pela Microsoft Store.
- Ele quer gastar poucos créditos: junte ajustes pequenos num mesmo lote, teste tudo junto, gere
  **um** instalador por lote e não refaça trabalho já feito. Os pedidos ficam nas Issues deste fork.

## Onde fica cada coisa no computador dele

O computador fica ligado à sessão pelo app do Claude; os arquivos chegam pelas ferramentas
`mcp__remote-devices__*` (não há shell na máquina dele). A pasta `C:\Users\User\Downloads` já foi
autorizada.

- `Downloads\Flare\app\flare-desktop.exe`: o editor (programa solto, sem instalar).
- `Downloads\Flare\cli\flare.exe` e `flare-mcp.exe`: linha de comando e servidor MCP.
- `Downloads\Flare\projetos\`: os projetos `.flare` em que o Claude trabalha.
- `Downloads\Flare\exports\`: o que o Claude exporta (PNG, GIF, MP4, FLA) e de onde importa.

O servidor MCP **não** está ligado ao app do Claude dele: a configuração do app da Store não pegou.
Para editar um projeto do estúdio, use o `flare` de Linux nesta sessão:

1. Baixe `flare-cli-<versão>-linux-x64.tar.gz` do release `nightly` (deste fork, se houver; senão do
   Flare original) e confira o `SHA256SUMS.txt`.
2. Traga o projeto com `device_stage_files` e anote o `mtimeMs`.
3. Edite uma cópia com `flare ...` (ou com `flare-mcp` por stdio), exporte um PNG e olhe o resultado.
4. Devolva com `device_commit_files`, passando `expectedMtimeMs`, para não apagar o que ele salvou.
   Peça antes que ele feche o projeto no Flare.

Detalhes que já custaram tempo: `--layer` recebe o **id** da camada (veja `flare info`), não o nome.

## Compilar e testar nesta sessão

A versão do Rust fixada em `rust-toolchain.toml` (1.99.1) não pode ser baixada aqui (rede
bloqueada). O Rust `stable` instalado (1.97) compila os pacotes `flare-cli` e `flare-mcp` com dois
ajustes **temporários**, que nunca vão para um commit:

```sh
cp Cargo.toml /tmp/Cargo.toml.orig && cp Cargo.lock /tmp/Cargo.lock.orig
sed -i 's|^    "apps/flare-android",|    # "apps/flare-android",|; s|^flare-shell = { path = "crates/presentation/flare-shell" }|flare-shell = { path = "crates/presentation/flare-shell", default-features = false }|' Cargo.toml
git submodule update --init --depth 1 third_party/ruffle
RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=/home/claude/target cargo test --ignore-rust-version -j2 -p flare-cli --test project <filtro>
cp /tmp/Cargo.toml.orig Cargo.toml && cp /tmp/Cargo.lock.orig Cargo.lock   # antes de qualquer commit
```

- A máquina tem 2 núcleos: rode só os testes da parte alterada e deixe o resto para o CI.
- Falhas conhecidas **só deste ambiente**, porque a fonte Roboto está instalada aqui:
  `text_in_a_google_font_is_set_in_it_and_can_be_told_not_to_download` (flare-cli) e
  `text_in_a_google_font_is_downloaded_first_and_one_that_cannot_be_is_an_error` (flare-mcp).
- `rustfmt --edition 2024 <arquivos>` formata no padrão do projeto (o CI reprova sem isso).
- A palavra final é do CI do GitHub (`ci.yml`): ele usa o Rust fixado e roda tudo em Linux,
  Windows e macOS. Rode-o num branch com `gh workflow run ci.yml -R tiagosaadanimator/Flare --ref <branch>`.

## Git neste fork

- Trabalhe num branch (`fix/...`, `feat/...`), rode o CI nele e só depois junte na `main`.
- Commits pequenos no padrão do AGENTS.md, com o CHANGELOG e a documentação no mesmo commit.
- Para trazer novidades do Flare original:
  `git fetch --depth 50 https://github.com/Flare-Animate/Flare main` e um merge ou rebase do
  `FETCH_HEAD`. Avise o Tiago antes se houver conflito.
- Correções que servem a todos (bugs) podem virar pull request para o Flare original. Nesse caso
  deixe este `CLAUDE.md` e o que for só do estúdio fora do pull request.
- Nunca crie tag `v*` nem publique um release sem ele pedir.

## Gerar um instalador para ele testar

O workflow `nightly.yml` monta os pacotes (Windows `.msi` e `-portable.zip`, CLI etc.) e os publica
no release `nightly` deste fork. Já está ligado neste fork; ele roda sozinho de madrugada quando a
`main` mudou. Para disparar na hora, use a API REST (o `gh workflow run` usa GraphQL, que é bloqueado
nesta sessão):
`gh api -X POST repos/tiagosaadanimator/Flare/actions/workflows/nightly.yml/dispatches -f ref=main`.
Esta sessão não consegue enviar tags (`git push` de tag dá 403); quem cria e move a tag `nightly` é
o próprio workflow. Os nomes seguem
`flare-<versão>-nightly.<AAAAMMDD>.<commit>-windows-x64-portable.zip`. Baixe pelo endereço
`https://github.com/tiagosaadanimator/Flare/releases/download/nightly/<nome>`, confira o
checksum, extraia e entregue `flare-desktop.exe` em `Downloads\Flare\app\` (arquivos grandes:
`SendUserFile` primeiro e depois `device_commit_files` com o `fileUuid`).

## O que o estúdio quer (prioridades)

1. Recriar os scripts JSFL de animação de personagem que o Tiago usava no Animate, como ferramentas
   nativas do Flare. A linguagem não importa. Peça os arquivos `.jsfl` a ele.
2. Camada de ajuste: efeitos (blur, cor, brilho...) que valem para tudo que está abaixo dela,
   animáveis com keyframes. Hoje `flare-fx` aplica efeitos só na própria camada.
3. Câmera 2.5D/3D: profundidade de camadas, parallax e depois uma câmera 3D de verdade. Hoje a
   câmera (`flare-document` `camera.rs`) tem só centro, zoom e rotação.
4. Camada de modelo 3D, começando por glTF/GLB. O `flare-mannequin` já tem um pequeno renderizador
   3D por software que serve de ponto de partida.
5. Um sistema de scripts (provavelmente JavaScript) para o estúdio criar as próprias ferramentas.

O LibreToon (MIT, github.com/alvillafm/LibreToon) já tem camadas de ajuste, várias câmeras,
profundidade e luzes: estude o comportamento dele como referência, sem copiar código sem atribuição.

## Histórico

- 2026-12-11: fork criado a partir de `cd02b21`. Na `main`: `add-text`/`add_text` entram no
  keyframe que já existe na camada; o teste de presença não quebra mais os lints do Windows; o
  `nightly.yml` funciona sem a tag `nightly`. Primeiro release `nightly` do fork: `18d993c`,
  entregue em `Downloads\Flare` (o editor como `app\flare-desktop-novo.exe`, porque o antigo
  estava aberto).
- No GitHub, as máquinas Mac Apple Silicon às vezes não aparecem e o job falha sem rodar; o
  release só publica com todos os jobs verdes. Rode de novo só o que falhou:
  `gh api -X POST repos/tiagosaadanimator/Flare/actions/runs/<id>/rerun-failed-jobs`. Os
  artefatos do Actions não podem ser baixados nesta sessão (servidor bloqueado); os do release sim.
