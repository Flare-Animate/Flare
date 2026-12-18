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

O workflow `nightly.yml` monta os pacotes e os publica no release `nightly` deste fork. A pedido do
Tiago (2026-12-14), ele monta só Windows x64 (o editor dele) e Linux x64 (o `flare` que o Claude usa
nesta sessão), além de Android e web; Mac e ARM ficam só para releases `v*`. A lista está no passo
`plan` do `nightly.yml` (`targets=`). Já está ligado neste fork; ele roda sozinho de madrugada quando a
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
- 2026-12-13/14: quatro lotes e o parent de camada entraram na `main` (`cdb38cb`). O release `nightly`
  dessa versão foi entregue como `Downloads\Flare\app\flare-desktop.exe`. O que entrou:
  - Interface: a timeline conta a partir do frame 1. Um duplo clique edita o símbolo no lugar
    (`workspace/in_place.rs`). O zoom exagerado ao voltar com a janela minimizada foi corrigido
    (`panels/stage_bar.rs`). Um duplo clique na Hand volta a 100%. A interface toda ficou mais
    compacta (`flare-ui` `theme.rs`, `scale.rs`).
  - Deformadores vetoriais animáveis, de grade e de curva de dobra, em instância ou keyframe:
    `flare-document` `deform/`, `flare-eval` `deform.rs`, `flare-tools` `deformer/`,
    `flare deform`, as ferramentas Asset Warp e Bend Line.
  - Classic tween com Edit Ease (presets, curva própria, Back, Elastic) e uma curva por
    propriedade: `property_eases.rs`, `panels/ease_editor.rs` e `ease_curves.rs`.
  - Parent de camada: `LayerLink` (camada seguida e pose de quando o vínculo foi feito) em
    `flare-document` `timeline/link.rs`, `flare-eval` `link.rs`, `flare-tools` `layer_link.rs`,
    UI `workspace/layer_parent.rs`, `flare parent` e o `set_layer_parent` do MCP.
  - O que o parent ainda não faz (ajustes possíveis): um traço novo numa camada filha fica no espaço dela; o XFL não grava o vínculo e só avisa; a
    camada pai precisa ter um símbolo no frame.
- 2026-12-14: primeira lista de ajustes do Tiago na `main` (`bf56668`), entregue como
  `app\flare-desktop.exe`. Entraram: caixa de seleção da Selection, Ctrl+A e Ctrl+Shift+A, F8
  com vários objetos (`grouping::convert_many_to_symbol`), Classic Tween de vários objetos e na
  camada ativa, Asset Warp ao escolher a ferramenta e com um clique, lista de ferramentas que fica
  aberta, janelas reabertas em qualquer workspace (`Layout::reveal`), timeline sem arrastar para
  rolar, teclado devolvido ao clicar no palco ou na timeline. Os atalhos que "nem sempre vão" podem
  ter outra causa: se ainda falharem, peça um exemplo exato (qual tecla e onde estava o foco).
- 2026-12-14 (segunda lista, `65af4e3`): o Free Transform e os traços começam onde o botão desceu
  (`press_origin` em `stage.rs`); a trava vale só para o palco; um clique num quadro seleciona o
  desenho dele; arrastar nas linhas seleciona quadros de várias camadas (`timeline_box.rs`,
  `frame_range_more`) e F5/F6/F7 valem para todas; a timeline tem um tique por quadro, sem
  sombreado de 5 em 5, zoom em barra até a cena inteira e só o número do quadro; o Properties tem
  só Tool, Object e Frame e segue o que foi feito por último (Layer pelo menu da camada, Doc num
  clique no palco vazio); presets de deformador (`GridPreset`, `BendPreset`) e pontos da linha de
  dobra com tipo e alças (`BendVertex`, `tools/warp_handles.rs`).
- 2026-12-14: o instalador da segunda lista saiu no nightly `3113c20` (o primeiro só com Windows x64 e
  Linux x64, PR 1) e foi anexado na conversa para o Tiago trocar à mão: o `device_commit_files` com
  `stagedPath` recusa arquivos acima de 25 MB e o `SendUserFile` não estava disponível na sessão.
- 2026-12-14 (terceira lista, branch `feat/terceira-lista`): balde com "Don't close gaps" por
  padrão; Shift+F5/F6 apagam o intervalo selecionado (`frames::clear_keyframes`, `frame_ranges.rs`);
  um keyframe só é arrastado depois de clicado (senão o arraste faz caixa) e, movido, só ele muda
  (`frames::move_keyframe`); arrastar quadros de várias camadas move todas
  (`place_frames_of_every_layer`); camada nova acima da ativa (`layers::add_above`; o `flare` de
  linha de comando ainda cria abaixo); Looping para vários gráficos, com ícones e Reverse à parte
  (`graphic_playback.rs`); Ctrl+Shift+Z = Remove Transform (`remove_transform.rs`, redo fica no
  Ctrl+Y); F1 = Classic Tween; Enter na timeline dá play; clique num quadro abre o painel Object;
  Info fora dos workspaces; Edit Symbol entra no lugar; Edit Ease dentro do Properties
  (`ease_editor_contents`); o deformador do pai entorta o filho (`flare-eval` `bend_by_followed`).
  No mesmo lote, a pedido dele: Bend Line liso (alças das curvas pela derivada do deformador,
  `Mapper::handle`; tangente e curvatura analíticas; o lado de dentro de uma dobra apertada é
  segurado pela curva mais fechada perto, `bend.rs` `sharpest`/`inside_of_bend`); caixa de seleção
  em volta do desenho dobrado (`common/bent_bounds.rs`); alças nos pontos da grade do Asset Warp
  (`GridHandles`, patch de Bézier em `grid.rs`, `deformer/grid_handles.rs`); clique no quadradinho
  de cor da camada = camada em contorno (`outlined_layers`, `DrawnShape::layer`,
  `flare_render::outline_layers`; Shift+clique troca a cor); Merge Drawing por padrão
  (`drawing_mode_kept` nas preferências), caixa ou laço cortando o desenho solto
  (`lasso::split_merged`) e Modify > Shape > Smooth (`flare_tools::smooth`).
  Falta: Edit Symbol no lugar ainda ignora espelho, rotação e escala desigual (`in_place.rs`
  `placement` só guarda posição e escala uniforme); o contorno por camada vale só para camadas
  da cena; uma dobra muito apertada deixa uma "fechadura" lisa por dentro.
- 2026-12-14: a terceira lista entrou na `main` (`a0414b6`) e saiu no nightly do mesmo commit,
  anexado na conversa como `flare-desktop.exe`.
- 2026-12-15 (quarto lote, branch `claude/project-thread-whd1o9`): Space segurado no palco empresta
  a Hand (`tools/hand.rs` `follow_space_hand`/`lend_space_hand`; Space só dá play depois de um
  clique na timeline); Edit Symbol no lugar mostra espelho, rotação, escala desigual e inclinação
  (`InPlace::shape`, o palco pinta reto e depois deforma a lista de pintura com
  `flare_ui::view::warp`, e o ponteiro volta pela matriz inteira); dobra muito fechada do Bend Line
  vira vinco (`deform/bend_fold.rs`: acha onde a linha de dentro cruza a si mesma e prende ali;
  num grampo sem cruzamento continua a compressão antiga); botão Smooth nas opções da Selection e
  do Lasso.
- 2026-12-15 (quinto lote, mesmo branch): som sem scrub e tocando do meio
  (`workspace/sound.rs` `starts_from_playhead`); som dentro de símbolos, aninhados, no play e no
  vídeo (`flare-eval` `sounds.rs` `sound_starts`; o documento de rascunho do símbolo leva os sons,
  `flare-editor` `context.rs`; sons novos entram na biblioteca ao sair do símbolo, `symbols.rs`
  `exit_symbol`), com `Instance::silent` e a caixa "Tocar os sons de dentro" (`instance_sound.rs`);
  pivô (`Instance::pivot`, `flare_tools::pivot`, `workspace/pivot.rs`: pivô próprio da instância ou
  temporário para desenho solto e vários objetos; o giro do Free Transform usa o pivô); alças das
  curvas na Subselection (`subselection/handles.rs`, `tools/anchors.rs`); várias camadas com
  Ctrl/Shift e Delete Layer em todas (`layer_pick.rs`); biblioteca única com filtro Tudo/Símbolos/
  Mídia (`LibrarySection::All`); painéis flutuantes e fechados (`flare-dock` `floating.rs`,
  `workspace/floating_panels.rs`); K = trocar cores (Bucket em Shift+K); contorno da camada
  redesenha na hora (`stage_look`); Smooth no Object. `Instance::with_transform` agora preserva
  cor, pivô e som ao transformar.
  Falta: comando/MCP para silent e pivô; SWF/HTML5/`.fla` não levam som de dentro de símbolo nem
  o pivô (`transformationPoint` do XFL); escala com Alt em volta do pivô.
- 2026-12-15 (sexto lote, mesmo branch): um panic num frame não fecha mais o editor
  (`flare-shell` `ui/window.rs` faz `catch_unwind` em volta de `workspace.show`; três seguidos
  fecham como antes; `Workspace::recover_from_fault` volta à Selection e força o autosave) e todo
  panic vai para `crash.log` na pasta de configurações (`%APPDATA%\Flare-Animate\Flare\config`
  no Windows; hook em `apps/flare-desktop/src/main.rs`). Se o Tiago disser que fechou de novo,
  peça esse arquivo. Balde em Merge Drawing vira desenho solto e junta com o preenchimento da
  mesma cor sem cortar linhas (`drawing::join_poured`, `paint/place.rs`); Smooth não desiste por
  causa de um pedaço de 2 pontos (`smooth/mod.rs` `polyline`); painel solto numa linha ganha aba
  de novo (`flare_dock::give_panels_tab_rows`, `simplification()` sem `prune_single_child_tabs`);
  atalhos do usuário sobrevivem a defaults novos (`ShortcutMap::from_json_or_default` leniente).
  A causa do fechamento com a Subselection não foi achada nos testes.
  Para checar `flare-desktop`/`flare-shell` aqui: `apt-get update && apt-get install -y libasound2-dev`.
- 2026-12-15 (sétimo lote, mesmo branch): o fechamento com a Subselection era a placa de vídeo
  recusando um frame grande demais (o `crash.log` dele: `egui_index_buffer` de 800 MB, acima de
  256 MB). Os pontos da Subselection viraram uma malha só, só os visíveis, no máximo 20 mil
  (`tools/anchors.rs` `draw_anchor_points`), e o `flare-shell` corta um frame grande demais em vez
  de deixar o wgpu fechar o programa (`ui/card_budget.rs`). O `crash.log` dele fica em
  `C:\Users\User\AppData\Roaming\Flare-Animate\Flare\config` (pasta liberada só para leitura
  nesta conversa). Som com corte (`SoundCue::trim`, `SoundTrim`; `trim_cue`; Properties > Frame
  > Som, `panels/sound_trim.rs`). Frame Picker do gráfico (`workspace/graphic_frames.rs`, botão
  ao lado de First no Looping).
  Falta: SWF/HTML5/`.fla` ignoram o corte do som; comando/MCP para cortar som.
- 2026-12-17 (nona lista, branch `fix/nona-lista`): F7 num keyframe cria o vazio no quadro
  seguinte (`layers.rs` `frame_op_target`); som vai junto com os quadros (`FrameClip::cues`,
  `frames/sounds.rs` `copy_frames_heard`/`remove_sounds`, Delete num clique na barra do som) e é
  escolhido em Properties > Frame > Som (`set_frame_sound`); Free Transform e caixa da Selection
  giram com um símbolo girado (`flare_tools::free_transform::Frame`, `instance_frame_at`,
  `turned_box`); Lip Sync virou janela aberta por botão, Color Effect acima; Smooth e Union embaixo
  das cores; números do onion skin só nas abas da régua; `flare_ui::fields` (`action_button`,
  `quiet_number` com X/Y/W/H, `angle_field` com disco de ângulo); símbolo arrastado da biblioteca
  para o palco (`SymbolDrag`, `place_symbol_at`); seleção de parte de um desenho é desfeita se
  solta sem mexer (`rejoin_untouched_cut`) e Modify > Shape > Union junta pedaços
  (`drawing::join_shapes`).
  Sugestão ainda não feita: campo de rotação no Object para a instância.
- 2026-12-17 (décima lista, branch `claude/project-thread-onhymj`): todo `chrome::section` recolhe
  (clique no título; `folded_section` começa fechado, usado no Publish); aba Doc com tamanho e fps no
  topo e o giro do palco sempre visível (`view_turn_controls`); Object sem Display/Filters, com
  Effects da camada e Lip Sync/Edit Symbol na segunda coluna; efeitos animáveis (`flare-fx`
  `keys.rs`, `Node::value_at`, linear; `flare fx key/unkey`, `set_effect_keys`/`remove_effect_key`);
  som esticado sem mudar o tom (`Stretch` no `SoundCue`, WSOLA em `flare-audio` `stretch.rs`, feito no
  worker `AudioJob::Stretch`; `flare sound-stretch`, `stretch_sound`); camada Mute e Solo
  (`Layer::muted/solo`, solo só no palco; `flare layer mute/solo`, `set_layer_sound_and_solo`);
  som da biblioteca solto no palco, arraste pela prévia, duplo clique no som abre o editor; painéis
  não encolhem com a janela minimizada (`flare_dock::too_small_for_panels`, suposição: a causa era a
  área minúscula ao minimizar).
  Falta: SWF/HTML5/`.fla` ignoram o esticado; Hear do editor de som toca sem esticar; ease nas chaves
  de efeito.
- 2026-12-18 (traço estabilizado, branch `claude/project-thread-gm8n3x`, a partir do Lazy Nezumi):
  modos do estabilizador para Pencil, Brush e Borracha (`flare_input::Steady`, `SteadyMode`: Média
  móvel, Média + alcançar com `tick` a cada frame, Fio puxado com o fio desenhado no palco) e réguas
  (`flare_tools::guide`: paralelas, perspectiva com 1 a 3 pontos de fuga escolhidos pela direção
  inicial, elipses concêntricas), ligados em `workspace/tools/steady_stroke.rs` e
  `panels/steady_options.rs`; "Posicionar no palco" arrasta os pontos da régua. Linha de comando e
  MCP pelo `HandRequest` do Brush (`--steady`, `--guide`...). Falta: simetria radial (N cópias),
  régua de grade/ângulo fixo, pressão suavizada à parte, os pontos da régua não são salvos.
- 2026-12-18 (décima segunda lista, branch `claude/project-thread-b11bpv`): clique no palco seleciona
  camada e quadro na timeline (`timeline_box.rs` `timeline_follows_selection`, chamado em `stage.rs`);
  pastas na biblioteca pelo nome com `/`, como no Animate (`flare_tools::library::folders`,
  `library_folders.rs`, `panels/library_tree.rs`; o XFL exportado lista `DOMFolderItem`); Tool tab
  ganha do Frame com ferramenta de desenho (`props_context`); S = Smooth, X = trocar cores, W = balde
  (Ink Bottle e Mirror sem letra; sets de atalho tiram a tecla de quem a tinha, `set_bindings`);
  traço preto no começo de cada keyframe (`timeline_cells::span_marks`); F6/F7 em camada sem quadros
  ou antes do primeiro keyframe (`frames/split.rs`); painel Color com Solid/Linear/Radial e rampa de
  stops (`gradient_ramp.rs`, `Paint::gradient_pick`); cor escolhida repinta o desenho selecionado
  (`paint_follow.rs`, `flare_tools::paint::recolor`, um passo de undo por arraste); ferramenta
  Gradient Transform, tecla F (`flare_tools::paint::gradient_transform`,
  `tools/gradient_transform.rs`); mover um desenho não vira mais o degradê radial em linear
  (`common/content.rs`); Ctrl+V: no Windows o egui-winit só manda Paste se a área de transferência tem
  texto, então copiar no Flare põe uma linha de texto nela (`clip_to_system`) e `PasteImage` e
  Ctrl+V solto também colam (`furniture.rs` `is_paste`).
  Falta: CLI/MCP para pastas (não há `symbol rename`); pasta vazia não é salva no arquivo.
- 2026-12-18 (décima terceira lista, branch `claude/project-thread-h2l1d8`): pasta da biblioteca
  renomeia (o campo pedia o foco a cada frame e o Enter não fechava; `library_tree::name_field`
  pede uma vez e fecha com Enter ou clique fora; o clique no nome da pasta caía no rótulo, que fica
  por cima, e não na resposta refeita com `interact`); duplo clique e botões Rename/Delete da barra
  valem para a pasta; escolher ferramenta traz a aba do Properties para a frente
  (`flare_dock::Layout::bring_forward`); desenho solto selecionado mostra pontinhos brancos
  (`workspace/selection_look.rs`, máscara de `flare_render::ink_mask` em cache); Delete deixa o
  keyframe vazio (`eraser::delete_many`); Break Apart em objeto de desenho vira desenho solto e
  grupo/símbolo devolve desenho solto (`grouping::merge_drawing_object`); bolinha do Edit Ease só
  com Preview; F6 em vários quadros (`frames::insert_keyframes`, `--to` no CLI/MCP); mapa de
  camadas pai (`workspace/parent_map.rs`, `layer_link::hierarchy`): arrastar nome sobre nome liga,
  clique seleciona no palco.
- 2026-12-18 (congelar efeitos, branch `claude/project-thread-cd7dw7`): Modify > Timeline > Freeze
  Effects for Export / Unfreeze Effects. Camada com efeitos vira imagem por quadro (efeitos
  desenhados dentro; `effects::record` pula efeitos de keyframe `effects_drawn`); keyframe com
  deformador vira formas já dobradas (vetor). Tween vira um keyframe por quadro diferente
  (`Frame::signature`), tween que leva a um congelado também congela. Os originais ficam no
  primeiro keyframe da corrida (`flare_document::Frozen`, gravado em `wire/span.rs`);
  `flare_tools::freeze` (plano, `flatten`, `unfreeze`), `flare_runtime::freeze_effects` (worker de
  pixels), floco de neve em `timeline_cells.rs`, `flare freeze`, MCP `freeze_effects`/
  `unfreeze_effects`. O SWF agora grava bitmaps (`flare-publish` `bitmaps.rs`,
  `DefineBitsLossless2`). Falta: HTML5 ainda recusa bitmaps; máscara dentro de símbolo some no
  congelado vetorial.
- Ideias oferecidas e ainda não pedidas: giro horário/anti-horário no classic tween e ease com
  vários pontos.
- Detalhes que custaram tempo nesses lotes:
  - Rode `rustfmt` como `RUSTUP_TOOLCHAIN=stable rustfmt --edition 2024 ...`; sem isso ele tenta
    baixar o 1.99.1 e falha.
  - Rodar `rustfmt` num `lib.rs` formata o crate inteiro.
  - Comandos longos devem usar `run_in_background` da ferramenta, não `&`, que é morto no fim da
    chamada.
  - Na `docs/SURFACES.md`, um `|` dentro de crases quebra a linha da tabela (o CI reprova). Rode
    `cd scripts/tests && python3 -m unittest test_surfaces`.
  - `apps/flare-cli/src/commands.rs` está com 496 linhas: um comando novo vai num arquivo próprio,
    como `deform.rs` e `parent.rs`.
  - O teste `splash::the_card_is_light_on_the_left...` às vezes falha no Mac e passa ao rodar de
    novo. As máquinas Mac do GitHub às vezes nem aparecem (job "cancelled"): rode de novo só o que
    falhou, quantas vezes for preciso; Linux e Windows verdes bastam para juntar na `main`.
  - O `clippy` do CI (1.99) tem lints que o 1.97 daqui não tem (ex.:
    `needless_borrows_for_generic_args`); confira o log do CI.
  - `gh release view` usa GraphQL e é bloqueado; use
    `gh api repos/tiagosaadanimator/Flare/releases/tags/nightly`.
  - A pasta `Downloads\Flare` pode precisar ser pedida de novo (`device_request_folder_access`)
    numa conversa nova.
