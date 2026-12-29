<p align="center"><img src="assets/logo.svg" width="112" alt="Logo do MacTask"></p>

# MacTask

Gerenciador de tarefas para Windows, leve e com o visual do [MacBar](https://github.com/andrigooliveira/MacBar). Um único `.exe` de 0,6 MB, em Rust, sem conta e sem internet.

**[⬇ Baixar o instalador](https://github.com/andrigooliveira/MacTask/releases/latest/download/MacTask-Instalador.exe)**

![Página Desempenho, com o gráfico do processador e a lista de memória, discos, rede e placa de vídeo](assets/janela.png)

## O que faz

- **Processos:** aplicativos, segundo plano e Windows, com CPU, memória, rede, placa de vídeo e VRAM de cada um. Encerrar, reiniciar o Explorer e modo de eficiência.
- **Desempenho:** processador (total ou por núcleo), memória, discos, rede e placa de vídeo, com o último minuto.
- **Inicialização:** liga e desliga o que abre com o Windows.
- **Usuários, Detalhes e Serviços:** sessões, prioridade, afinidade, árvore de processos, iniciar e parar serviços.
- **Liberar RAM e VRAM:** em Desempenho ou no botão direito do ícone.
- **Segundo plano:** o X esconde a janela perto do relógio. Para fechar de vez, botão direito no ícone e **Sair**.

Atalhos: digitar já busca, `Delete` encerra, `Ctrl+1` a `Ctrl+7` trocam de página, `Ctrl+N` abre uma tarefa e `F5` atualiza.

No MacBar, ele pode abrir no lugar do Gerenciador de Tarefas: ligue em **Ajustes > Geral**.

![Ajustes do MacTask](assets/ajustes.png)

## Instalar

Baixe o [MacTask-Instalador.exe](https://github.com/andrigooliveira/MacTask/releases/latest/download/MacTask-Instalador.exe) e abra. Ele instala só na sua conta, sem pedir administrador. Não tem assinatura digital, então o Windows pode avisar que o editor é desconhecido.

Para atualizar, baixe o instalador novo e abra: o MacTask não se atualiza sozinho. Para remover, use **Aplicativos instalados** no Windows.

## Bom saber

- **Sem administrador**, a coluna Disco vira E/S, porque o Windows só informa o disco exato por processo a administradores. Processos do sistema também ficam só para ver.
- **Liberar RAM** pede de volta a memória parada dos programas. Eles podem demorar um instante quando você voltar a eles.
- **Liberar VRAM** reinicia só o vídeo dos navegadores e parecidos. Os outros programas precisam ser fechados, e por isso nunca vêm marcados.
- **Ainda não tem** histórico de aplicativos, impacto na inicialização nem outros idiomas: só português.

## Compilar

Com o [Rust](https://rustup.rs) e o SDK do Windows:

```powershell
cargo build --release
```

O instalador é o mesmo executável, com o nome `MacTask-Instalador.exe`. Como funciona e como testar: [notas/arquitetura.md](notas/arquitetura.md).

## Licença

[MIT](LICENSE).
