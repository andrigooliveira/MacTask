//! Pequenas ajudas do Windows, os ajustes da pessoa e o jeito de escrever os numeros.
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::core::{PCWSTR, w};

pub fn largo(t: &str) -> Vec<u16> { t.encode_utf16().chain([0]).collect() }
pub fn de_largo(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }

pub fn reg_dword(raiz: HKEY, chave: &str, nome: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(raiz, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)).is_ok().then_some(v) }
}
pub fn reg_texto(raiz: HKEY, chave: &str, nome: &str) -> String {
    let mut b = [0u16; 1024];
    let mut n = 2048u32;
    unsafe { let _ = RegGetValueW(raiz, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)); }
    de_largo(&b).trim().to_string()
}
pub fn tema_claro() -> bool { reg_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(1) }

pub fn elevado() -> bool {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return false; }
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let ok = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        ok && e.TokenIsElevated != 0
    }
}
/// Como administrador, enxerga tambem os processos do sistema, como o do Windows.
pub fn ver_tudo() { privilegio(w!("SeDebugPrivilege")); privilegio(w!("SeProfileSingleProcessPrivilege")); }
fn privilegio(nome: PCWSTR) {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut t).is_err() { return; }
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if LookupPrivilegeValueW(None, nome, &mut p.Privileges[0].Luid).is_ok() { let _ = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None); }
        let _ = CloseHandle(t);
    }
}

// ---- Numeros ----
/// 1234.56 com uma casa vira "1.234,6".
pub fn num(v: f64, casas: usize) -> String {
    let t = format!("{:.*}", casas, v.abs());
    let (i, f) = t.split_once('.').unwrap_or((&t, ""));
    let mut s = String::new();
    for (k, c) in i.chars().enumerate() { if k > 0 && (i.len() - k) % 3 == 0 { s.push('.'); } s.push(c); }
    if casas > 0 { s.push(','); s += f; }
    if v < 0.0 && t.bytes().any(|b| (b'1'..=b'9').contains(&b)) { s.insert(0, '-'); }
    s
}
pub fn pct(v: f32) -> String { if v > 0.0 && v < 0.1 { "0,1%".into() } else { format!("{}%", num(v as f64, 1)) } }
pub fn mb(v: u64) -> String { format!("{} MB", num(v as f64 / 1048576.0, 1)) }
pub fn tamanho(v: u64) -> String {
    let v = v as f64;
    if v >= 1099511627776.0 { format!("{} TB", num(v / 1099511627776.0, 1)) } else if v >= 1073741824.0 { format!("{} GB", num(v / 1073741824.0, 1)) } else if v >= 1048576.0 { format!("{} MB", num(v / 1048576.0, 0)) } else { format!("{} KB", num(v / 1024.0, 0)) }
}
pub fn por_segundo(v: f64) -> String { if v <= 0.0 { "0 MB/s".into() } else { format!("{} MB/s", num((v / 1048576.0).max(0.1), 1)) } }
/// Rede se le em bits.
pub fn rede(v: f64) -> String {
    let b = v * 8.0;
    if b <= 0.0 { "0 Mbps".into() } else if b >= 1e9 { format!("{} Gbps", num(b / 1e9, 1)) } else { format!("{} Mbps", num((b / 1e6).max(0.1), 1)) }
}
pub fn duracao(s: u64) -> String { format!("{}:{:02}:{:02}:{:02}", s / 86400, s / 3600 % 24, s / 60 % 60, s % 60) }

// ---- Ajustes ----
#[derive(Clone, PartialEq, Debug)]
pub struct Ajustes { pub ritmo: u32, pub pagina: usize, pub topo: bool, pub esconder: bool, pub agrupar: bool, pub fundo: bool, pub estreou: bool, pub avisado: bool }
impl Default for Ajustes { fn default() -> Self { Ajustes { ritmo: 1000, pagina: 0, topo: false, esconder: false, agrupar: true, fundo: true, estreou: false, avisado: false } } }
impl Ajustes {
    pub fn texto(&self) -> String { format!("ritmo={}\npagina={}\ntopo={}\nesconder={}\nagrupar={}\nfundo={}\nestreou={}\navisado={}\n", self.ritmo, self.pagina, self.topo as u8, self.esconder as u8, self.agrupar as u8, self.fundo as u8, self.estreou as u8, self.avisado as u8) }
    /// Linha que nao se entende fica no valor padrao.
    pub fn ler(t: &str) -> Ajustes {
        let mut a = Ajustes::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let Ok(n) = v.trim().parse::<u32>() else { continue };
            match k { "ritmo" if [0, 500, 1000, 4000].contains(&n) => a.ritmo = n, "pagina" if n < 6 => a.pagina = n as usize, "topo" => a.topo = n == 1, "esconder" => a.esconder = n == 1, "agrupar" => a.agrupar = n == 1, "fundo" => a.fundo = n == 1, "estreou" => a.estreou = n == 1, "avisado" => a.avisado = n == 1, _ => {} }
        }
        a
    }
    fn arquivo(teste: bool) -> PathBuf {
        let base = if teste { std::env::temp_dir().join("MacTask-teste") } else { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("MacTask") };
        base.join("ajustes.txt")
    }
    pub fn abrir(teste: bool) -> Ajustes { Ajustes::ler(&std::fs::read_to_string(Self::arquivo(teste)).unwrap_or_default()) }
    pub fn guardar(&self, teste: bool) { let a = Self::arquivo(teste); if let Some(p) = a.parent() { let _ = std::fs::create_dir_all(p); } let _ = std::fs::write(a, self.texto()); }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn numeros() {
        assert_eq!(num(1234.56, 1), "1.234,6"); assert_eq!(num(999.0, 0), "999"); assert_eq!(num(1234567.0, 0), "1.234.567"); assert_eq!(num(0.0, 1), "0,0"); assert_eq!(num(-0.01, 1), "0,0");
        assert_eq!(pct(0.02), "0,1%"); assert_eq!(pct(0.0), "0,0%"); assert_eq!(rede(125000.0), "1,0 Mbps"); assert_eq!(duracao(90061), "1:01:01:01");
    }
    #[test] fn ajustes_vao_e_voltam() {
        let a = Ajustes { ritmo: 4000, pagina: 4, topo: true, esconder: true, agrupar: false, fundo: false, estreou: true, avisado: true };
        assert_eq!(Ajustes::ler(&a.texto()), a);
        assert_eq!(Ajustes::ler("ritmo=7\npagina=99\nlixo\ntopo=x"), Ajustes::default());
    }
}
