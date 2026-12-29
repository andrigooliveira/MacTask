# Como o MacTask funciona

Uma linha mede (`coleta.rs`), a outra desenha (`janela.rs` e `paginas.rs`). Minimizado, só o desempenho continua sendo medido.

- **Processos** (`processos.rs`): uma pergunta só ao Windows por atualização (`NtQuerySystemInformation`). Processo sem threads já terminou e é ignorado: ele continua na resposta enquanto alguém segura o identificador dele, inclusive nós.
- **Disco por processo:** o valor de verdade (classe 148) só sai para administradores. Sem isso a coluna se chama E/S, porque conta também a conversa entre processos.
- **Rede por processo:** contador de energia do Windows (`ProcessEnergyValues`), só dos processos que se deixam abrir.
- **Placa de vídeo:** por processo pelo PDH; o total, a memória e a temperatura pelo D3DKMT, que serve para qualquer marca.
- **Ações** (`acoes.rs`): conferem o número e a hora de nascimento do processo antes de agir. O número sozinho pode ter passado para outro.
- **Janela:** o que mexe nela (minimizar, abrir caixas) vai para a fila `Depois`, porque o Windows chama de volta no meio.
- **Segundo plano:** o X só esconde (`WM_CLOSE`); fechar de verdade é a mensagem `SAIR`. O ícone volta sozinho quando o Explorer reinicia.
- **Abrir com o Windows:** `Run` da pessoa, com `--fundo`. Liga sozinho só na primeira vez (`estreou`), e respeita quem desligou pelo Gerenciador do Windows.
- **Liberar RAM:** `EmptyWorkingSet` em todos, menos no programa da frente. Como administrador, esvazia também a lista de espera do Windows.
- **Liberar VRAM:** o Windows não deixa esvaziar a de outro programa. Nos feitos com Chromium, encerra só o processo de vídeo, que renasce; os outros só saem fechando, e nunca vêm marcados. Quem renasceu há menos de 30 minutos fica fora: o Chromium desiste da placa depois de várias quedas seguidas.
- **Instalador:** o próprio exe, quando o nome contém "instalador" (`instalador.rs` é a janela, `instalar.rs` o trabalho). Vai para a conta da pessoa, sem administrador nem serviço. `--remover` desinstala; aberto de dentro da pasta, o exe se muda para os temporários. `MACTASK_SETUP_TESTE=pasta` leva tudo para um lugar de testes, e `assets/instalador.ps1 pasta` instala e remove lá.
- **Visual dos Ajustes:** grupos, linhas de 38 e ícones do MacBar (`SettingsWindow.xaml` e `Icons.cs`); os ícones são os mesmos traços, desenhados por `Tela::colorido`.
- **VRAM por processo:** contador `GPU Process Memory`, lido só com a janela à vista.
- **Ajustes:** `%APPDATA%\MacTask\ajustes.txt`.

## Fora por enquanto

- Histórico de aplicativos, impacto na inicialização e cadeia de espera.
- Arquivo de despejo: é o que ladrões de senha fazem, e o antivírus pode acusar.
- Assumir o Ctrl+Shift+Esc: exige mudar o registro da máquina, também visado por antivírus.
- Atualização automática e idiomas, como nos outros.

## Testar

```powershell
cargo test
cargo test -- --ignored                         # abre um Edge separado, longe da tela
sh assets/fotos.sh pasta                        # páginas sem abrir janela (cargo build --profile rapido)
powershell -File assets/peso.ps1 pasta          # janela real, longe da tela, com o peso
```

`--teste` usa ajustes à parte.

## Lançar uma versão

1. Mudar `version` em `Cargo.toml`, rodar `cargo test` e `cargo build --release`.
2. Copiar `target/release/MacTask.exe` como `saida/MacTask-Instalador.exe` e rodar `assets/instalador.ps1`.
3. Release `vX.Y.Z` com esse arquivo. O nome não pode mudar: o README aponta para ele.
