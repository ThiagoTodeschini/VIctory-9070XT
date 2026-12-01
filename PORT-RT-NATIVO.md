# Port do RT nativo (DXR 1.1 RayQuery) do VIctory-Fast para o fgfix

> **Nota sobre os códigos de commit:** os códigos deste fork citados aqui (`c0e4421f`, `4f055a00`, `c6eb29c0`, `7b5774e0` etc.) são os do ramo de trabalho privado. No ramo público os mesmos commits têm outros códigos; ache cada um pelo assunto (`git log --oneline`). Os códigos de outros repositórios (VIctory-Fast `2472db10`, `da834fef` e os demais) não mudam. Pastas citadas como `VIctory-data-avatar` e `target-rt` são locais e não estão no repositório.

- **Origem:** maren-halv/VIctory-Fast `2472db10` (GPL-3.0).
- **Base:** `fgfix` `93d4aa4a`, branch `rt-nativo`, só commits locais.
- **Chave:** `VICTORY_NATIVE_RT=1`. O padrão é desligado.
- **Situação em 29/11/2026, 22h30:** roda no jogo, estável, e a imagem é igual à do VIctory-Fast no mesmo lugar (seção "Segundo teste: normais e imagem"). O primeiro teste derrubava a placa; a causa foi achada e corrigida (seção "Primeiro teste no jogo"). Ainda há itens de desempenho e um de imagem que o Fast também tem (seção "O que ainda falta").

## Commits

| Commit | O que tem |
|---|---|
| `c0e4421f` | shader: os loops BVH do RDNA2 viram RayQuery SM 6.6, mais o reuso de leituras de estado no `opt.rs` |
| `09706c27` | gpu: `dxr.rs` e os ganchos |
| `84b6df38` | hle: módulo `XboxBvhBuilder` |
| `1c69f9da` | este relatório (primeira versão) |
| `e02b0d9b` | correção: a tabela de normais do RT fica como root view (era a queda) |
| `c0fcdd99` | correção: estruturas só são despejadas junto com um buffer que teve cópia |
| `391de5ab` | correção: descritor de TLAS que não pôde ser feito aponta para o TLAS vazio |
| `0818ba3a` | correção: ordem do envio, `untouched()`, build de diagnóstico |
| `4f055a00` | correção: normais do RT quando o TLAS chega por tabela de descritores |

## Primeiro teste no jogo (29/11, noite)

### O que aconteceu

- **Sintoma:** `device removed` (`0x887A0006`) de 1,4 a 1,8 s depois das primeiras BLAS estáticas, na hora em que o mundo carrega. Igual em safe e em FAST, com e sem `VICTORY_DXR_ASYNC_COMPUTE=0`. O Windows registrou `LiveKernelEvent 141`.
- **Como foi achado:** exe de diagnóstico (`target-rt\diag\victory.exe`) com `VICTORY_D3D12_DRED=light`. O relatório do driver mostrou falha de página durante o primeiro `ExecuteIndirect` do `CS_RaytraceVBuffer` (`6d7fe7745ab9c6d8`), o shader que dispara os raios.
- **Causa:** o port trouxe do Fast o trecho do `draw.rs` que liga a tabela de normais (`SLOT_DXR_NORMALS`, t251) como root view, mas não a linha do `pipeline/host.rs` que mantém esse slot como root descriptor. A assinatura declarava uma tabela de descritores e a lista punha um endereço nela; o shader lia um descritor lixo.
- **Por que os testes de antes não viram:** o `pipeline/host.rs` não foi aberto no port, o DXIL é válido e a tradução com RT desligado não muda.

### O que foi corrigido

| Arquivo | Diferença em relação ao Fast | Efeito |
|---|---|---|
| `pipeline/host.rs`, `draw.rs` | `SLOT_DXR_NORMALS` não estava na lista `ours`; o `draw.rs` ligava mesmo com endereço 0 | a queda |
| `shadow.rs` | `unregister()` despejava estruturas de todo buffer liberado; o Fast só despeja as de buffer com cópia | BLAS sumindo |
| `host.rs` (`submit`) | `record_submission` rodava antes de esperar a rodada dos heaps; um TLAS criado nela ficava sem a inicialização vazia naquele envio | TLAS não inicializado (possível trava) |
| `host.rs` (`untouched`) | não contava `dxr_ops` nem `kept_shadows` | ordem das montagens num corte de lista |
| `descriptor/host.rs` | `null_like` sem o caso de TLAS; o gêmeo virava view de buffer | raio em descritor de outro tipo |
| `dxr.rs` (`evict_range`) | só nosso: despejar um TLAS avança a época, para os slots serem refeitos | slot apontando para fatia liberada |

O build de diagnóstico não compilava (quatro erros em código que só existe nele); foi consertado no `0818ba3a`. O `host::fail` agora anexa os dados do DRED.

### Resultado

Mesmo lugar (o save carrega sozinho), exe release, modo FAST, gerador de quadros ligado:

| | fps reais | fps na tela | preparo na CPU | tempo na placa |
|---|---|---|---|---|
| RT desligado | 35,5 | 71 | 15 ms | ~1 ms |
| RT nativo | 22 | 44 | 11 ms | 32 ms |

- Por quadro, com RT: cerca de 51 BLAS dinâmicas, 45 refits e 5 TLAS. No Fast eram 66, 59 e 5, em outro lugar do mapa.
- 3,5 min no mundo sem erro nem `device removed`, em safe (exe de diagnóstico) e em FAST (exe release).
- Com RT o limite passa a ser a placa, não a CPU.
- `cargo test -p victory-gpu --release`: 450 ok, como antes. O `victory-shader` não foi alterado.
- A imagem só foi conferida no segundo teste (seção seguinte).

### Ferramentas novas

- `VIctory-data-avatar\rt-testes\gerar-variante.ps1`: gera um launcher novo a partir do "Testar RT nativo nosso S.bat" com chaves a mais, outro exe e log `rtnosso-<tag>-<modo>-<data>.log`. Grava o código de saída em `<log>.exit` e não espera tecla.
- `VIctory-data-avatar\rt-testes\abrir-variante.ps1`: abre uma variante pelo WMI depois de ver o que está em primeiro plano, e liga o registro de memória a cada segundo.
- `VIctory-data-avatar\ferramentas\acompanhar-rt.ps1`: acompanha o log (DXR, estatística por quadro, erros, memória).
- `VIctory-data-avatar\rt-testes\capturar-janela.ps1`: copia da tela só a área da janela do jogo e grava um PNG (`-GamePid`, `-Out`). Diz se o jogo estava em primeiro plano.
- Para fechar o jogo por comando use `WM_SYSCOMMAND`/`SC_CLOSE` na janela. `CloseMainWindow()` destrói a janela e deixa o processo rodando.

## Segundo teste: normais e imagem (29/11, 22h)

### Correção das normais (`4f055a00`)

- **Causa:** o `CS_RaytraceVBuffer` alcança o TLAS por tabela de descritores. `slot_word` só lia a palavra do host para views do heap, então a base das normais do TLAS saía 0 e toda normal de acerto era (0,0,1).
- **O que mudou:** `slot_word(src, tlas)` no `lower.rs` lê a palavra também para view de tabela, pelo slot do heap, na tabela de strides (t255). `write_tlas_word` no `descriptor/host.rs` grava a palavra quando uma view de TLAS é feita num slot dinâmico (`make_at`, `make_listed`).
- **Diferença para o Fast:** ele usa um slot próprio (`SLOT_TABLE_STRIDES`, t252) que aponta para a mesma tabela do host. Aqui o t255 bastou; não há slot novo.
- **Conferido:**
  - RT desligado: os 25.694 shaders saem idênticos (`golden-cross.sh`).
  - RT ligado: o DXIL do shader de raios passou de 0 para 2 e 8 leituras de t255 nas duas variantes.
  - `victory-shader` 331 ok; `victory-gpu` 450 ok (ver o teste intermitente abaixo).
  - No jogo (release, FAST): 3 min a 23 fps reais / 46 na tela, 0 erros, nenhuma BLAS faltando, saída limpa.
- **Revisão independente** (lado shader e lado host, cada um tentando refutar): aprovada. Ressalvas menores, não corrigidas:
  - a palavra de um TLAS antigo pode sobrar num slot dinâmico reutilizado (o Fast zera). Nesse caso o slot tem o TLAS vazio ou uma view que não é TLAS, então o efeito é desprezível;
  - por declarar t255, o shader de raios entra na passada do heap (`heap_buffers`); o t252 do Fast evita isso. O custo não foi medido;
  - a leitura de t255 se repete em cada bloco, sem o hoist do Fast (`hoisted_slot_dword`).

### Teste intermitente do `victory-gpu`

`descriptor::host::tests::views_off_their_elements_get_a_copy_of_their_bytes` falhou em 2 de 32 rodadas da suíte. Já é assim na base `93d4aa4a`: o resultado depende do endereço que o Windows dá ao vetor do teste (falha quando o offset dentro da janela de 4 MiB é múltiplo de 456, cerca de 1,8% das vezes). A branch não mexe nesse caminho. Não foi corrigido.

### Imagem

Mesma cena em todas as capturas (varanda da casa; o save carrega sozinho). Arquivos em `VIctory-data-avatar\rt-testes\capturas`.

| Captura | Configuração | O que mostra |
|---|---|---|
| `rtoff-2.png` | RT desligado | cena bem iluminada |
| `antes-3.png` | RT nativo antes da `4f055a00` | tudo fora do sol direto quase preto |
| `rt-normais-2.png` | RT nativo com a `4f055a00` | igual, um pouco mais escuro |
| `fast-3.png` | VIctory-Fast com RT nativo | a mesma silhueta preta (o save dele está em outra hora do dia) |
| `faixa-2.png` | RT nativo + `VICTORY_AMBIENT_RT=0.5,4` | sombras iluminadas, com mais contraste que sem RT |

- **As sombras pretas não são defeito do port:** o Fast mostra o mesmo no mesmo lugar. A luz indireta que o jogo traça sai quase preta ao ar livre nos dois.
- **Por que sem RT fica claro:** sem RT a luz indireta é o substituto do `ambient.rs` (`VICTORY_AMBIENT=0.8`). Com RT o substituto se desliga (`ambient::on`).
- **Saída que já existe no fork:** `VICTORY_AMBIENT_RT=<mín>,<máx>` mantém a luz traçada entre esses múltiplos da estimativa do substituto. Com `0.5,4` o fps é o mesmo (22 reais / 44 na tela). Launcher: `rt-testes\Testar RT nativo - faixa.bat`.
- **fps no mesmo lugar:** nosso RT nativo 22 a 23 reais (44 a 46 na tela com o gerador); VIctory-Fast 13, sem gerador.

## O que foi portado, arquivo por arquivo

### victory-shader

- **`emit/rayquery_lift.rs` (12.545 linhas) e `emit/rayquery_tests.rs` (3.074):** são cópias. As mudanças ficam só nos testes:
  - `host_settings()`, `translation_fingerprint()` e `resource::track` rodam dentro de `with_native_rt_active(true, …)`;
  - o bit do `MIRROR_TLAS` fica em `host_settings()[3]` (aqui o vetor tem 4 posições, no Fast tem 5);
  - sai o campo `wait` de `ir::Inst`, que o nosso `ir` não tem.
- **`emit/lower.rs` e `emit/mod.rs`:** ganchos do lift e as sub-chaves `VICTORY_NATIVE_RT_*` com os padrões do Fast. A escolha por shader (`VICTORY_NATIVE_RT_FILTER`) passa por um thread-local durante o lower.
- **`emit/shader.rs`:** ops DXIL `allocateRayQuery` e `rayQuery_TraceRayInline` / `Proceed` / `Abort` / `Commit*` / `State*`.
- **`emit/bitcode.rs` e `bitcode/census.rs`:** `Op::Alloca`.
- **`emit/bitcode/opt.rs`:** casos do `Alloca` e o reuso de uma leitura `rayQuery_State*` (detalhes em "Helpers adaptados").
- **`resource.rs`:** com RT ligado, a falta de base é checada antes de "two computed terms", como no Fast; o acesso então cai na memória do título. Com RT desligado, a ordem é a do fgfix.

### victory-gpu

- **`dxr.rs` (10.032 linhas):** BLAS/TLAS, refit, compactação, TLAS espelho, buffer de normais e fila de compute assíncrona.
- **`host.rs`:**
  - fila de compute e fences (`skin_fence`, `dxr_fence`);
  - envio com DXR (`execute_with_dxr_async`);
  - checagem de DXR Tier 1.1;
  - `dxr_ops` / `kept_shadows` nas listas;
  - estatística por quadro (`native DXR per frame:`).
- **`descriptor/host.rs`:** SRVs de TLAS e seus raw twins (TLAS espelho), mais `refresh_tlas`.
- **`draw.rs`:** SRV de normais.
- **`ambient.rs`:** o RT nativo conta como "há raios".
- **`pipeline.rs`:** reidratação estática pelo builder.
- **`resource.rs`:** VRAM reservada ao DXR.
- **`shadow.rs`:** despejo quando o buffer é liberado.
- **`shader_cache.rs`:** chave separada com RT ligado.
- **`list.rs`, `watch.rs`, `memory.rs`:** helpers (tabela abaixo).
- **`lib.rs`:** registra o módulo.

### victory-hle

- **`modules/bvh_builder.rs` (687 linhas):** sem mudança. Só é registrado quando `victory_gpu::dxr::enabled()`.

## Helpers adaptados

| No VIctory-Fast | Aqui |
|---|---|
| `list::queue_dxr_op` | Novo em `list.rs`. Se a lista thin ainda não tem lista do host, vai por `thin::defer` (o Fast grava no próprio fluxo thin). |
| `watch::range_write_epoch` | Feito sobre o diário de escritas do fork (`writes()`): devolve o maior número de consulta das páginas. Sem resposta, devolve um número novo a cada chamada, o que força rebuild. |
| `memory::pin_extracted` / `release_extracted` | Novos, com contador `pinned` por página. Só ficam ativos com RT ligado, `SUPPRESS_BUILDER` ligado e `VICTORY_BVH_BUILDER` ≠ 1 (mesma condição do Fast). |
| `memory::ready` | Já existia. |
| `host::retire_com_async` / `retire_vram` | Viraram `host::retire` / `host::retire_resource`. |
| `host::copy_mapped_ok` | Novo: `watch::writing` + `host::read`. |
| `descriptor::host::bump_buffer_view_cache_epoch` | Novo (`TLAS_EPOCH`), com `HostHeap::refresh_tlas` chamado no envio. |
| `shadow::is_tripwired` / `read_tripwired_into`, `gpu_only_skip` | Ficaram de fora: o fork não tem tripwires. A leitura vai por `safe_read_guest_bytes`; um TLAS ilegível é marcado e pulado. |
| `skip_builder_rt_off` | Sempre `false`: o fgfix repassa as chamadas do builder. |
| `opt.rs` `RayQueryRead` / `RayQueryMut` | Não viraram classes de efeito. Leituras e mutadores são achados pelo nome, só em módulos com `rayQuery_*`. Uma leitura dominada pela mesma leitura, sem mutador do mesmo handle no caminho, é reaproveitada. |

Sobre o `opt.rs`: o driver da AMD dá outro valor numa releitura de estado em outro bloco. Sem esse reuso, o próprio Fast falha em `gpu_rayquery_fno_speculative_state_vars_and_dynamic_flags`; testei com `VICTORY_SHADER_OPT=0`.

Estas funções já existiam no fork e as assinaturas batem (compila): `shadow::find`, `resource::pc_format`, `descriptor::with_view_heap`, `pipeline::builder_runs`, `copystat::command_took`, `host::timing` e `frame::current`.

## O que ficou de fora, e por quê

- **Melhorias do Fast fora do RT:** `resource.rs`, o campo `wait` de `ir.rs`, `structure.rs`, `native.rs`, o LICM e outros passes do `opt.rs`. Mudariam a tradução com RT desligado.
- **`pipeline/make.rs` e a chave `BVH_SKIP_OFF` do Fast (prefixo VICTORY):** o primeiro pula `CS_RaytracingResolve` quando não há raios. Os dois mudariam o comportamento com RT desligado.
- **`list/thin.rs`:** o Fast grava `DXR_OP` no fluxo thin; aqui foi trocado por `thin::defer`.
- **`host/panel.rs`:** só o rótulo "DXR", cosmético.
- **`heap_worker.rs`:** só comentários.
- **Atalho do Codex nos `build.rs`:** os placeholders `PORT_VERIFIED_*` nunca batiam e foram removidos. A chave padrão do cache usa `TRANSLATOR_VERSION`, que continua 2.

## Verificação (29/11)

- **Build:** `CARGO_TARGET_DIR=target-rt cargo build --release -p victory` funciona.
- **Testes de shader:** `cargo test -p victory-shader --release` dá 331 ok, 0 falhas, 4 ignorados; o fgfix dá 305. Os 26 a mais são de RayQuery, inclusive os de GPU, rodados na RX 9070 XT. Rodei com `--skip the_record_count_of_a_structured_buffer_read_by_index`, porque esse teste dá access violation também no fgfix `93d4aa4a` puro.
- **Testes de GPU:** `cargo test -p victory-gpu --release` dá 450 ok, 0 falhas. O fgfix deu 420 na rodada do Codex.
- **RT desligado:** o fgfix fez o cache do `shaders.rpf` (25.694 shaders, com o env de tradução do `Jogar Series S.bat`), e o port retraduziu tudo com `victory shaders`.
  - Os 25.694 foram retraduzidos, 0 saíram diferentes e as chaves são as mesmas.
  - 195 não traduzem, nos dois, pelo mesmo motivo.
- **RT ligado:** 47 shaders declaram DXR Tier 1.1, o mesmo número do VIctory-Fast. Nenhuma chave em comum com o cache normal.
- **Ressalva:** a prova dos "0 diferentes" rodou com o exe de antes de dois ajustes que não mexem na tradução (comentários e `build.rs`). Para confirmar com o exe atual, rode de novo `target-rt\verification\golden-cross.sh` (72 s).
- **Onde estão os arquivos:** scripts e logs em `target-rt\verification` (`golden*.sh`).
  - O VIctory recusa cache dentro do repositório, então os caches de teste ficam fora dele.
  - Os `.toml` apontam para a pasta temporária da sessão; refaça as pastas se ela tiver sumido.
- **Builds de referência:** `target-rt\fgfix-ref` e `target-rt\fast-ref`, compiladas a partir de cópias `git archive` em `target-rt\fgfixcopy` e `target-rt\fastcopy`. A `fastcopy` tem uma linha de debug `RQ_DUMP` num teste; é só cópia.

## Riscos

- **Device removed:** o do primeiro teste foi resolvido (seção "Primeiro teste no jogo"); `VICTORY_DXR_ASYNC_COMPUTE=0` não mudava nada. Se voltar a acontecer:
  1. rode a variante `rt-testes\Testar RT nativo - dred.bat` (exe de diagnóstico com `VICTORY_D3D12_DRED=light`): o erro traz o endereço da falha, a lista e o comando em que a placa parou;
  2. só depois teste as chaves `VICTORY_NATIVE_RT_COMPACT=0` e `VICTORY_NATIVE_RT_REFIT=0`.
- **Memória:**
  - há VRAM reservada ao DXR (128–256 MB no mínimo; ajustável com `VICTORY_CARD_ROOM_FOR_DXR_MB`);
  - com `VICTORY_BVH_BUILDER=1`, que o launcher usa, a liberação das páginas de BLAS estática extraída fica desligada, então gasta mais RAM;
  - a interação com a residência sem MakeResident não foi testada.
- **CPU:** `range_write_epoch` consulta o diário ou o kernel para cada geometria dinâmica, e o fork já é limitado por CPU.
- **Modo FAST (`VICTORY_THIN=1`):** as ops DXR são adiadas por `thin::defer`, e a ordem pode diferir da do Fast. Teste primeiro o modo padrão (safe).
- **Cache:**
  - com RT ligado, todo shader ganha chave nova; a primeira execução traduz tudo de novo (minutos de tela preta ou quebrada), e a pasta `cache` cresce cerca de 1 GB;
  - com RT desligado, nada muda;
  - `VICTORY_SHADER_KEY=source`, que nenhum launcher usa, muda a chave como qualquer mudança de código.
- **Tradução com RT ligado:** pela mudança no `resource.rs`, alguns compute shaders que falhavam no fgfix passam a traduzir, como no Fast.

## O que ainda falta

Achados da auditoria arquivo por arquivo contra o Fast (29/11, noite). Nenhum derruba o jogo; estão em ordem de valor.

1. **Luz indireta do RT quase preta fora do sol direto (imagem).** Igual no VIctory-Fast (seção "Segundo teste"), então não é diferença do port. A causa real não foi investigada (o que os programas do jogo devolvem para um acerto). Saída prática: `VICTORY_AMBIENT_RT=0.5,4`, já testada.
2. **Modo FAST com a fila assíncrona (possível problema de imagem ou estado).** Com `VICTORY_JOIN_PARTS=8`, o `submit` calcula os cortes das partes, mas `execute_with_dxr_async` manda tudo num `ExecuteCommandLists` só. O Fast junta as partes de outro jeito. O teste em FAST rodou 3,5 min sem erro; a imagem não foi conferida.
3. **Desempenho na placa (32 ms por quadro).**
   - Os shaders convertidos ainda declaram a pilha LDS e os fatos de wave do código BVH removido (`dead_bvh_lds`, `live_insts` no Fast).
   - O Fast troca para Wave32 os shaders com loop AnyHit em RDNA; aqui `has_anyhit_loop` nunca é usado.
   - Todo envio passa pela espera dos heaps e pelo replay do RT, inclusive as cópias de apresentação do gerador de quadros (o Fast tem `execute_own_copy` e `needs_heaps`).
   - `watch::range_write_epoch` consulta o diário por página, umas 150 vezes por quadro.
4. **BLAS faltando depois da limpeza periódica.** No exe de diagnóstico, cerca de 30 a 80 instâncias por quadro (de ~3.500) ficam sem BLAS depois que a limpeza por inatividade (600 épocas, ~45 s) remove umas 1.160 estruturas. O código é o mesmo do Fast, e no exe release a contagem fica sempre em 0 porque a telemetria só existe no de diagnóstico. Não se sabe se o Fast também perde.
5. **Menores:** `thin::defer` não libera a closure de uma op de RT quando a lista é reiniciada antes de ser entregue; a VRAM de slabs retirados não é descontada (`retire_vram`); as três ressalvas da revisão da `4f055a00` (seção "Segundo teste").

## Onde parou

- O launcher `Testar RT nativo nosso S.bat` usa o exe release com todas as correções (`target-rt\release\victory.exe`, 29/11 19:12, igual ao commit `4f055a00`).
- A imagem com RT nativo é a do Fast. Para não ter sombras pretas, o dono do fork escolheu a faixa.
- **Launcher de jogo:** `VIctory-data-avatar\Jogar Series S RT.bat` = o launcher de teste + `VICTORY_AMBIENT_RT=0.5,4`, FAST por padrão (argumento `SAFE` para o modo seguro), log `seriess-rt-<modo>-<data>.log`. Os valores da faixa ainda são o primeiro chute; ajustar a olho.
- Próximos passos de código, em ordem de valor: item 3 (custo na placa), item 2 (cortes do modo FAST), item 4 (BLAS faltando).
- **Memória do sistema:** depois de um reinício o arquivo de paginação volta a 8 GB e o limite de commit fica em 39,7 GB. Com navegador e outros programas grandes abertos, o jogo com RT deixa de 1 a 2 GB de commit livres (o RT usa uns 2,3 GB a mais); o Windows aumenta o arquivo de paginação sozinho quando chega perto. Fechar programas ou fixar um arquivo de paginação maior resolve.

## Luz indireta: sincronização com o VIctory-Fast `da834fef` (30/11/2026, ramo `rt-luz`)

Ramo `rt-luz` = `lod-corte` (`ffa347cd`) + `c6eb29c0` (o port) + `7b5774e0` (consertos da revisão). Worktree `VIctory-avatar-rtluz`, exe `target-rtluz\release\victory.exe`. Só commits locais.

A imagem com RT estava escura: tudo o que não pegava sol direto ficava quase preto. O Fast tinha três commits depois da nossa base `2472db10` (`de676b85`, `d58a0062`, `da834fef`) que tratam disso. O código-fonte foi baixado com autorização do dono do fork (só fonte, nenhum binário).

### O que entrou

| Parte | Como |
|---|---|
| `dxr.rs`, `rayquery_lift.rs`, `rayquery_tests.rs`, `bvh_builder.rs`, `structure.rs` | mesclagem de 3 vias (nosso / `2472db10` / `da834fef`); 3 conflitos no `dxr.rs`, resolvidos para o Fast, mantendo o `bump_buffer_view_cache_epoch()` deste fork quando um TLAS sai |
| `memory.rs`: `premap_range`, `premap_range_with_write` | refeitas sobre o diretório e as arenas do fork; a página da estrutura empacotada entra como `theirs` |
| `descriptor/host.rs`: `invalidate_tlas_va`, `invalidate_tlas_meta_base` | a primeira avança a época (o `refresh_tlas` do fork refaz os slots no envio seguinte); a segunda é o novo `HostHeap::clear_evicted_tlas_strides` |
| `host.rs` | `direct_fence_completed`; `note_submitted_direct_fence` nos três `Signal` do `submit` (só com o `Signal` ok); `note_present` em todo Present de sucesso; o lote que escreve as normais espera a fila direta; `push_dxr_op` não enfileira `PremapMemory` |
| Padrões, como no Fast | `VICTORY_NATIVE_RT_MIRROR_TLAS` só liga com 1; `VICTORY_NATIVE_RT_FBT_SPLIT_MASK` passa a 0; tabela de normais com 64 TLAS e 128 MiB |
| `rt_diff.rs` | só no build de diagnóstico e sem ganchos (não é chamado) |

Ficou de fora: `evict_dead_copy`, compactação de arenas, `memory_load_dwords`, os ajustes de `land()`/`ready()` do `d58a0062` e os ganchos do `rt_diff`. Nenhum fez falta na imagem medida.

### Conferido

- `cargo test -p victory-shader` (com o `--skip` de sempre): 333 ok. `cargo test -p victory-gpu --lib`: 464 ok.
- **RT desligado:** 25.694 de 25.694 traduções refeitas sobre o cache do exe anterior, 0 diferentes (com `c6eb29c0` e de novo com `7b5774e0`).
- **RT ligado:** os mesmos 195 contêineres sem programa não traduzem, antes e depois.
- No jogo: 14 rodadas com o exe novo (11 com `c6eb29c0`, 3 com `7b5774e0`), 0 erros, nenhuma queda. Sessão parada de 10 min: 36,2 fps reais, slab de AS constante em 272 MB (~160 MB livres), RAM privada 17,1 GB, `normals_oom=0`, nenhum `TLAS_META_SLOTS exhausted`.

### Medido no jogo (Series S, mesmo save, posto de gasolina, janela de 60 s, fps reais)

| Configuração | fps reais |
|---|---|
| Sem RT (exe de antes) | 38,2 |
| RT, exe de antes, chaves do "RT mais fps" (com a faixa `VICTORY_AMBIENT_RT=0.5,4`) | 30,5 · 29,2 · 31,2 |
| RT, exe de antes, sem a faixa | 31,5 |
| RT, exe novo, com a faixa | 33,8 · 37,2 |
| RT, exe novo, sem a faixa (`VICTORY_BVH_BUILDER=1`) | 36,1 · 36,3 · 35,4 · 36,5 |
| RT, exe novo, chaves do Fast (`VICTORY_BVH_BUILDER=0`, `VICTORY_AMBIENT=0`) | 35,0 · 37,6 · 35,6 · 36,5 |

- **Imagem:** antes, a lateral do carro, as rodas e o motorista na sombra eram uma silhueta preta; depois aparecem o emblema, as rodas, o rosto e o posto ao fundo. Capturas em `VIctory-data-avatar\rt-testes\capturas\luz-2026-11-30` (`luz-antes-cru.png`, `luz-depois-cru.png`, `luz-depois-fast.png`).
- **Causa, pelo log:** `resident_as` na linha `native DXR per frame` era ~495 e passou a ~1.600. As BLAS estáticas do mundo saíam por inatividade e os raios não acertavam nada.
- **Custo:** a espera da placa por quadro caiu de 16 a 20 ms para 6,5 a 11 ms. O RT passou a custar 2 a 4 fps neste ponto, em vez de ~8.
- A faixa `VICTORY_AMBIENT_RT` deixou de ser necessária ao ar livre; sem ela a imagem nova fica mais natural. Em interiores ela (ou o substituto ligado) continua necessária: sem os dois, as janelas estouram em branco (ver "Launcher e ferramentas").

### Revisão independente (dois revisores Opus e um refutador)

Oito pontos levantados, um confirmado (baixa): `note_present` só contava Present com `S_OK`, então com a janela minimizada nada do que o RT aposenta era devolvido. Consertado em `7b5774e0`, junto com três blindagens: `premap_rehydrate_batched` e a chamada no `bvh_builder` atrás de `dxr::enabled()`, a nota do fence só com `Signal` ok, e o despejo de `tlas_meta_base` atrás de `enabled()`.

Riscos que a revisão não confirmou neste jogo e que só uma sessão longa em movimento mostra:
- BLAS estáticas não saem mais por inatividade (é o que conserta a luz). `resident_as` subiu de 1.481 para 1.831 em 10 min parado, sem ocupar slab a mais.
- Páginas pré-mapeadas de vértices/índices não voltam; limite de 3 GiB (`MOST`) e de 4.095 cópias. Medido: 2.200 a 3.400 páginas, 13 a 15 cópias.
- `invalidate_tlas_va` só refaz os slots do maior heap de views (já era assim).

### Launcher e ferramentas

- Launcher novo: `VIctory-data-avatar\Jogar Series S RT luz nova.bat` (cópia do "RT mais fps" com o exe novo). Começou com as chaves do Fast (`VICTORY_BVH_BUILDER=0`, `VICTORY_AMBIENT=0`, sem a faixa), validadas num único ponto ao ar livre; dentro de uma casa elas estouravam as janelas em branco, com clarão, névoa branca e riscos de lente. Passou a usar construtor ligado (`VICTORY_BVH_BUILDER=1`), `VICTORY_AMBIENT=0.8` e a faixa `VICTORY_AMBIENT_RT=0.5,4`, que ficou certa dentro e fora (32 a 35 fps reais no cômodo, contra 21 do exe de antes das correções de luz). Não foi isolado qual das duas chaves do Fast causa o clarão. Os outros launchers não mudaram.
- `rt-testes\medir-variante.ps1` ganhou `-AutoStart` (padrão 1): traz a janela do jogo para a frente, dá toques de Enter até o mundo carregar, mantém a tela ligada e maximiza. As rodadas não precisam mais de ninguém no PC.
- `rt-testes\serie-luz.ps1`, `serie-luz-2.ps1`, `serie-luz-3.ps1`: compilação, conferência dos shaders e rodadas desta série. Resultados em `rt-testes\serie-luz-2026-11-30.txt`.

### Não testado

- Sessão longa andando pelo mapa com o exe novo.
- RT com `VICTORY_WINDOWS_BAR_MB` (a queda de 30/11 06:41 continua sem causa isolada).
- Minimizar e alt-tab com RT depois do conserto do `note_present`.
