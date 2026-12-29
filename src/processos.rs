//! Todos os processos de uma vez, com uma unica pergunta ao Windows por atualizacao.
use crate::comum::*;
use crate::icones::{self, Arquivo, Icone};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, PWSTR, w};

#[link(name = "ntdll")]
unsafe extern "system" {
    pub fn NtSetSystemInformation(classe: u32, b: *const u32, n: u32) -> i32;
    pub fn NtQuerySystemInformation(classe: u32, b: *mut u8, n: u32, usado: *mut u32) -> i32;
    fn NtQueryInformationProcess(h: HANDLE, classe: u32, b: *mut u8, n: u32, usado: *mut u32) -> i32;
}
/// O buffer pode ter campos fora do alinhamento e nunca e lido alem do fim.
fn ler<T: Copy>(b: &[u8], o: usize) -> T { assert!(o + size_of::<T>() <= b.len()); unsafe { (b.as_ptr().add(o) as *const T).read_unaligned() } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { App, Fundo, Windows }

#[derive(Clone)]
pub struct Proc {
    pub pid: u32, pub pai: u32, pub criado: i64, pub sessao: u32, pub nome: Arc<str>, pub caminho: Arc<str>, pub descricao: String, pub usuario: Arc<str>, pub arq: &'static str, pub icone: Option<Arc<Icone>>,
    pub cpu: f32, pub mem: u64, pub disco: f64, pub rede: f64, pub gpu: f32, pub vram: u64, pub threads: u32, pub handles: u32, pub tempo: i64,
    pub suspenso: bool, pub eficiente: bool, pub travado: bool, pub janela: Option<isize>, pub grupo: u32, pub tipo: Tipo,
}

struct Guardado { h: Option<HANDLE>, nome: Arc<str>, caminho: Arc<str>, usuario: Arc<str>, arq: &'static str, aumid: Option<String>, tempo: i64, es: u64, rede: u64, visto: u64 }
impl Drop for Guardado { fn drop(&mut self) { if let Some(h) = self.h { unsafe { let _ = CloseHandle(h); } } } }

pub struct Totais { pub processos: u32, pub threads: u32, pub handles: u32, pub comprimida: u64 }

pub struct Leitor { b: Vec<u8>, elevado: bool, guardados: HashMap<(u32, i64), Guardado>, arquivos: HashMap<Arc<str>, Arquivo>, lojas: HashMap<String, Arquivo>, volta: u64, antes: Instant, discos: Vec<(String, String)>, windows: String, nucleos: f64, servicos: HashMap<u32, Vec<String>>, pub lista: Vec<Proc> }

impl Leitor {
    pub fn novo(elevado: bool) -> Leitor {
        let mut discos = vec![];
        for l in b'A'..=b'Z' {
            let d = format!("{}:", l as char);
            let mut b = [0u16; 512];
            if unsafe { QueryDosDeviceW(PCWSTR(largo(&d).as_ptr()), Some(&mut b)) } > 0 { discos.push((de_largo(&b) + "\\", d + "\\")); }
        }
        let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase() + "\\";
        let nucleos = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1) as f64;
        Leitor { b: vec![0; 1 << 20], elevado, guardados: HashMap::new(), arquivos: HashMap::new(), lojas: HashMap::new(), volta: 0, antes: Instant::now(), discos, windows, nucleos, servicos: HashMap::new(), lista: vec![] }
    }

    /// Classe 148 traz o disco de verdade por processo, mas so para administradores.
    fn perguntar(&mut self) -> Option<(usize, bool)> {
        for classe in if self.elevado { &[148u32, 5][..] } else { &[5][..] } {
            for _ in 0..6 {
                let mut n = 0;
                let s = unsafe { NtQuerySystemInformation(*classe, self.b.as_mut_ptr(), self.b.len() as u32, &mut n) };
                if s == 0 { return Some(((n as usize).min(self.b.len()), *classe == 148)); }
                if s as u32 != 0xC0000004 { break; }
                let novo = (n as usize).max(self.b.len()) + (256 << 10);
                self.b = vec![0; novo];
            }
        }
        None
    }

    /// Da para saber o caminho de qualquer processo, mesmo os que nao se deixam abrir.
    fn caminho(&self, pid: u32) -> String {
        #[repr(C)] struct Pedido { pid: usize, len: u16, max: u16, p: *mut u16 }
        let mut t = vec![0u16; 1024];
        let mut q = Pedido { pid: pid as usize, len: 0, max: 2046, p: t.as_mut_ptr() };
        if unsafe { NtQuerySystemInformation(88, &mut q as *mut _ as *mut u8, size_of::<Pedido>() as u32, &mut 0) } != 0 { return String::new(); }
        let c = String::from_utf16_lossy(&t[..(q.len as usize / 2).min(1024)]);
        for (nt, dos) in &self.discos { if let Some(r) = c.strip_prefix(nt.as_str()) { return format!("{dos}{r}"); } }
        c
    }

    fn conhecer(&self, pid: u32, nome: String) -> Guardado {
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().filter(|_| pid > 4);
        let caminho = if pid > 4 { self.caminho(pid) } else { String::new() };
        let aumid = h.and_then(|h| unsafe { let mut b = [0u16; 256]; let mut n = 256; (GetApplicationUserModelId(h, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS).then(|| de_largo(&b)) });
        // Peca do Windows rodando em nome de um app da loja fica com o nome dela.
        let aumid = aumid.filter(|_| !caminho.to_lowercase().starts_with(&format!("{}system32", self.windows)));
        Guardado { h, nome: nome.into(), caminho: caminho.into(), usuario: h.map(usuario).unwrap_or_default().into(), arq: h.map(arquitetura).unwrap_or(""), aumid, tempo: 0, es: 0, rede: 0, visto: 0 }
    }

    pub fn medir(&mut self, gpu: &HashMap<u32, f32>) -> Totais {
        let mut tot = Totais { processos: 0, threads: 0, handles: 0, comprimida: 0 };
        let Some((n, completo)) = self.perguntar() else { return tot };
        let b = std::mem::take(&mut self.b);
        let passou = self.antes.elapsed().as_secs_f64().max(0.001);
        self.antes = Instant::now();
        self.volta += 1;
        let janelas = janelas();
        let mut lista = Vec::with_capacity(self.lista.len() + 16);
        let mut servicos_velhos = self.volta == 1;
        let mut p = &b[..n];
        loop {
            let (prox, threads): (u32, u32) = (ler(p, 0), ler(p, 4));
            let (pid, pai) = (ler::<u64>(p, 80) as u32, ler::<u64>(p, 88) as u32);
            // Sem threads, ja terminou: so aparece porque alguem, talvez nos, ainda segura o identificador dele.
            if threads == 0 && pid != 0 { if prox == 0 { break; } p = &p[prox as usize..]; continue; }
            let criado: i64 = ler(p, 32);
            let tempo = ler::<i64>(p, 40) + ler::<i64>(p, 48);
            let passo = if completo { 136 } else { 80 };
            let fim = 256 + threads as usize * passo;
            let es = if completo && fim + 16 <= p.len() { ler::<u64>(p, fim) + ler::<u64>(p, fim + 8) } else { ler::<u64>(p, 232) + ler::<u64>(p, 240) };
            let k = (pid, criado);
            let novo = !self.guardados.contains_key(&k);
            if novo {
                let (l, q): (u16, *const u16) = (ler(p, 56), ler(p, 64));
                let nome = if pid == 0 { "Processo Ocioso do Sistema".into() } else if q.is_null() { "?".into() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(q, l as usize / 2) }) };
                let g = self.conhecer(pid, nome);
                servicos_velhos |= g.nome.eq_ignore_ascii_case("svchost.exe");
                self.guardados.insert(k, g);
            }
            let g = self.guardados.get_mut(&k).unwrap();
            let rede = g.h.map_or(0, |h| { let mut e = [0u8; 0x110]; if unsafe { NtQueryInformationProcess(h, 76, e.as_mut_ptr(), 0x110, &mut 0) } == 0 { ler::<u64>(&e, 88) + ler::<u64>(&e, 96) } else { 0 } });
            let taxa = |agora: u64, antes: u64| if novo { 0.0 } else { agora.saturating_sub(antes) as f64 / passou };
            let cpu = if novo { 0.0 } else { ((tempo - g.tempo).max(0) as f64 / 1e7 / passou / self.nucleos * 100.0).min(100.0) as f32 };
            let (disco, r) = (taxa(es, g.es), taxa(rede, g.rede));
            (g.tempo, g.es, g.rede, g.visto) = (tempo, es, rede, self.volta);
            let suspenso = threads > 0 && (0..threads as usize).all(|t| { let o = 256 + t * passo; o + 76 <= p.len() && ler::<u32>(p, o + 68) == 5 && ler::<u32>(p, o + 72) == 5 });
            let mem = ler::<i64>(p, 8).max(0) as u64;
            if pid != 0 { tot.processos += 1; tot.threads += threads; }
            tot.handles += ler::<u32>(p, 96);
            if &*g.nome == "Memory Compression" { tot.comprimida = ler(p, 144); }
            let janela = janelas.get(&pid).copied();
            lista.push(Proc { pid, pai, criado, sessao: ler(p, 100), nome: g.nome.clone(), caminho: g.caminho.clone(), descricao: String::new(), usuario: g.usuario.clone(), arq: g.arq, icone: None, cpu, mem, disco, rede: r, gpu: gpu.get(&pid).copied().unwrap_or(0.0).min(100.0), vram: 0,
                threads, handles: ler(p, 96), tempo, suspenso, eficiente: g.h.is_some_and(eficiente), travado: janela.is_some_and(|j| unsafe { IsHungAppWindow(HWND(j as *mut _)).as_bool() }), janela, grupo: pid, tipo: Tipo::Windows });
            if prox == 0 { break; }
            p = &p[prox as usize..];
        }
        self.b = b;
        let volta = self.volta;
        self.guardados.retain(|_, g| g.visto == volta);
        if servicos_velhos { self.servicos = crate::servicos::por_processo(); }
        agrupar(&mut lista, &self.windows);
        self.lista = lista;
        self.vestir();
        tot
    }

    /// Poe nome e icone no que ja se conhece.
    pub fn vestir(&mut self) {
        for p in &mut self.lista {
            let Some(g) = self.guardados.get(&(p.pid, p.criado)) else { continue };
            let a = g.aumid.as_ref().and_then(|a| self.lojas.get(a)).filter(|a| !a.descricao.is_empty()).or_else(|| self.arquivos.get(&p.caminho));
            if let Some(a) = a { p.descricao = a.descricao.clone(); p.icone = a.icone.clone(); }
            if let Some(s) = self.servicos.get(&p.pid) && p.nome.eq_ignore_ascii_case("svchost.exe") { p.descricao = if s.len() == 1 { format!("Host de Serviço: {}", s[0]) } else { format!("Host de Serviço: {} (+{})", s[0], s.len() - 1) }; }
            if p.pid == 4 { p.descricao = "Sistema".into(); }
            if &*p.nome == "Memory Compression" { p.descricao = "Memória comprimida".into(); }
            if p.descricao.is_empty() { p.descricao = p.nome.strip_suffix(".exe").unwrap_or(&p.nome).to_string(); }
        }
    }

    /// Le nomes e icones que faltam, um pouco por vez. Os apps abertos vem primeiro.
    pub fn completar(&mut self, limite: std::time::Duration) -> bool {
        let t = Instant::now();
        let mut fila: Vec<_> = self.lista.iter().filter(|p| !p.caminho.is_empty()).map(|p| (p.tipo as u8, p.caminho.clone(), self.guardados.get(&(p.pid, p.criado)).and_then(|g| g.aumid.clone()))).collect();
        fila.sort_by_key(|f| f.0);
        let mut mudou = false;
        for (_, c, a) in fila {
            if t.elapsed() > limite { break; }
            if let Some(a) = a && !self.lojas.contains_key(&a) { let x = icones::da_loja(&a).unwrap_or_default(); self.lojas.insert(a, x); mudou = true; }
            if !self.arquivos.contains_key(&c) { let x = icones::ler(&c); self.arquivos.insert(c, x); mudou = true; }
        }
        // Muito tempo aberto nao pode virar memoria acumulada.
        if self.arquivos.len() > 600 { let vivos: HashSet<_> = self.lista.iter().map(|p| p.caminho.clone()).collect(); self.arquivos.retain(|k, _| vivos.contains(k)); }
        if mudou { self.vestir(); }
        mudou
    }
}

/// O processo que so cuida do video, nos navegadores e nos apps feitos com eles. Se cair, o dono abre outro.
pub fn so_de_video(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut b = vec![0u64; 8200];
        let r = NtQueryInformationProcess(h, 60, b.as_mut_ptr() as *mut u8, 65600, &mut 0);
        let _ = CloseHandle(h);
        if r != 0 { return false; }
        let (n, q) = (*(b.as_ptr() as *const u16) as usize / 2, b[1] as *const u16);
        !q.is_null() && String::from_utf16_lossy(std::slice::from_raw_parts(q, n)).contains("--type=gpu-process")
    }
}

fn usuario(h: HANDLE) -> String {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(h, TOKEN_QUERY, &mut t).is_err() { return String::new(); }
        let (mut b, mut n) = ([0u64; 64], 0);
        let ok = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as *mut _), 512, &mut n).is_ok();
        let _ = CloseHandle(t);
        if !ok { return String::new(); }
        let (mut nome, mut dom, mut a, mut d, mut uso) = ([0u16; 256], [0u16; 256], 256, 256, SID_NAME_USE::default());
        if LookupAccountSidW(None, (*(b.as_ptr() as *const TOKEN_USER)).User.Sid, Some(PWSTR(nome.as_mut_ptr())), &mut a, Some(PWSTR(dom.as_mut_ptr())), &mut d, &mut uso).is_err() { return String::new(); }
        de_largo(&nome)
    }
}
fn arquitetura(h: HANDLE) -> &'static str {
    let (mut p, mut n) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    if unsafe { IsWow64Process2(h, &mut p, Some(&mut n)) }.is_err() { return ""; }
    match if p.0 == 0 { n.0 } else { p.0 } { 0x8664 => "x64", 0x14C => "x86", 0xAA64 => "ARM64", _ => "" }
}
pub fn eficiente(h: HANDLE) -> bool {
    let mut s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ..Default::default() };
    unsafe { GetProcessInformation(h, ProcessPowerThrottling, &mut s as *mut _ as *mut _, size_of_val(&s) as u32).is_ok() && s.StateMask & 1 != 0 }
}

/// Cada processo aponta para o primeiro da mesma familia: as abas do navegador ficam dentro do navegador.
fn agrupar(l: &mut [Proc], windows: &str) {
    let onde: HashMap<u32, usize> = l.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
    let ajudante = |n: &str| ["msedgewebview2.exe", "conhost.exe", "crashpad_handler.exe"].iter().any(|a| n.eq_ignore_ascii_case(a));
    let raiz: Vec<usize> = (0..l.len()).map(|mut i| {
        for _ in 0..32 {
            let Some(&p) = onde.get(&l[i].pai) else { break };
            let (eu, pai) = (&l[i], &l[p]);
            // O numero do pai pode ter sido reaproveitado por um processo mais novo.
            if p == i || pai.pid <= 4 || pai.criado > eu.criado { break; }
            if !(!eu.caminho.is_empty() && eu.caminho == pai.caminho || ajudante(&eu.nome) && !pai.nome.eq_ignore_ascii_case("explorer.exe") && !pai.nome.eq_ignore_ascii_case("svchost.exe")) { break; }
            i = p;
        }
        i
    }).collect();
    let com_janela: HashSet<usize> = (0..l.len()).filter(|&i| l[i].janela.is_some()).map(|i| raiz[i]).collect();
    let tipos: Vec<Tipo> = raiz.iter().map(|r| if com_janela.contains(r) { Tipo::App } else if !l[*r].caminho.contains(":\\") || l[*r].caminho.to_lowercase().starts_with(windows) { Tipo::Windows } else { Tipo::Fundo }).collect();
    let pids: Vec<u32> = raiz.iter().map(|r| l[*r].pid).collect();
    for (i, p) in l.iter_mut().enumerate() { p.tipo = tipos[i]; p.grupo = pids[i]; }
}

/// Os processos com janela que a pessoa ve.
fn janelas() -> HashMap<u32, isize> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let m = &mut *(l.0 as *mut HashMap<u32, isize>);
            if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|d| !d.is_invalid()) || GetWindowTextLengthW(h) == 0 { return true.into(); }
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return true.into(); }
            let mut escondida = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut escondida as *mut _ as *mut _, 4);
            if escondida != 0 { return true.into(); }
            let mut c = [0u16; 64];
            GetClassNameW(h, &mut c);
            let c = de_largo(&c);
            if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&c.as_str()) { return true.into(); }
            // O app da loja mora em outro processo, dentro da moldura.
            let dentro = if c == "ApplicationFrameWindow" { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None).unwrap_or(h) } else { h };
            let mut pid = 0;
            GetWindowThreadProcessId(dentro, Some(&mut pid));
            m.entry(pid).or_insert(h.0 as isize);
            true.into()
        }
    }
    let mut m = HashMap::new();
    unsafe { let _ = EnumWindows(Some(cada), LPARAM(&mut m as *mut _ as isize)); }
    m
}

#[cfg(test)]
mod testes {
    use super::*;
    fn p(pid: u32, pai: u32, criado: i64, caminho: &str, janela: bool) -> Proc {
        Proc { pid, pai, criado, sessao: 1, nome: caminho.rsplit('\\').next().unwrap().into(), caminho: caminho.into(), descricao: String::new(), usuario: "".into(), arq: "", icone: None, cpu: 0.0, mem: 0, disco: 0.0, rede: 0.0, gpu: 0.0, vram: 0, threads: 1, handles: 0, tempo: 0, suspenso: false, eficiente: false, travado: false, janela: janela.then_some(1), grupo: 0, tipo: Tipo::Fundo }
    }
    #[test] fn familias() {
        let mut l = vec![p(10, 1, 1, r"C:\a\nav.exe", true), p(11, 10, 2, r"C:\a\nav.exe", false), p(12, 11, 3, r"C:\a\nav.exe", false), p(20, 10, 4, r"C:\b\outro.exe", false),
            p(30, 31, 5, r"C:\a\x.exe", false), p(31, 1, 9, r"C:\a\x.exe", false), p(40, 1, 1, r"C:\Windows\System32\y.exe", false), p(50, 51, 1, r"C:\c\z.exe", false), p(51, 50, 1, r"C:\c\z.exe", false)];
        agrupar(&mut l, "c:\\windows\\");
        assert_eq!(l[2].grupo, 10); assert_eq!(l[2].tipo, Tipo::App);
        assert_eq!(l[3].grupo, 20); assert_eq!(l[3].tipo, Tipo::Fundo);
        assert_eq!(l[4].grupo, 30, "pai mais novo que o filho e numero reaproveitado");
        assert_eq!(l[6].tipo, Tipo::Windows);
    }
}
