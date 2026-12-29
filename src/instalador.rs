//! A janela do instalador, no jeito dos outros apps: inicio, opcoes e progresso.
use crate::comum::*;
use crate::instalar::*;
use crate::tela::*;
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const LARGURA: f32 = 640.0;
const ALTURA: f32 = 460.0;
const PASSO: u32 = WM_APP + 1;
const ACABOU: u32 = WM_APP + 2;
const ESCOLHER: u32 = WM_APP + 3;
const WM_MOUSELEAVE: u32 = 0x02A3;
const VERSAO: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pagina { Inicio, Opcoes, Fazendo, Fim }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Acao { Instalar, Remover, Voltar, Ir, Pasta, Atalho, Ligar, Apagar, Fechar, Abrir, Autor }

struct Instalador {
    tela: Tela, tema: Tema, claro: bool, escala: f32, pagina: Pagina, removendo: bool, lugares: Lugares, instalado: Option<PathBuf>, pasta: PathBuf,
    opcoes: Opcoes, apagar: bool, sobra: Option<PathBuf>, feito: f32, texto: String, erro: Option<String>,
    alvos: Vec<(Area, Acao)>, sobre: Option<Acao>, foco: Option<Acao>, teclado: bool,
}

type Resultado = Result<Option<PathBuf>, String>;

impl Instalador {
    fn novo(claro: bool, remover: bool, lugares: Lugares) -> windows::core::Result<Instalador> {
        let instalado = lugares.instalado();
        let removendo = remover && instalado.is_some();
        Ok(Instalador { tela: Tela::nova()?, tema: tema(claro), claro, escala: 1.0, pagina: if removendo { Pagina::Opcoes } else { Pagina::Inicio }, removendo, pasta: instalado.clone().unwrap_or_else(|| lugares.padrao.clone()), opcoes: lugares.opcoes(), instalado, lugares,
            apagar: false, sobra: None, feito: 0.0, texto: String::new(), erro: None, alvos: vec![], sobre: None, foco: None, teclado: false })
    }

    fn ir(&mut self, p: Pagina) { self.pagina = p; self.foco = None; self.sobre = None; }

    fn fazer(&mut self, a: Acao, h: HWND) {
        match a {
            Acao::Instalar | Acao::Remover => { self.removendo = a == Acao::Remover; self.ir(Pagina::Opcoes); }
            Acao::Voltar => { self.erro = None; let p = if self.pagina == Pagina::Fim { Pagina::Opcoes } else { Pagina::Inicio }; self.ir(p); }
            // Fora daqui: a janela de pastas tem as proprias mensagens.
            Acao::Pasta => unsafe { let _ = PostMessageW(Some(h), ESCOLHER, WPARAM(0), LPARAM(0)); },
            Acao::Atalho => self.opcoes.atalho ^= true,
            Acao::Ligar => self.opcoes.ligar ^= true,
            Acao::Apagar => self.apagar ^= true,
            Acao::Ir => self.comecar(h),
            Acao::Fechar => unsafe { let _ = DestroyWindow(h); },
            Acao::Abrir => { self.lugares.abrir_app(&self.pasta); unsafe { let _ = DestroyWindow(h); } }
            Acao::Autor => unsafe { ShellExecuteW(None, None, w!("https://github.com/andrigooliveira"), None, None, SW_SHOWNORMAL); },
        }
    }

    fn comecar(&mut self, h: HWND) {
        (self.feito, self.texto, self.erro) = (0.0, "Começando…".into(), None);
        self.ir(Pagina::Fazendo);
        let (alvo, l, pasta, o, apagar, r) = (h.0 as isize, self.lugares.clone(), self.pasta.clone(), self.opcoes, self.apagar, self.removendo);
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mandar = |m, p| { let _ = PostMessageW(Some(HWND(alvo as *mut _)), m, WPARAM(0), LPARAM(p)); };
            let conta = |f: f32, t: &str| mandar(PASSO, Box::into_raw(Box::new((f, t.to_string()))) as isize);
            let fim: Resultado = if r { l.remover(&pasta, apagar, &conta) } else { l.instalar(&pasta, o, &conta).map(|_| None) };
            mandar(ACABOU, Box::into_raw(Box::new(fim)) as isize);
        });
    }
    fn acabou(&mut self, r: Resultado) {
        match r { Ok(s) => (self.feito, self.sobra) = (1.0, s), Err(e) => self.erro = Some(e) }
        self.ir(Pagina::Fim);
    }

    fn botao(&mut self, a: Area, texto: &str, principal: bool, ativo: bool, acao: Acao) {
        let t = self.tema;
        let s = ativo && self.sobre == Some(acao);
        if ativo { self.alvos.push((a, acao)); }
        let fundo = if principal { Tinta { a: if s { 0.85 } else { 1.0 }, ..t.destaque } } else if s { t.aberto } else { t.sobre };
        let c = if principal { tinta(0xFFFFFFFF) } else { t.texto };
        self.tela.cheio(a, a.h / 2.0, fundo);
        self.tela.texto(texto, a, 13.5, principal, Lado::Meio, Tinta { a: if ativo { c.a } else { 0.35 }, ..c });
    }

    fn chave(&mut self, a: Area, titulo: &str, nota: &str, ligada: bool, acao: Acao) {
        let t = self.tema;
        self.alvos.push((a, acao));
        let l = &self.tela;
        l.texto(titulo, area(a.x + 16.0, a.y + 8.0, a.w - 90.0, 20.0), 13.5, false, Lado::Esq, t.texto);
        l.texto(nota, area(a.x + 16.0, a.y + 28.0, a.w - 90.0, 18.0), 12.0, false, Lado::Esq, t.fraco);
        let k = area(a.x + a.w - 56.0, a.y + (a.h - 24.0) / 2.0, 40.0, 24.0);
        l.cheio(k, 12.0, if ligada { t.destaque } else { t.trilho });
        l.bola(k.x + if ligada { 28.0 } else { 12.0 }, k.y + 12.0, 10.0, tinta(0xFFFFFFFF));
    }

    fn desenhar(&mut self) {
        self.alvos.clear();
        let t = self.tema;
        let meio = LARGURA / 2.0;
        match self.pagina {
            Pagina::Inicio => {
                self.tela.logo(meio - 60.0, 34.0, 120.0);
                self.tela.texto("MacTask", area(0.0, 166.0, LARGURA, 46.0), 34.0, true, Lado::Meio, t.texto);
                self.tela.texto("O gerenciador de tarefas, mais leve", area(0.0, 212.0, LARGURA, 24.0), 14.5, false, Lado::Meio, t.fraco);
                self.tela.texto(&format!("Versão {VERSAO}"), area(0.0, 238.0, LARGURA, 20.0), 12.0, false, Lado::Meio, t.fraco);
                let tem = self.instalado.is_some();
                self.botao(area(meio - 162.0, 286.0, 156.0, 36.0), "Desinstalar", false, tem, Acao::Remover);
                self.botao(area(meio + 6.0, 286.0, 156.0, 36.0), if tem { "Atualizar agora" } else { "Instalar" }, true, true, Acao::Instalar);
                let a = area(meio - 130.0, 414.0, 260.0, 24.0);
                self.alvos.push((a, Acao::Autor));
                self.tela.texto("Desenvolvido por Andrigo Oliveira", a, 12.0, false, Lado::Meio, if self.sobre == Some(Acao::Autor) { t.destaque } else { t.fraco });
            }
            Pagina::Opcoes => {
                let (x, w, r) = (46.0, LARGURA - 92.0, self.removendo);
                self.tela.texto(if r { "Desinstalar o MacTask" } else { "Como você quer instalar?" }, area(x, 30.0, w, 34.0), 24.0, true, Lado::Esq, t.texto);
                self.tela.texto(if r { "Saem o app, os atalhos e o início com o Windows." } else { "Só para a sua conta, sem precisar de administrador." }, area(x, 66.0, w, 22.0), 13.5, false, Lado::Esq, t.fraco);
                let c = area(x, 106.0, w, 66.0);
                self.tela.cartao(c, &t);
                let troca = !r && self.instalado.is_none();
                self.tela.texto("Local de instalação", area(x + 16.0, 118.0, w - 32.0, 20.0), 13.5, false, Lado::Esq, t.texto);
                self.tela.texto(&self.pasta.to_string_lossy(), area(x + 16.0, 139.0, w - if troca { 150.0 } else { 32.0 }, 18.0), 12.0, false, Lado::Esq, t.fraco);
                if troca { self.botao(area(x + w - 116.0, 124.0, 100.0, 30.0), "Alterar…", false, true, Acao::Pasta); }
                if r {
                    self.tela.cartao(area(x, 186.0, w, 56.0), &t);
                    self.chave(area(x, 186.0, w, 56.0), "Apagar os ajustes", "A velocidade, a página inicial e o resto que você escolheu", self.apagar, Acao::Apagar);
                } else {
                    self.tela.cartao(area(x, 186.0, w, 113.0), &t);
                    self.chave(area(x, 186.0, w, 56.0), "Adicionar atalho na área de trabalho", "No menu Iniciar ele sempre aparece", self.opcoes.atalho, Acao::Atalho);
                    self.tela.cheio(area(x + 16.0, 242.0, w - 32.0, 1.0), 0.0, t.borda);
                    self.chave(area(x, 243.0, w, 56.0), "Iniciar com o Windows", "Começa escondido, perto do relógio", self.opcoes.ligar, Acao::Ligar);
                }
                self.botao(area(x, 394.0, 128.0, 36.0), "Voltar", false, true, Acao::Voltar);
                self.botao(area(x + w - 156.0, 394.0, 156.0, 36.0), if r { "Desinstalar" } else if self.instalado.is_some() { "Atualizar agora" } else { "Instalar" }, true, true, Acao::Ir);
            }
            Pagina::Fazendo => {
                self.tela.logo(meio - 54.0, 66.0, 108.0);
                self.tela.texto(if self.removendo { "Desinstalando o MacTask" } else if self.instalado.is_some() { "Atualizando o MacTask" } else { "Instalando o MacTask" }, area(0.0, 196.0, LARGURA, 34.0), 24.0, true, Lado::Meio, t.texto);
                self.tela.texto(&self.texto, area(40.0, 232.0, LARGURA - 80.0, 24.0), 13.5, false, Lado::Meio, t.fraco);
                let b = area(meio - 190.0, 276.0, 380.0, 6.0);
                self.tela.cheio(b, 3.0, t.trilho);
                if self.feito > 0.0 { self.tela.cheio(Area { w: (b.w * self.feito).max(6.0), ..b }, 3.0, t.destaque); }
                self.tela.texto(&format!("{:.0}%", self.feito * 100.0), area(0.0, 290.0, LARGURA, 20.0), 12.0, false, Lado::Meio, t.fraco);
            }
            Pagina::Fim => {
                let (cx, cy, falhou) = (meio + 44.0, 164.0, self.erro.is_some());
                self.tela.logo(meio - 58.0, 62.0, 116.0);
                self.tela.bola(cx, cy, 23.0, t.fundo);
                self.tela.bola(cx, cy, 20.0, tinta(if falhou { 0xFFFF453A } else { 0xFF30C552 }));
                let branco = tinta(0xFFFFFFFF);
                if falhou { self.tela.traco(&[(cx, cy - 9.0), (cx, cy + 2.0)], branco, 3.4); self.tela.bola(cx, cy + 9.0, 2.0, branco); }
                else { self.tela.traco(&[(cx - 7.5, cy + 0.5), (cx - 2.0, cy + 6.0), (cx + 8.0, cy - 5.0)], branco, 3.4); }
                self.tela.texto(if falhou { "Não deu certo" } else if self.removendo { "MacTask desinstalado" } else { "Tudo pronto!" }, area(0.0, 204.0, LARGURA, 34.0), 24.0, true, Lado::Meio, t.texto);
                let texto = match &self.erro { Some(e) => e.clone(), None if self.sobra.is_some() => format!("Falta só apagar este arquivo: {}", self.sobra.as_ref().unwrap().display()), None if self.removendo => "Valeu por ter usado.".into(), None => "O MacTask está instalado e pode ser aberto agora.".into() };
                self.tela.texto(&texto, area(30.0, 242.0, LARGURA - 60.0, 24.0), 13.5, false, Lado::Meio, t.fraco);
                if !falhou && self.removendo { self.botao(area(meio - 78.0, 394.0, 156.0, 36.0), "Fechar", true, true, Acao::Fechar); }
                else {
                    self.botao(area(meio - 162.0, 394.0, 156.0, 36.0), "Fechar", false, true, Acao::Fechar);
                    if falhou { self.botao(area(meio + 6.0, 394.0, 156.0, 36.0), "Voltar", true, true, Acao::Voltar); } else { self.botao(area(meio + 6.0, 394.0, 156.0, 36.0), "Abrir o MacTask", true, true, Acao::Abrir); }
                }
            }
        }
        if self.teclado { if let Some(a) = self.foco.and_then(|f| self.alvos.iter().find(|a| a.1 == f)).map(|a| a.0) { self.tela.contorno(area(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), if a.h < 40.0 { a.h / 2.0 + 3.0 } else { 14.0 }, t.destaque, 2.0); } }
    }

    fn tecla(&mut self, k: VIRTUAL_KEY, volta: bool, h: HWND) {
        self.teclado = true;
        let n = self.alvos.len();
        match k {
            VK_TAB if n > 0 => { let i = self.foco.and_then(|f| self.alvos.iter().position(|a| a.1 == f)); let i = match (i, volta) { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n }; self.foco = Some(self.alvos[i].1); }
            VK_SPACE | VK_RETURN => if let Some(f) = self.foco { self.fazer(f, h) },
            _ => {}
        }
    }
    fn pintar(&mut self, dc: HDC, w: i32, h: i32) {
        let (eu, fundo, escala) = (self as *mut Instalador, self.tema.fundo, self.escala);
        // O desenho so refaz os alvos; a Tela em si nao muda.
        let _ = unsafe { (*eu).tela.pintar(dc, w, h, escala, fundo, || (*eu).desenhar()) };
    }
}

pub fn abrir(remover: bool) -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let classe = w!("MacTask.Instalador");
        if let Ok(h) = FindWindowW(classe, None) { let _ = SetForegroundWindow(h); return Ok(()); }
        let eu = GetModuleHandleW(None)?;
        let icone = LoadIconW(Some(eu.into()), PCWSTR(1 as *const u16)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icone, hIconSm: icone, lpszClassName: classe, ..Default::default() });
        let j = Box::new(Instalador::novo(tema_claro(), remover, Lugares::daqui())?);
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), classe, w!("Instalador do MacTask"), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(eu.into()), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(j) as isize);
        let teste = da(h).is_some_and(|j| j.lugares.teste);
        vestir_janela(h, tema_claro());
        encaixar(h, true);
        // Nos testes, longe da tela.
        if teste { let _ = SetWindowPos(h, None, -20000, -20000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
        let _ = ShowWindow(h, if teste { SW_SHOWNOACTIVATE } else { SW_SHOW });
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        Ok(())
    }
}

unsafe fn da<'a>(h: HWND) -> Option<&'a mut Instalador> { unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Instalador).as_mut() } }

unsafe fn encaixar(h: HWND, centrar: bool) {
    unsafe {
        let Some(j) = da(h) else { return };
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        let (dpi, t) = (GetDpiForWindow(h), i.rcWork);
        let mut r = RECT::default();
        let _ = AdjustWindowRectExForDpi(&mut r, WS_CAPTION | WS_SYSMENU, false, WINDOW_EX_STYLE(0), dpi);
        j.escala = dpi as f32 / 96.0;
        let (w, a) = ((LARGURA * j.escala) as i32 + r.right - r.left, (ALTURA * j.escala) as i32 + r.bottom - r.top);
        let _ = SetWindowPos(h, None, t.left + (t.right - t.left - w) / 2, t.top + (t.bottom - t.top - a) / 2, w, a, SWP_NOZORDER | SWP_NOACTIVATE | if centrar { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOMOVE });
    }
}

fn vestir_janela(h: HWND, c: bool) {
    unsafe {
        let (escuro, fundo) = (windows::core::BOOL::from(!c), if c { 0xEFECECu32 } else { 0x201E1E });
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &fundo as *const _ as *const _, 4);
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == ESCOLHER {
            if let Some(p) = escolher_pasta(h) && let Some(j) = da(h) { j.pasta = j.lugares.ajeitar(p); let _ = InvalidateRect(Some(h), None, false); }
            return LRESULT(0);
        }
        let Some(j) = da(h) else { return DefWindowProcW(h, m, w, l) };
        let (x, y) = ((l.0 & 0xFFFF) as i16 as f32 / j.escala, (l.0 >> 16 & 0xFFFF) as i16 as f32 / j.escala);
        let redesenhar = || { let _ = InvalidateRect(Some(h), None, false); };
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                j.pintar(dc, r.right, r.bottom);
                let _ = EndPaint(h, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            PASSO => { (j.feito, j.texto) = *Box::from_raw(l.0 as *mut (f32, String)); redesenhar(); }
            ACABOU => { j.acabou(*Box::from_raw(l.0 as *mut Resultado)); redesenhar(); if !j.lugares.teste { let _ = SetForegroundWindow(h); } }
            WM_MOUSEMOVE => {
                let s = j.alvos.iter().find(|a| a.0.tem(x, y)).map(|a| a.1);
                if s != j.sobre { j.sobre = s; redesenhar(); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => { j.sobre = None; redesenhar(); }
            // As acoes que fecham a janela soltam o j: nada depois delas pode usa-lo.
            WM_LBUTTONUP => { j.teclado = false; if let Some(a) = j.alvos.iter().find(|a| a.0.tem(x, y)).map(|a| a.1) { redesenhar(); j.fazer(a, h); } }
            WM_KEYDOWN => { redesenhar(); if w.0 == VK_ESCAPE.0 as usize { if j.pagina != Pagina::Fazendo { let _ = DestroyWindow(h); } } else { j.tecla(VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_SHIFT.0 as i32) < 0, h); } }
            WM_CLOSE if j.pagina == Pagina::Fazendo => {} // no meio, sobraria um app pela metade
            WM_SETTINGCHANGE => { j.claro = tema_claro(); j.tema = tema(j.claro); vestir_janela(h, j.claro); redesenhar(); }
            WM_DPICHANGED => { encaixar(h, false); redesenhar(); }
            WM_DESTROY => { SetWindowLongPtrW(h, GWLP_USERDATA, 0); drop(Box::from_raw(j)); PostQuitMessage(0); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// As telas em BMP, sem abrir nada: inicio, instalado, opcoes, remover, fazendo, fim, erro.
pub fn foto(arquivo: &str, claro: bool, qual: &str) -> windows::core::Result<()> {
    let mut j = Instalador::novo(claro, false, Lugares::daqui())?;
    // Sempre o caminho de um computador qualquer.
    (j.pasta, j.instalado, j.removendo) = (r"C:\Users\Pessoa\AppData\Local\Programs\MacTask".into(), matches!(qual, "instalado" | "remover").then(PathBuf::new), qual == "remover");
    j.escala = 1.5;
    j.pagina = match qual { "opcoes" | "remover" => Pagina::Opcoes, "fazendo" => Pagina::Fazendo, "fim" | "erro" => Pagina::Fim, _ => Pagina::Inicio };
    if qual == "fazendo" { (j.feito, j.texto) = (0.3, "Copiando o app…".into()); }
    if qual == "erro" { j.acabou(Err("O MacTask ainda está aberto. Feche pelo ícone perto do relógio, em Sair, e tente de novo.".into())); }
    foto_bmp(arquivo, (LARGURA * 1.5) as i32, (ALTURA * 1.5) as i32, |dc, w, h| j.pintar(dc, w, h))
}
