#![windows_subsystem = "windows"]
//! MacTask: gerenciador de tarefas leve. Uma linha mede (coleta), a outra desenha (janela e paginas).
mod acoes; mod coleta; mod comum; mod desempenho; mod icones; mod inicio; mod instalador; mod instalar; mod janela; mod paginas; mod processos; mod servicos; mod tela;

fn main() {
    // Nenhuma biblioteca e procurada na pasta de onde o app foi aberto.
    unsafe { let _ = windows::Win32::System::LibraryLoader::SetDllDirectoryW(windows::core::w!("")); }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    let _ = match a[..] {
        // Reaberto como administrador: assume o lugar da janela que pediu.
        ["--trocar", p] => janela::abrir(false, false, p.parse().ok(), true, false),
        ["--remover"] => instalador::abrir(true),
        ["--foto-instalador", arquivo, tema, qual] => instalador::foto(arquivo, tema == "claro", qual),
        // Baixado como MacTask-Instalador.exe, ele se apresenta como instalador.
        [] if std::env::current_exe().is_ok_and(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("instalador"))) => instalador::abrir(false),
        // Junto com o Windows: direto para perto do relogio.
        ["--fundo"] => janela::abrir(false, false, None, false, true),
        ["--teste", "fundo"] => janela::abrir(true, true, None, false, true),
        // Ajustes a parte. "fora" abre longe da tela, para medir o peso.
        ["--teste"] => janela::abrir(true, false, None, false, false),
        ["--teste", "fora"] => janela::abrir(true, true, None, false, false),
        ["--teste", ..] => Ok(()),
        ["--foto", pasta, tema, ref paginas @ ..] => janela::foto(pasta, tema == "claro", paginas),
        _ => janela::abrir(false, false, None, false, false),
    };
}
