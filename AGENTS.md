# AGENTS.md — Local Agenda

App craft da suíte Local: agenda, tarefas e lembretes offline, sem conta, sincronizados por pasta
(um calendário = uma pasta de `.ics`). Rust puro + egui forkado. Desenho e decisões:
`docs/planos/local-agenda.md` no dev-notes; fases 1 a 5 lançadas (núcleo + CLI/MCP, Android, janela desktop, lembretes no desktop e extras); a janela mostra
agenda, dia, semana, mês, tarefas, lixeira e conflitos, com o chat de IA BYOK. Estado de cada fase: `ROADMAP.md`. Nascido de `local-app-template`.

## Regras
- **Dependências:** toda dep que entra/sai/atualiza exige `Cargo.lock` commitado +
  linha no inventário do repo `Styx-Studios/local-deps` (regra completa em
  `local-deps/WORKFLOW.md`). PR sem isso não mergea.
- **Sem fontes git:** nenhuma dependência pode apontar para `git+` (o CI valida; vale para
  `Cargo.lock` da raiz e o de `libs/craft-libs`). Tudo vem do crates.io (pinado pelo lock) ou de
  `libs/` (vendored).
- **egui/winit/craft-libs do fork vendored**, nunca do crates.io; nunca `lab-ui`.
- **craft-update, craft-mcp e craft-ai-ui têm fonte única** (`Anon5T4R/local-libs`): a cópia em `libs/craft-libs/crates/{update,mcp,ai-ui}`
  é espelho — mudança se faz na fonte e replica com `scripts/sync.ps1 -Mode push`.
- **Never-crash:** nada de `unwrap`/`expect`/`panic!`/`unreachable!`/`todo!` fora de testes (o clippy
  barra), `unsafe` proibido fora do `remind::tray` (Win32, com nota `SAFETY` em cada bloco; o resto do app tem
  `#![deny(unsafe_code)]`). Toda entrada (caminho, arquivo, argumento) é hostil até prova em
  contrário.
- **Commit:** mensagem em português, sem Co-Authored-By (o idioma é o do repo: os apps da suíte).
- **Release:** `cargo xtask version set X.Y.Z` **antes** de toda tag (o binário é quem reporta a versão
  ao updater) → tag `vX.Y.Z` → o Actions builda e publica. Mínimo local.
- **Disco:** no workspace do João vale a política de `target/` do dev-notes (`MEMORY.md` §4 — limpa o que
  está frio ou feito, mantém durante iteração ativa); fora dele, `cargo clean` ao terminar. Builds pesados são do CI.

## Estrutura
- `apps/localagenda` — o app: `main.rs` (args, ícone, janela), `app.rs` (estado), `frame.rs` (o quadro: painéis,
  `logic`), `shell.rs` (menus, About com update), `suite.rs` (lupa, IA, tema e engrenagem da barra; comandos da paleta Ctrl+K), `nav.rs` (barra de ferramentas e atalhos), `sidebar.rs`,
  `status.rs` (aviso com Desfazer), `views/` (agenda, grade dia/semana, mês, tarefas, lixeira, conflitos),
  `dialogs/` (editores, calendário, confirmações, `settings` = idioma, tema, vista e o agente em segundo plano; `background` = o interruptor "Run in the background", o mesmo em Settings e em Reminders, que chama `autostart::Switch` (`Record` nos testes: nunca toca o HKCU); `frame` garante caber na janela com botões sempre visíveis),
  `draft/` (formulários puros), `range.rs`/`layout.rs`/`taskgroups.rs`/`entries.rs` (regras puras, com teste),
  `store.rs` + `worker.rs` (a thread que lê e escreve as pastas; a UI só manda `Cmd` e desenha `Reply`),
  `subscriptions.rs` (thread própria que atualiza as assinaturas vencidas; `fetch.rs` = a única rede de calendário,
  ureq/rustls do craft-update, só https, teto de 8 MiB), `lock.rs` (cadeado e motivo de calendário somente leitura),
  `prefs.rs` (JSON da lista de pastas, do idioma, do tema, da vista, do tamanho da janela, dos calendários que tocam e do
  agente ligado, em `%APPDATA%\localagenda`), `remind/` (fase 4: `plan` = regras do planejador do Android,
  `windows` = toasts agendados por WinRT + AUMID no HKCU, `linux` = notify-rust/zbus, `agent` = `--agent` com trava
  `agent.lock` e tique de 15 s, `restart` = o agente segue as atualizações (programa trocado no disco → relança o
  novo e sai; `agent.version` ao lado da trava; a janela pede `agent.restart` a um agente mais velho e para o da 0.9, que
  não escreve versão: `LocalApp::old_agent` grava o segundo plano desligado no disco até ele sair, sem mexer no valor da janela), `tray` = bandeja do Utils com o glifo `icons/tray/` de `styx/tray-icons`, `window` =
  replanejar ao mudar e entregar numa thread; `unsafe` só no `tray`), `i18n.rs`, `i18n_guard.rs`,
  `ai/` (IA BYOK: `mod` = estado, envio, rodadas de leitura e Aplicar; `turn` = prompt com as ferramentas do MCP, contexto da
  faixa visível, leitura de `tool_calls`; `planner` = `Agenda` do `localagenda-ops` sobre as leituras da janela, que
  grava `Change`s em vez de escrever; `panel` = painel do `craft-ai-ui` com a proposta, e o formulário de conexões;
  `backend` = `local-ai`, trocado por respostas prontas nos testes), `worker::Cmd::Batch` (lote com o inverso para desfazer),
  `pickers.rs`, `fonts.rs`, `suite_entry.rs` (entrada do app no catálogo), `ui_tests/` (kittest; com
  `LOCALAGENDA_QA_RENDER=1 cargo test -p localagenda -- --test-threads=1` grava PNGs em `target/qa/`),
  `build.rs` (ícone/VERSIONINFO, catálogos i18n, fontes)
- `crates/core` (`localagenda-core`) — o núcleo, sem UI nem i18n, tipos simples (pronto para UniFFI): modelo,
  vdir, `.ics` tolerante (`ics/`), conversão modelo↔árvore com escrita que só toca o que mudou (`convert/`),
  conflitos, lixeira, origem, recorrência (`rrule`), índice local, importar/exportar `.ics`, somente leitura
  (`read_only` no `calendar.json`, recusado no caminho de escrita) e assinatura por link (`subscribe`: o núcleo não
  usa rede; aplica o texto baixado, um arquivo por UID, e guarda o estado em `.subscription.json`)
- `crates/ffi` (`localagenda-ffi`) — ponte UniFFI do núcleo para o Android, workspace próprio (o UniFFI é MPL e só
  entra no `.so`): callback `DirCallback` (a pasta do SAF), objeto `AgendaCalendar`, horários em texto (doc no `lib.rs`)
- `android/` — app Android (Kotlin + Compose): `saf/SafDir` (pasta pelo `DocumentsContract`, escrita por temporário +
  rename), `work/` (`RefreshWorker` de 15 min, que também atualiza as assinaturas por `Subscriptions` +
  `SubscriptionNet`, só https), `alarm/` (agenda dos próximos lembretes no armazenamento protegido, receivers de boot/hora/fuso, serviço
  que toca), tela "Saúde dos lembretes", `mirror/` (cópia opt-in, num sentido só, no calendário do sistema: conta
  própria sem rede com autenticador e sync adapter, escrita como sync adapter; o diff puro mora em `logic/Mirror.kt`). Build local (SDK e emulador `agenda35` em `C:\Android`, ver `MEMORY.md` do dev-notes, máquina Windows): `cd android && ANDROID_HOME=C:/Android ./gradlew testDebugUnitTest assembleDebug`
  (`-PagendaAbis=x86_64` limita as ABIs no dia a dia). CI próprio: `android-ci.yml`; o APK assinado sai no job
  `android` do `release.yml` (secrets `KEYSTORE_*`; sem eles a release sai sem APK). `versionName` = versão da tag.
- `crates/ops` (`localagenda-ops`, camada 1) — as ferramentas (nome, descrição, esquema, `call`) e as operações em JSON
  sobre o trait `Agenda`: a sessão da CLI grava na hora; o `ai::planner` da janela só registra para o usuário aplicar
- `crates/cli` (`localagenda-cli`) — `list`/`add`/`import`/`export`/`conflicts` e `mcp` (stdio, `craft-mcp`);
  as ferramentas e os subcomandos chamam as mesmas funções de `localagenda-ops`
- Camadas registradas em `xtask/src/layers.rs` (`TABLE`); `cargo xtask layers` cobra registro e direção das deps
- `libs/` — forks vendored: `craft-libs` (com `crates/update` e `crates/ai-ui` espelhados do `local-libs`), `local-ai`
  (espelho do `Styx-Studios-Crates/local-ai`, cliente BYOK; mesmos bytes que os irmãos vendorizam),
  `egui` 6d518fc, `winit` a517b38, `winprint.rs`, `rustls-rustcrypto`
- `assets/` — `app-icon/` (the calendar icon; the Android adaptive icon redraws it as vectors), `craft-fonts/` vendored (build input `CRAFT_FONTS_DIR`),
  `ATTRIBUTION.md`
- `i18n/locales/` — catálogos TSV `context⇥fonte EN⇥tradução`, embutidos pelo `build.rs`
- `packaging/` — Windows (WiX/MSI), Linux (AppImage/deb/rpm/tar), Arch (PKGBUILD)
- `scripts/` — `nascer-app.ps1` (renomeação paramétrica do molde); `smoke-cli.sh` (fumaça do `localagenda-cli`,
  com `RUN=qemu-aarch64` roda o binário ARM64; usada no CI e na release)
- `xtask/` — `ci`, `fmt`, `assets`, `layers`, `version`, `ico`
- `scripts/check-mirror.sh` — confere as crates e os assets (`craft-fonts`) espelhados do `local-libs` contra a fonte (CI e `xtask ci`)

## Build
```
cargo build --locked          # debug
cargo test --locked           # as fontes vendored entram sempre (.cargo/config.toml), igual ao CI
cargo xtask ci                # o gate local: o mesmo que o CI (fmt, clippy, build, assets, layers,
                              # testes, cargo-deny, espelhos do local-libs)
packaging/windows/package.ps1 # MSI + portable (Windows)
packaging/linux/package.sh    # AppImage/deb/rpm/tar (Linux)
```

## Assets
- Nenhum asset de produto proprietário (Adobe e afins). Só trabalho próprio, domínio público/CC0,
  CC-BY com atribuição, OFL ou permissivo (MIT/Apache).
- Todo asset tem linha em `assets/ATTRIBUTION.md` no mesmo commit (`cargo xtask assets` valida;
  `libs/` é árvore vendored e carrega a atribuição de origem).
- Fontes fora do que o egui embute vivem no craft-fonts (vendored em `assets/craft-fonts`).

## Upstream e a pasta `C:\Dev\storytold`

Menções a `storytold/*` em código, comentários, docs e atribuições (NOTICE/ATTRIBUTION) são
referência histórica e obrigação de licença. **Nada** é lido de `C:\Dev\storytold` em build, teste
ou release: tudo vem do próprio repo (crates.io pinado pelo lock + `libs/`/`assets/craft-fonts`
vendored). Essa pasta existe somente como referência local para a skill `sync-upstream`.
