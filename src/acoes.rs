//! O que se faz com um processo, um item da inicializacao ou uma sessao.
use crate::comum::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, PCWSTR, w};

pub const SEM_ACESSO: &str = "O Windows não deixou: abra o MacTask como administrador.";
pub fn explicar(e: Error) -> String { if e.code() == E_ACCESSDENIED || e.code() == ERROR_ACCESS_DENIED.to_hresult() { SEM_ACESSO.into() } else { e.message().trim().to_string() } }

struct H(HANDLE);
impl Drop for H { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
/// Abre so se ainda for o mesmo processo: o numero pode ter passado para outro desde a ultima leitura.
fn abrir((pid, criado): (u32, i64), direitos: PROCESS_ACCESS_RIGHTS) -> Result<H, String> {
    unsafe {
        let h = H(OpenProcess(direitos | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(|e| if e.code() == ERROR_INVALID_PARAMETER.to_hresult() { "Este processo já terminou.".into() } else { explicar(e) })?);
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        GetProcessTimes(h.0, a, b, c, d).map_err(explicar)?;
        if ((t[0].dwHighDateTime as i64) << 32 | t[0].dwLowDateTime as i64) != criado { return Err("Este processo já terminou.".into()); }
        Ok(h)
    }
}

pub fn critico(p: (u32, i64)) -> bool { let mut c = BOOL(0); abrir(p, PROCESS_ACCESS_RIGHTS(0)).is_ok_and(|h| unsafe { IsProcessCritical(h.0, &mut c) }.is_ok() && c.as_bool()) }

/// Encerra todos e conta o primeiro problema. Quem ja saiu sozinho nao e problema.
pub fn encerrar(ps: &[(u32, i64)]) -> Result<(), String> {
    let mut erro = None;
    for p in ps {
        match abrir(*p, PROCESS_TERMINATE) {
            Ok(h) => if let Err(e) = unsafe { TerminateProcess(h.0, 1) } {
                let mut c = 0;
                let saiu = unsafe { GetExitCodeProcess(h.0, &mut c) }.is_ok() && c != 259;
                if !saiu { erro.get_or_insert(explicar(e)); }
            },
            Err(e) if e.starts_with("Este processo") && ps.len() > 1 => {}
            Err(e) => { erro.get_or_insert(e); }
        }
    }
    erro.map_or(Ok(()), Err)
}

fn em_uso() -> u64 { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { let _ = GlobalMemoryStatusEx(&mut m); } m.ullTotalPhys - m.ullAvailPhys }
fn soltar(p: (u32, i64)) -> bool { abrir(p, PROCESS_SET_QUOTA).is_ok_and(|h| unsafe { EmptyWorkingSet(h.0) }.is_ok()) }
/// Pede a cada processo a memoria que ele nao esta usando agora. O que fizer falta volta sozinho.
/// Como administrador, joga fora tambem o que o Windows guarda por via das duvidas.
pub fn liberar_ram(ps: &[(u32, i64)], admin: bool) -> String {
    let antes = em_uso();
    let n = ps.iter().filter(|p| soltar(**p)).count();
    if admin { for ordem in [3u32, 4] { unsafe { crate::processos::NtSetSystemInformation(80, &ordem, 4); } } }
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let depois = em_uso();
    if n == 0 { return SEM_ACESSO.into(); }
    if depois + (20 << 20) >= antes { return "A RAM já estava enxuta: não havia o que liberar.".into(); }
    format!("{} de RAM liberados: de {} para {} em uso.", tamanho(antes - depois), tamanho(antes), tamanho(depois))
}
/// O processo da janela que a pessoa estava usando antes de vir para ca.
pub fn da_frente() -> u32 {
    let eu = std::process::id();
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.is_invalid() {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let mut oculta = 0u32;
            let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
            // As sempre visiveis (barras, relogios) ficam na frente de tudo sem estarem em uso.
            let solta = GetWindowLongW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) == 0;
            if pid != eu && solta && oculta == 0 && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && GetWindowTextLengthW(h) > 0 { return pid; }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    0
}

/// Um programa que ocupa memoria de video, e o que se faz para ela voltar.
#[derive(Clone, PartialEq, Debug)]
pub struct Ocupante { pub nome: String, pub bytes: u64, pub alvos: Vec<(u32, i64)>, pub renasce: bool, pub marcado: bool }
const DEMAIS: i64 = 30 * 60 * 10_000_000;
fn agora() -> i64 { let t = unsafe { GetSystemTimeAsFileTime() }; (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64 }
/// De "vram" por processo para a lista que a pessoa ve. O Windows, o MacTask e quem usa quase nada ficam de fora.
pub fn ocupantes(ps: &[crate::processos::Proc], vram: &std::collections::HashMap<u32, u64>, so_video: impl Fn(u32) -> bool, agora: i64) -> Vec<Ocupante> {
    use crate::processos::Tipo;
    let mut v: Vec<Ocupante> = vec![];
    for r in ps.iter().filter(|p| p.pid == p.grupo && p.tipo != Tipo::Windows && p.pid != std::process::id()) {
        let familia: Vec<_> = ps.iter().filter(|p| p.grupo == r.pid).collect();
        let bytes = familia.iter().filter_map(|p| vram.get(&p.pid)).sum::<u64>();
        if bytes < 30 << 20 { continue; }
        if let Some(g) = familia.iter().find(|p| vram.contains_key(&p.pid) && so_video(p.pid)) {
            // Navegador que perde o video varias vezes seguidas desiste da placa. Se acabou de renascer, deixa quieto.
            if g.criado - r.criado > 60 * 10_000_000 && agora - g.criado < DEMAIS { continue; }
            v.push(Ocupante { nome: r.descricao.clone(), bytes: vram[&g.pid], alvos: vec![(g.pid, g.criado)], renasce: true, marcado: true });
        } else {
            let mut alvos: Vec<_> = familia.iter().map(|p| (p.pid, p.criado)).collect();
            alvos.sort_by_key(|p| p.0 == r.pid);
            v.push(Ocupante { nome: r.descricao.clone(), bytes, alvos, renasce: false, marcado: false });
        }
    }
    v.sort_by_key(|o| std::cmp::Reverse(o.bytes));
    v.truncate(8);
    v
}
pub fn quem_ocupa_vram(ps: &[crate::processos::Proc]) -> Vec<Ocupante> { ocupantes(ps, &crate::desempenho::vram_por_processo(), crate::processos::so_de_video, agora()) }
pub fn liberar_vram(alvos: &[(u32, i64)]) -> String {
    let soma = || crate::desempenho::vram_por_processo().values().sum::<u64>();
    let antes = soma();
    if let Err(e) = encerrar(alvos) { return e; }
    // O video que renasce ja volta ocupando um pouco: conta so depois disso.
    std::thread::sleep(std::time::Duration::from_secs(3));
    let depois = soma();
    if depois + (5 << 20) >= antes { "Os programas já voltaram a usar a mesma VRAM.".into() } else { format!("{} de VRAM liberados: de {} para {} em uso.", tamanho(antes - depois), tamanho(antes), tamanho(depois)) }
}

pub const PRIORIDADES: [(&str, u32); 6] = [("Tempo real", 0x100), ("Alta", 0x80), ("Acima do normal", 0x8000), ("Normal", 0x20), ("Abaixo do normal", 0x4000), ("Baixa", 0x40)];
pub fn prioridade(p: (u32, i64)) -> u32 { abrir(p, PROCESS_ACCESS_RIGHTS(0)).map_or(0, |h| unsafe { GetPriorityClass(h.0) }) }
pub fn mudar_prioridade(p: (u32, i64), v: u32) -> Result<(), String> {
    let h = abrir(p, PROCESS_SET_INFORMATION)?;
    unsafe { SetPriorityClass(h.0, PROCESS_CREATION_FLAGS(v)).map_err(explicar)?; }
    // Sem o direito de tempo real, o Windows aceita calado e aplica "Alta".
    if unsafe { GetPriorityClass(h.0) } != v { return Err("O Windows aplicou uma prioridade menor: esta precisa de administrador.".into()); }
    Ok(())
}
/// (do processo, do sistema), um bit por nucleo.
pub fn afinidade(p: (u32, i64)) -> Result<(usize, usize), String> { let h = abrir(p, PROCESS_ACCESS_RIGHTS(0))?; let (mut a, mut s) = (0, 0); unsafe { GetProcessAffinityMask(h.0, &mut a, &mut s).map_err(explicar)?; } Ok((a, s)) }
pub fn mudar_afinidade(p: (u32, i64), m: usize) -> Result<(), String> { let h = abrir(p, PROCESS_SET_INFORMATION)?; unsafe { SetProcessAffinityMask(h.0, m).map_err(explicar) } }

/// Modo de eficiencia: nucleos economicos e a prioridade mais baixa, como o do Windows.
pub fn eficiencia(ps: &[(u32, i64)], ligar: bool) -> Result<(), String> {
    let mut erro = None;
    for p in ps {
        let r = abrir(*p, PROCESS_SET_INFORMATION).and_then(|h| unsafe {
            let s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: if ligar { 1 } else { 0 }, StateMask: if ligar { 1 } else { 0 } };
            SetProcessInformation(h.0, ProcessPowerThrottling, &s as *const _ as *const _, size_of_val(&s) as u32).map_err(explicar)?;
            SetPriorityClass(h.0, if ligar { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).map_err(explicar)
        });
        if let Err(e) = r { erro.get_or_insert(e); }
    }
    erro.map_or(Ok(()), Err)
}

pub fn abrir_local(caminho: &str) {
    unsafe {
        let mut id = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(largo(caminho).as_ptr()), None, &mut id, 0, None).is_ok() { let _ = SHOpenFolderAndSelectItems(id, None, 0); windows::Win32::System::Com::CoTaskMemFree(Some(id as *const _)); }
    }
}
pub fn propriedades(dono: HWND, caminho: &str) { unsafe { let _ = SHObjectProperties(Some(dono), SHOP_FILEPATH, PCWSTR(largo(caminho).as_ptr()), None); } }
pub fn executar(o_que: &str, args: &str, admin: bool) -> bool {
    unsafe { ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, PCWSTR(largo(o_que).as_ptr()), PCWSTR(largo(args).as_ptr()), None, SW_SHOWNORMAL).0 as usize > 32 }
}
pub fn pesquisar(t: &str) {
    let q: String = t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    executar(&format!("https://www.google.com/search?q={q}"), "", false);
}

#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" { #[link_ordinal(61)] fn RunFileDlg(dono: HWND, icone: HICON, pasta: PCWSTR, titulo: PCWSTR, texto: PCWSTR, opcoes: u32); }
/// A mesma caixa "Executar" do Windows.
pub fn nova_tarefa(dono: HWND) { unsafe { RunFileDlg(dono, HICON::default(), PCWSTR::null(), w!("Executar nova tarefa"), w!("Digite o nome de um programa, pasta, documento ou site, e o Windows vai abri-lo."), 0); } }

pub fn copiar(dono: HWND, t: &str) {
    unsafe {
        if OpenClipboard(Some(dono)).is_err() { return; }
        let _ = EmptyClipboard();
        let l = largo(t);
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, l.len() * 2) {
            let p = GlobalLock(g) as *mut u16;
            if !p.is_null() { std::ptr::copy_nonoverlapping(l.as_ptr(), p, l.len()); let _ = GlobalUnlock(g); if SetClipboardData(13, Some(HANDLE(g.0))).is_err() { let _ = GlobalFree(Some(g)); } }
        }
        let _ = CloseClipboard();
    }
}
pub fn colar(dono: HWND) -> String {
    unsafe {
        if OpenClipboard(Some(dono)).is_err() { return String::new(); }
        let r = GetClipboardData(13).ok().map(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; let n = GlobalSize(g) / 2; let t = if p.is_null() { String::new() } else { de_largo(std::slice::from_raw_parts(p, n)) }; let _ = GlobalUnlock(g); t });
        let _ = CloseClipboard();
        r.unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect()
    }
}

#[derive(Clone, PartialEq)]
pub struct Sessao { pub id: u32, pub nome: String, pub ativa: bool }
pub fn sessoes() -> Vec<Sessao> {
    let mut v = vec![];
    unsafe {
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        if WTSEnumerateSessionsW(None, 0, 1, &mut p, &mut n).is_err() { return v; }
        for s in std::slice::from_raw_parts(p, n as usize) {
            let (mut t, mut k) = (windows::core::PWSTR::null(), 0);
            if WTSQuerySessionInformationW(None, s.SessionId, WTSUserName, &mut t, &mut k).is_err() { continue; }
            let nome = t.to_string().unwrap_or_default();
            WTSFreeMemory(t.0 as *mut _);
            if !nome.is_empty() { v.push(Sessao { id: s.SessionId, nome, ativa: s.State == WTSActive }); }
        }
        WTSFreeMemory(p as *mut _);
    }
    v
}
pub fn desconectar(id: u32) -> Result<(), String> { unsafe { WTSDisconnectSession(None, id, false).map_err(explicar) } }
pub fn sair(id: u32) -> Result<(), String> { unsafe { WTSLogoffSession(None, id, false).map_err(explicar) } }

#[cfg(test)]
mod testes {
    use super::*;
    fn nascimento(pid: u32) -> i64 { unsafe { let h = H(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).unwrap()); let mut t = [FILETIME::default(); 4]; let [a, b, c, d] = &mut t; GetProcessTimes(h.0, a, b, c, d).unwrap(); (t[0].dwHighDateTime as i64) << 32 | t[0].dwLowDateTime as i64 } }
    #[test] fn mexe_so_no_processo_certo() {
        let mut f = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let p = (f.id(), nascimento(f.id()));
        assert!(encerrar(&[(p.0, p.1 + 1)]).is_err(), "outro processo com o mesmo numero nao pode ser encerrado");
        assert!(f.try_wait().unwrap().is_none());
        mudar_prioridade(p, 0x4000).unwrap(); assert_eq!(prioridade(p), 0x4000);
        eficiencia(&[p], true).unwrap(); assert_eq!(prioridade(p), 0x40);
        assert!(abrir(p, PROCESS_ACCESS_RIGHTS(0)).is_ok_and(|h| crate::processos::eficiente(h.0)));
        eficiencia(&[p], false).unwrap(); assert_eq!(prioridade(p), 0x20);
        let (_, s) = afinidade(p).unwrap(); mudar_afinidade(p, 1).unwrap(); assert_eq!(afinidade(p).unwrap(), (1, s));
        let usa = || unsafe { let h = abrir(p, PROCESS_ACCESS_RIGHTS(0)).unwrap(); let mut m = windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS::default(); windows::Win32::System::ProcessStatus::GetProcessMemoryInfo(h.0, &mut m, size_of_val(&m) as u32).unwrap(); m.WorkingSetSize };
        let antes = usa(); assert!(soltar(p)); assert!(usa() < antes / 2, "a memoria parada volta para o Windows");
        assert!(f.try_wait().unwrap().is_none(), "e o processo segue vivo");
        assert!(!critico(p));
        encerrar(&[p]).unwrap(); assert_eq!(f.wait().unwrap().code(), Some(1));
    }
    #[test] fn escolhe_o_que_libera_vram() {
        use crate::processos::{Proc, Tipo};
        let min = 60 * 10_000_000i64;
        let p = |pid: u32, grupo: u32, criado: i64, tipo| Proc { pid, pai: 0, criado, sessao: 1, nome: "x.exe".into(), caminho: "".into(), descricao: format!("p{pid}"), usuario: "".into(), arq: "", icone: None, cpu: 0.0, mem: 0, disco: 0.0, rede: 0.0, gpu: 0.0, vram: 0, threads: 1, handles: 0, tempo: 0, suspenso: false, eficiente: false, travado: false, janela: None, grupo, tipo };
        let ps = [p(10, 10, 0, Tipo::App), p(11, 10, 1, Tipo::App), p(12, 10, 2, Tipo::App), p(20, 20, 0, Tipo::App), p(30, 30, 0, Tipo::Windows), p(40, 40, 0, Tipo::Fundo), p(41, 40, 100 * min, Tipo::Fundo), p(50, 50, 0, Tipo::App)];
        let mega = 1u64 << 20;
        let vram = [(11, 500 * mega), (20, 900 * mega), (30, 900 * mega), (41, 300 * mega), (50, 2 * mega)].into();
        let v = ocupantes(&ps, &vram, |p| p == 11 || p == 41, 110 * min);
        assert_eq!(v.len(), 2, "sem o Windows, sem quem renasceu ha pouco e sem quem quase nao usa: {v:?}");
        assert!(v[0].nome == "p20" && !v[0].renasce && !v[0].marcado, "fechar um programa nunca vem marcado");
        assert!(v[1].alvos == [(11, 1)] && v[1].renasce && v[1].marcado, "do navegador, so o processo de video");
        assert_eq!(ocupantes(&ps, &vram, |p| p == 11 || p == 41, 140 * min).len(), 3);
    }
    /// Com um Edge separado, de perfil proprio e longe da tela: cargo test -- --ignored
    #[test] #[ignore] fn navegador_reabre_o_video() {
        let perfil = std::env::temp_dir().join(format!("mactask-edge-{}", std::process::id()));
        let mut e = std::process::Command::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe").arg(format!("--user-data-dir={}", perfil.display())).args(["--no-first-run", "--window-position=-20000,-20000", "--window-size=900,600", "about:blank"]).spawn().unwrap();
        let espera = |s| std::thread::sleep(std::time::Duration::from_secs(s));
        espera(6);
        let mut l = crate::processos::Leitor::novo(false);
        let mut video = || { l.medir(&Default::default()); l.lista.iter().filter(|p| p.grupo == e.id() && crate::processos::so_de_video(p.pid)).map(|p| (p.pid, p.criado)).collect::<Vec<_>>() };
        let antes = video();
        let r = (antes.len() == 1).then(|| liberar_vram(&antes));
        espera(2);
        let depois = video();
        let vivo = e.try_wait().unwrap().is_none();
        l.medir(&Default::default());
        println!("{r:?} {antes:?} {depois:?}");
        for o in quem_ocupa_vram(&l.lista) { println!("{} {} renasce {}", o.nome, tamanho(o.bytes), o.renasce); }
        let todos: Vec<_> = l.lista.iter().filter(|p| p.grupo == e.id()).map(|p| (p.pid, p.criado)).collect();
        let _ = encerrar(&todos);
        let _ = e.wait();
        espera(1);
        let _ = std::fs::remove_dir_all(perfil);
        assert!(vivo && antes.len() == 1 && depois.len() == 1 && antes != depois);
    }
}
