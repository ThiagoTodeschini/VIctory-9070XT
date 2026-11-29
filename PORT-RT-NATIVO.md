# Port do RT nativo (DXR 1.1 RayQuery) do VIctory-Fast para o fgfix

- **Origem:** maren-halv/VIctory-Fast `2472db10` (GPL-3.0).
- **Base:** `fgfix` `93d4aa4a`, branch `rt-nativo`, só commits locais.
- **Chave:** `VICTORY_NATIVE_RT=1`. O padrão é desligado.
- **Situação em 29/11/2026:** o port está completo e verificado fora do jogo. Ainda não rodou no jogo.

## Commits

| Commit | O que tem |
|---|---|
| `c0e4421f` | shader: os loops BVH do RDNA2 viram RayQuery SM 6.6, mais o reuso de leituras de estado no `opt.rs` |
| `09706c27` | gpu: `dxr.rs` e os ganchos |
| `84b6df38` | hle: módulo `XboxBvhBuilder` |

Este relatório entra no commit seguinte.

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
- **`pipeline/make.rs` e `VICTORY_BVH_SKIP_OFF`:** o primeiro pula `CS_RaytracingResolve` quando não há raios. Os dois mudariam o comportamento com RT desligado.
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

- **Device removed:** a fila de compute assíncrona com fences entre filas não foi testada no jogo neste fork. Se der device removed, teste nesta ordem:
  1. `VICTORY_DXR_ASYNC_COMPUTE=0`
  2. `VICTORY_NATIVE_RT_COMPACT=0`
  3. `VICTORY_NATIVE_RT_REFIT=0`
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

## Onde parou

Não há nada pendente no código. O próximo passo é rodar `Testar RT nativo nosso S.bat` e ler o `logs\rtnosso-*.log` mais recente:

- a linha `host DXR Tier 1.1 support`, que deve dizer `supported=true`;
- a linha `native DXR per frame:`. No Fast foram cerca de 66 builds de BLAS dinâmica, 61 refits e 5 TLAS por quadro, com 0 erros e 0 BLAS faltando.
