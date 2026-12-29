//! Nome e icone de cada programa: do proprio arquivo ou, nos apps da loja, do menu Iniciar.
use crate::comum::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, w};

pub const LADO: i32 = 32;
pub struct Icone { pub id: usize, pub pontos: Vec<u8> }
#[derive(Clone, Default)]
pub struct Arquivo { pub descricao: String, pub empresa: String, pub icone: Option<Arc<Icone>> }

fn novo(pontos: Vec<u8>) -> Arc<Icone> { static N: AtomicUsize = AtomicUsize::new(1); Arc::new(Icone { id: N.fetch_add(1, Ordering::Relaxed), pontos }) }

fn cabecalho() -> BITMAPINFO { BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: LADO, biHeight: -LADO, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() } }

unsafe fn de_hicon(i: HICON) -> Option<Arc<Icone>> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut p = std::ptr::null_mut();
        let r = CreateDIBSection(Some(dc), &cabecalho(), DIB_RGB_COLORS, &mut p, None, 0).ok().map(|b| {
            let antes = SelectObject(dc, b.into());
            let _ = DrawIconEx(dc, 0, 0, i, LADO, LADO, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            let mut v = std::slice::from_raw_parts(p as *const u8, (LADO * LADO * 4) as usize).to_vec();
            // Icone antigo, sem transparencia propria.
            if v.chunks(4).all(|c| c[3] == 0) { for c in v.chunks_mut(4) { if c[..3] != [0, 0, 0] { c[3] = 255; } } }
            SelectObject(dc, antes);
            let _ = DeleteObject(b.into());
            novo(v)
        });
        let _ = DeleteDC(dc);
        r
    }
}

pub fn do_arquivo(caminho: &str) -> Option<Arc<Icone>> {
    unsafe {
        let mut i = HICON::default();
        if SHDefExtractIconW(PCWSTR(largo(caminho).as_ptr()), 0, 0, Some(&mut i), None, LADO as u32).0 != 0 || i.is_invalid() { return None; }
        let r = de_hicon(i);
        let _ = DestroyIcon(i);
        r
    }
}

/// O nome e o icone que o menu Iniciar mostra para um app da loja.
pub fn da_loja(aumid: &str) -> Option<Arquivo> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(largo(&format!("shell:AppsFolder\\{aumid}")).as_ptr()), None).ok()?;
        let item: IShellItem = f.cast().ok()?;
        let n = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let descricao = n.to_string().unwrap_or_default();
        CoTaskMemFree(Some(n.0 as *const _));
        let icone = f.GetImage(SIZE { cx: LADO, cy: LADO }, SIIGBF_ICONONLY).ok().and_then(|b| {
            let mut v = vec![0u8; (LADO * LADO * 4) as usize];
            let dc = CreateCompatibleDC(None);
            let n = GetDIBits(dc, b, 0, LADO as u32, Some(v.as_mut_ptr() as *mut _), &mut cabecalho(), DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(b.into());
            (n > 0).then(|| novo(v))
        });
        Some(Arquivo { descricao, empresa: String::new(), icone })
    }
}

/// Descricao e empresa gravadas no arquivo, na lingua dele.
pub fn versao(caminho: &str) -> (String, String) {
    unsafe {
        let c = largo(caminho);
        let n = GetFileVersionInfoSizeW(PCWSTR(c.as_ptr()), None);
        if n == 0 { return Default::default(); }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(PCWSTR(c.as_ptr()), None, n, b.as_mut_ptr() as *mut _).is_err() { return Default::default(); }
        let (mut p, mut t) = (std::ptr::null_mut(), 0u32);
        let mut linguas = vec![];
        if VerQueryValueW(b.as_ptr() as *const _, w!(r"\VarFileInfo\Translation"), &mut p, &mut t).as_bool() && t >= 4 { let l = std::slice::from_raw_parts(p as *const u16, 2); linguas.push(format!("{:04x}{:04x}", l[0], l[1])); }
        linguas.extend(["040904b0".into(), "040904e4".into(), "000004b0".to_string()]);
        let ler = |campo: &str| {
            for l in &linguas {
                let (mut p, mut t) = (std::ptr::null_mut(), 0u32);
                if VerQueryValueW(b.as_ptr() as *const _, PCWSTR(largo(&format!(r"\StringFileInfo\{l}\{campo}")).as_ptr()), &mut p, &mut t).as_bool() && t > 0 {
                    let s = de_largo(std::slice::from_raw_parts(p as *const u16, t as usize)).trim().to_string();
                    if !s.is_empty() { return s; }
                }
            }
            String::new()
        };
        (ler("FileDescription"), ler("CompanyName"))
    }
}

pub fn ler(caminho: &str) -> Arquivo { let (descricao, empresa) = versao(caminho); Arquivo { descricao, empresa, icone: do_arquivo(caminho) } }
