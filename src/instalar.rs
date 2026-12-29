//! Como o MacTask entra e sai do computador. Tudo na conta da pessoa: nao pede administrador.
//! MACTASK_SETUP_TESTE leva tudo para uma pasta de testes e nao mexe no MacTask aberto.
use crate::comum::*;
use crate::inicio;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, Interface, PCWSTR, w};

const EXE: &str = "MacTask.exe";
const LNK: &str = "MacTask.lnk";

#[derive(Clone)]
pub struct Lugares { pub padrao: PathBuf, mesa: PathBuf, menu: PathBuf, dados: PathBuf, nome: String, pub teste: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opcoes { pub atalho: bool, pub ligar: bool }

fn conhecida(id: &GUID) -> PathBuf {
    unsafe {
        let Ok(p) = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None) else { return PathBuf::new() };
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        t.into()
    }
}
fn caminho(p: &Path) -> Vec<u16> { largo(&p.to_string_lossy()) }
fn io<T>(r: std::io::Result<T>, o_que: &str) -> Result<T, String> {
    r.map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { format!("{o_que}: o Windows não deixou. Escolha outra pasta ou feche o MacTask.") } else { format!("{o_que}: {e}") })
}
/// Um arquivo novo pode ficar preso por instantes, enquanto o antivirus o examina.
fn com_calma(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut r = f();
    for _ in 0..16 { if r.is_ok() { break; } std::thread::sleep(Duration::from_millis(250)); r = f(); }
    r
}
/// A mesma pasta ou o mesmo arquivo, escrito de qualquer jeito.
pub fn igual(a: &Path, b: &Path) -> bool { let l = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.into()).to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase(); l(a) == l(b) }

impl Lugares {
    pub fn daqui() -> Lugares {
        if let Some(b) = std::env::var_os("MACTASK_SETUP_TESTE").filter(|b| !b.is_empty()) { return Lugares::de_teste(Path::new(&b)); }
        Lugares { padrao: conhecida(&FOLDERID_LocalAppData).join(r"Programs\MacTask"), mesa: conhecida(&FOLDERID_Desktop), menu: conhecida(&FOLDERID_Programs), dados: conhecida(&FOLDERID_RoamingAppData).join("MacTask"), nome: inicio::EU.into(), teste: false }
    }
    pub fn de_teste(b: &Path) -> Lugares {
        let l = Lugares { padrao: b.join(r"local\MacTask"), mesa: b.join("mesa"), menu: b.join("menu"), dados: b.join("dados"), nome: "MacTask-teste".into(), teste: true };
        for p in [&l.mesa, &l.menu] { let _ = std::fs::create_dir_all(p); }
        l
    }
    fn chave(&self) -> String { format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", self.nome) }
    /// A pasta instalada, se o app ainda estiver la.
    pub fn instalado(&self) -> Option<PathBuf> { let p = PathBuf::from(reg_texto(HKEY_CURRENT_USER, &self.chave(), "InstallLocation")); (p.is_absolute() && p.join(EXE).exists()).then_some(p) }
    pub fn opcoes(&self) -> Opcoes {
        if self.instalado().is_none() { return Opcoes { atalho: true, ligar: true }; }
        Opcoes { atalho: self.mesa.join(LNK).exists(), ligar: inicio::abre_junto(&self.nome) }
    }
    /// Em uma pasta que ja tem outras coisas, o app ganha uma so dele.
    pub fn ajeitar(&self, p: PathBuf) -> PathBuf { if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("MacTask")) || p.join(EXE).exists() { p } else { p.join("MacTask") } }

    /// Pede para o app sair do jeito normal e espera o processo acabar.
    fn fechar_app(&self) -> Result<(), String> {
        if self.teste { return Ok(()); }
        unsafe {
            let Ok(h) = FindWindowW(w!("MacTask"), None) else { return Ok(()) };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let p = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
            let _ = PostMessageW(Some(h), crate::janela::SAIR, WPARAM(0), LPARAM(0));
            let saiu = match p { Ok(p) => { let r = WaitForSingleObject(p, 8000) == WAIT_OBJECT_0; let _ = CloseHandle(p); r } Err(_) => { std::thread::sleep(Duration::from_secs(3)); !IsWindow(Some(h)).as_bool() } };
            if saiu { Ok(()) } else { Err("O MacTask ainda está aberto. Feche pelo ícone perto do relógio, em Sair, e tente de novo.".into()) }
        }
    }

    pub fn instalar(&self, pasta: &Path, o: Opcoes, conta: &dyn Fn(f32, &str)) -> Result<(), String> {
        conta(0.05, "Fechando o MacTask…");
        self.fechar_app()?;
        conta(0.3, "Copiando o app…");
        let (eu, destino) = (io(std::env::current_exe(), "Instalador")?, pasta.join(EXE));
        io(std::fs::create_dir_all(pasta), "Pasta de instalação")?;
        if !igual(&eu, &destino) {
            // O novo chega inteiro antes de o antigo ser tocado.
            let (novo, velho) = (pasta.join("MacTask.novo"), pasta.join("MacTask.velho"));
            io(std::fs::read(&eu).and_then(|b| std::fs::write(&novo, b)), "Cópia do app")?;
            let _ = std::fs::remove_file(&velho);
            if destino.exists() && let Err(e) = com_calma(|| std::fs::rename(&destino, &velho)) { let _ = std::fs::remove_file(&novo); return io(Err(e), "Troca do app"); }
            if let Err(e) = com_calma(|| std::fs::rename(&novo, &destino)) { let _ = std::fs::rename(&velho, &destino); let _ = std::fs::remove_file(&novo); return io(Err(e), "Troca do app"); }
            let _ = std::fs::remove_file(&velho);
        }
        conta(0.7, "Criando os atalhos…");
        criar_atalho(&destino, &self.menu.join(LNK))?;
        let mesa = self.mesa.join(LNK);
        if o.atalho { criar_atalho(&destino, &mesa)?; } else if self.leva_a(&mesa, pasta) { let _ = std::fs::remove_file(&mesa); }
        inicio::abrir_junto_de(&destino, &self.nome, o.ligar)?;
        // A escolha feita aqui vale: o app nao se liga sozinho na primeira vez.
        let ajustes = self.dados.join("ajustes.txt");
        let mut a = Ajustes::ler(&std::fs::read_to_string(&ajustes).unwrap_or_default());
        a.estreou = true;
        io(std::fs::create_dir_all(&self.dados).and_then(|_| std::fs::write(&ajustes, a.texto())), "Ajustes")?;
        conta(0.9, "Registrando no Windows…");
        self.registrar(pasta, &destino)
    }

    /// Faz o MacTask aparecer em Aplicativos instalados.
    fn registrar(&self, pasta: &Path, app: &Path) -> Result<(), String> {
        let tamanho = (std::fs::metadata(app).map_or(0, |d| d.len()) / 1024) as u32;
        let c = largo(&self.chave());
        let por = |n: PCWSTR, tipo: REG_VALUE_TYPE, d: &[u8]| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), n, tipo.0, Some(d.as_ptr() as *const _), d.len() as u32).ok().map_err(|e| format!("Registro: {}", e.message())) };
        let letras = |t: &str| largo(t).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        for (n, t) in [(w!("DisplayName"), "MacTask".to_string()), (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into()), (w!("Publisher"), "Andrigo Oliveira".into()), (w!("DisplayIcon"), app.display().to_string()), (w!("InstallLocation"), pasta.display().to_string()), (w!("UninstallString"), format!("\"{}\" --remover", app.display()))] { por(n, REG_SZ, &letras(&t))?; }
        for (n, v) in [(w!("EstimatedSize"), tamanho), (w!("NoModify"), 1), (w!("NoRepair"), 1)] { por(n, REG_DWORD, &v.to_le_bytes())?; }
        Ok(())
    }
    /// O atalho e desta instalacao, e nao de outra coisa com o mesmo nome.
    fn leva_a(&self, lnk: &Path, pasta: &Path) -> bool { inicio::atalho(&lnk.to_string_lossy()).is_some_and(|a| Path::new(&a).parent().is_some_and(|p| igual(p, pasta))) }

    /// Apaga so o que o instalador pos. Devolve o que ficou para a pessoa apagar, se ficou.
    pub fn remover(&self, pasta: &Path, apagar: bool, conta: &dyn Fn(f32, &str)) -> Result<Option<PathBuf>, String> {
        conta(0.05, "Fechando o MacTask…");
        self.fechar_app()?;
        conta(0.4, "Apagando o app…");
        let (app, mut sobra) = (pasta.join(EXE), None);
        let eu = std::env::current_exe().unwrap_or_default();
        if igual(&eu, &app) {
            // Aberto, ele nao se apaga, mas muda de lugar: vai para os temporarios. Em outro disco, nem isso.
            let fora = std::env::temp_dir().join(format!("MacTask-removido-{}.exe", std::process::id()));
            if std::fs::rename(&app, &fora).is_err() { sobra = Some(app.clone()); }
        } else if app.exists() { io(com_calma(|| std::fs::remove_file(&app)), "O app não saiu")?; }
        for f in ["MacTask.novo", "MacTask.velho"] { let _ = std::fs::remove_file(pasta.join(f)); }
        conta(0.7, "Tirando os atalhos…");
        for l in [self.menu.join(LNK), self.mesa.join(LNK)] { if self.leva_a(&l, pasta) { let _ = std::fs::remove_file(l); } }
        inicio::esquecer(&self.nome, pasta);
        unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(largo(&self.chave()).as_ptr())); }
        if apagar { let _ = std::fs::remove_file(self.dados.join("ajustes.txt")); let _ = std::fs::remove_dir(&self.dados); }
        let _ = std::fs::remove_dir(pasta); // so sai vazia
        Ok(sobra)
    }
    pub fn abrir_app(&self, pasta: &Path) { if !self.teste { unsafe { ShellExecuteW(None, None, PCWSTR(caminho(&pasta.join(EXE)).as_ptr()), None, PCWSTR(caminho(pasta).as_ptr()), SW_SHOWNORMAL); } } }
}

fn criar_atalho(app: &Path, onde: &Path) -> Result<(), String> {
    let r: windows::core::Result<()> = unsafe {
        (|| {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(PCWSTR(caminho(app).as_ptr()))?;
            l.SetDescription(w!("Gerenciador de tarefas"))?;
            l.cast::<IPersistFile>()?.Save(PCWSTR(caminho(onde).as_ptr()), true)
        })()
    };
    r.map_err(|e| format!("Atalho: {}", e.message()))
}

/// A janela do Windows para escolher pasta.
pub fn escolher_pasta(dono: HWND) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(dono)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        t.map(PathBuf::from)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn instala_atualiza_e_remove() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let base = std::env::temp_dir().join(format!("mactask-instalar-{}", std::process::id()));
        let l = Lugares::de_teste(&base);
        let passos = std::cell::RefCell::new(vec![]);
        let conta = |f: f32, _: &str| passos.borrow_mut().push(f);
        let pasta = l.ajeitar(base.join("Programas"));
        assert!(pasta.ends_with(r"Programas\MacTask") && l.ajeitar(pasta.clone()) == pasta && l.instalado().is_none());
        l.instalar(&pasta, Opcoes { atalho: true, ligar: true }, &conta).unwrap();
        assert_eq!(l.instalado(), Some(pasta.clone()));
        assert_eq!(l.opcoes(), Opcoes { atalho: true, ligar: true });
        assert!(l.menu.join(LNK).exists() && l.leva_a(&l.mesa.join(LNK), &pasta));
        assert!(passos.borrow().is_sorted() && passos.borrow().iter().all(|p| *p < 1.0));
        assert!(igual(Path::new(&pasta.to_string_lossy().replace('\\', "/")), &pasta) && !igual(&base, &pasta));
        // Por cima, com outras escolhas e sem perder os ajustes da pessoa.
        std::fs::write(l.dados.join("ajustes.txt"), "ritmo=4000\nestreou=0\n").unwrap();
        std::fs::write(pasta.join(EXE), "versao velha").unwrap();
        std::fs::write(pasta.join("meu.txt"), "da pessoa").unwrap();
        l.instalar(&pasta, Opcoes { atalho: false, ligar: false }, &conta).unwrap();
        assert_eq!(l.opcoes(), Opcoes { atalho: false, ligar: false });
        let a = Ajustes::ler(&std::fs::read_to_string(l.dados.join("ajustes.txt")).unwrap());
        assert!(a.ritmo == 4000 && a.estreou);
        assert_eq!(std::fs::metadata(pasta.join(EXE)).unwrap().len(), std::fs::metadata(std::env::current_exe().unwrap()).unwrap().len());
        assert!(!pasta.join("MacTask.velho").exists() && !pasta.join("MacTask.novo").exists());
        // Sai tudo o que entrou, menos o que e da pessoa.
        l.instalar(&pasta, Opcoes { atalho: true, ligar: true }, &conta).unwrap();
        assert_eq!(l.remover(&pasta, false, &conta), Ok(None));
        assert!(l.instalado().is_none() && !inicio::abre_junto(&l.nome) && !l.menu.join(LNK).exists() && !l.mesa.join(LNK).exists());
        assert!(!pasta.join(EXE).exists() && pasta.join("meu.txt").exists() && l.dados.join("ajustes.txt").exists());
        l.remover(&pasta, true, &conta).unwrap();
        assert!(!l.dados.exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
