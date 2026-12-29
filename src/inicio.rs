//! O que abre junto com o Windows. Ligar e desligar usa o mesmo registro do Gerenciador do Windows.
use crate::comum::*;
use crate::icones::{self, Icone};
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::Packaging::Appx::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::core::{Interface, PCWSTR, PWSTR};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APROVADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const LOJA: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

/// Onde fica a chave de ligado e desligado.
#[derive(Clone, PartialEq, Debug)]
pub enum Chave { Aprovado { maquina: bool, lista: &'static str, valor: String }, Loja(String) }
#[derive(Clone)]
pub struct Item { pub nome: String, pub empresa: String, pub caminho: String, pub ligado: bool, pub origem: &'static str, pub chave: Chave, pub icone: Option<Arc<Icone>> }

struct Reg(HKEY);
impl Drop for Reg { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }
fn abrir(raiz: HKEY, c: &str) -> Option<Reg> { let mut k = HKEY::default(); unsafe { RegOpenKeyExW(raiz, PCWSTR(largo(c).as_ptr()), None, KEY_READ, &mut k).is_ok().then(|| Reg(k)) } }
fn chaves(k: &Reg) -> Vec<String> {
    (0..).map_while(|i| unsafe { let mut b = [0u16; 256]; let mut n = 256; RegEnumKeyExW(k.0, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| de_largo(&b)) }).collect()
}
fn valores(k: &Reg) -> Vec<(String, String)> {
    (0..).map_while(|i| unsafe {
        let (mut b, mut d) = (vec![0u16; 16384], vec![0u16; 4096]);
        let (mut n, mut t) = (16384, 8190u32);
        let r = RegEnumValueW(k.0, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, Some(d.as_mut_ptr() as *mut u8), Some(&mut t));
        (r.is_ok() || r == ERROR_MORE_DATA).then(|| (de_largo(&b), if r.is_ok() { de_largo(&d) } else { String::new() }))
    }).collect()
}

pub fn expandir(t: &str) -> String { let mut b = vec![0u16; 4096]; let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(largo(t).as_ptr()), Some(&mut b)) }; if n == 0 { t.into() } else { de_largo(&b) } }
/// O programa dentro de uma linha de comando, com ou sem aspas.
pub fn programa(linha: &str) -> String {
    let l = linha.trim();
    if let Some(r) = l.strip_prefix('"') { return r.split('"').next().unwrap_or("").into(); }
    match l.to_ascii_lowercase().find(".exe") { Some(i) => l[..i + 4].into(), None => l.split(' ').next().unwrap_or("").into() }
}
/// Primeiro byte par: ligado. Impar: desligado. Sem registro: ligado.
fn aprovado(maquina: bool, lista: &str, valor: &str) -> bool {
    let (mut b, mut n) = ([0u8; 64], 64u32);
    let r = unsafe { RegGetValueW(if maquina { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, PCWSTR(largo(&format!("{APROVADOS}\\{lista}")).as_ptr()), PCWSTR(largo(valor).as_ptr()), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) };
    r.is_err() || n == 0 || b[0] & 1 == 0
}
pub fn atalho(lnk: &str) -> Option<String> {
    unsafe {
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        s.cast::<IPersistFile>().ok()?.Load(PCWSTR(largo(lnk).as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        s.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(de_largo(&b)).filter(|t| !t.is_empty())
    }
}

/// O nome e o icone do app de um pacote. None se ele nao esta mais instalado.
fn do_pacote(familia: &str) -> Option<icones::Arquivo> {
    unsafe {
        let f = largo(familia);
        let (mut n, mut letras) = (0, 0);
        let _ = GetPackagesByPackageFamily(PCWSTR(f.as_ptr()), &mut n, None, &mut letras, None);
        if n == 0 { return None; }
        let (mut nomes, mut texto) = (vec![PWSTR::null(); n as usize], vec![0u16; letras as usize]);
        if GetPackagesByPackageFamily(PCWSTR(f.as_ptr()), &mut n, Some(nomes.as_mut_ptr()), &mut letras, Some(PWSTR(texto.as_mut_ptr()))) != ERROR_SUCCESS { return None; }
        let mut p = std::ptr::null_mut();
        if OpenPackageInfoByFullName(PCWSTR(nomes[0].0), None, &mut p) != ERROR_SUCCESS { return Some(Default::default()); }
        let (mut t, mut q) = (0, 0);
        let _ = GetPackageApplicationIds(p, &mut t, None, Some(&mut q));
        let mut b = vec![0u64; t as usize / 8 + 1];
        let mut achado = None;
        if GetPackageApplicationIds(p, &mut t, Some(b.as_mut_ptr() as *mut u8), Some(&mut q)) == ERROR_SUCCESS {
            achado = std::slice::from_raw_parts(b.as_ptr() as *const PWSTR, q as usize).iter().find_map(|a| icones::da_loja(&a.to_string().unwrap_or_default()).filter(|a| !a.descricao.is_empty()));
        }
        let _ = ClosePackageInfo(p);
        Some(achado.unwrap_or_default())
    }
}

pub fn listar() -> Vec<Item> {
    let mut v = vec![];
    let mut por = |nome: String, caminho: String, origem, chave: Chave| {
        let ligado = match &chave { Chave::Aprovado { maquina, lista, valor } => aprovado(*maquina, lista, valor), Chave::Loja(_) => true };
        let a = if caminho.is_empty() { Default::default() } else { icones::ler(&caminho) };
        v.push(Item { nome: if a.descricao.is_empty() { nome } else { a.descricao }, empresa: a.empresa, caminho, ligado, origem, chave, icone: a.icone });
    };
    for (raiz, maquina, chave, lista) in [(HKEY_CURRENT_USER, false, RUN, "Run"), (HKEY_LOCAL_MACHINE, true, RUN, "Run"), (HKEY_LOCAL_MACHINE, true, RUN32, "Run32")] {
        let Some(k) = abrir(raiz, chave) else { continue };
        for (n, c) in valores(&k) { if !n.is_empty() { por(n.clone(), programa(&expandir(&c)), if maquina { "Registro, todos" } else { "Registro" }, Chave::Aprovado { maquina, lista, valor: n }); } }
    }
    for (base, maquina) in [("APPDATA", false), ("ProgramData", true)] {
        let Some(p) = std::env::var_os(base) else { continue };
        for f in std::fs::read_dir(std::path::Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            if n.eq_ignore_ascii_case("desktop.ini") { continue; }
            let c = f.path().to_string_lossy().to_string();
            let alvo = if n.to_ascii_lowercase().ends_with(".lnk") { atalho(&c).unwrap_or(c) } else { c };
            por(n.rsplit_once('.').map_or(n.clone(), |x| x.0.into()), alvo, if maquina { "Pasta, todos" } else { "Pasta" }, Chave::Aprovado { maquina, lista: "StartupFolder", valor: n });
        }
    }
    let mut lojas = vec![];
    if let Some(k) = abrir(HKEY_CURRENT_USER, LOJA) {
        for pacote in chaves(&k) {
            let Some(s) = abrir(HKEY_CURRENT_USER, &format!("{LOJA}\\{pacote}")) else { continue };
            let tarefas = chaves(&s);
            if tarefas.is_empty() { continue; }
            // O registro guarda ate os que ja foram desinstalados: esses ficam de fora.
            let app = do_pacote(&pacote);
            for tarefa in tarefas {
                let c = format!("{LOJA}\\{pacote}\\{tarefa}");
                if reg_dword(HKEY_CURRENT_USER, &c, "State").is_none() { continue; }
                let curto = pacote.split('_').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_string();
                let Some(a) = &app else { continue };
                let a = a.clone();
                lojas.push(Item { nome: if a.descricao.is_empty() { curto } else { a.descricao }, empresa: String::new(), caminho: String::new(), ligado: reg_dword(HKEY_CURRENT_USER, &c, "State").is_some_and(|s| s == 2 || s == 4), origem: "App da loja", chave: Chave::Loja(c), icone: a.icone });
            }
        }
    }
    v.extend(lojas);
    v
}

pub fn mudar(chave: &Chave, ligar: bool) -> Result<(), String> {
    let gravar = |raiz: HKEY, c: &str, nome: &str, tipo, dados: &[u8]| unsafe {
        let mut k = HKEY::default();
        RegCreateKeyExW(raiz, PCWSTR(largo(c).as_ptr()), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None).ok().map_err(crate::acoes::explicar)?;
        let k = Reg(k);
        RegSetValueExW(k.0, PCWSTR(largo(nome).as_ptr()), None, tipo, Some(dados)).ok().map_err(crate::acoes::explicar)
    };
    match chave {
        Chave::Aprovado { maquina, lista, valor } => {
            let mut b = [0u8; 12];
            b[0] = if ligar { 2 } else { 3 };
            // O Windows guarda junto quando foi desligado.
            if !ligar { let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; b[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes()); b[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes()); }
            gravar(if *maquina { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, &format!("{APROVADOS}\\{lista}"), valor, REG_BINARY, &b)
        }
        Chave::Loja(c) => {
            if ligar { gravar(HKEY_CURRENT_USER, c, "UserEnabledStartupOnce", REG_DWORD, &1u32.to_le_bytes())?; }
            gravar(HKEY_CURRENT_USER, c, "State", REG_DWORD, &if ligar { 2u32 } else { 1 }.to_le_bytes())
        }
    }
}

/// O proprio MacTask na inicializacao, ja escondido. Vale tambem o que a pessoa desligou no Gerenciador do Windows.
pub const EU: &str = "MacTask";
pub fn abre_junto(nome: &str) -> bool { !reg_texto(HKEY_CURRENT_USER, RUN, nome).is_empty() && aprovado(false, "Run", nome) }
pub fn abrir_junto(nome: &str, ligar: bool) -> Result<(), String> { abrir_junto_de(&std::env::current_exe().map_err(|e| e.to_string())?, nome, ligar) }
/// Na desinstalacao: so se a entrada levar a esta pasta.
pub fn esquecer(nome: &str, pasta: &std::path::Path) {
    let p = programa(&reg_texto(HKEY_CURRENT_USER, RUN, nome));
    if !std::path::Path::new(&p).parent().is_some_and(|d| crate::instalar::igual(d, pasta)) { return; }
    for c in [RUN.to_string(), format!("{APROVADOS}\\Run")] { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(&c).as_ptr()), PCWSTR(largo(nome).as_ptr())); } }
}
pub fn abrir_junto_de(app: &std::path::Path, nome: &str, ligar: bool) -> Result<(), String> {
    let (c, v) = (largo(RUN), largo(nome));
    unsafe {
        if !ligar { let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr())); return if r == ERROR_FILE_NOT_FOUND { Ok(()) } else { r.ok().map_err(crate::acoes::explicar) }; }
        let linha = largo(&format!("\"{}\" --fundo", app.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr()), REG_SZ.0, Some(linha.as_ptr() as *const _), linha.len() as u32 * 2).ok().map_err(crate::acoes::explicar)?;
    }
    mudar(&Chave::Aprovado { maquina: false, lista: "Run", valor: nome.into() }, true)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn liga_e_desliga_a_si_mesmo() {
        let nome = format!("MacTask-prova-{}", std::process::id());
        assert!(!abre_junto(&nome));
        abrir_junto(&nome, true).unwrap();
        assert!(abre_junto(&nome) && reg_texto(HKEY_CURRENT_USER, RUN, &nome).ends_with("\" --fundo"));
        mudar(&Chave::Aprovado { maquina: false, lista: "Run", valor: nome.clone() }, false).unwrap();
        assert!(!abre_junto(&nome), "desligado pelo Gerenciador do Windows");
        abrir_junto(&nome, false).unwrap(); abrir_junto(&nome, false).unwrap();
        assert!(!abre_junto(&nome));
        unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(&format!("{APROVADOS}\\Run")).as_ptr()), PCWSTR(largo(&nome).as_ptr())); }
    }
    #[test] fn acha_o_programa() {
        assert_eq!(programa(r#""C:\a b\x.exe" --y"#), r"C:\a b\x.exe");
        assert_eq!(programa(r"C:\a b\x.EXE /s"), r"C:\a b\x.EXE");
        assert_eq!(programa("rundll32 a,b"), "rundll32");
    }
}
