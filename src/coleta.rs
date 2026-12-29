//! Mede fora da janela, para ela nunca travar. Minimizada, so o desempenho continua.
use crate::acoes::{Sessao, sessoes};
use crate::desempenho::*;
use crate::inicio::{self, Item};
use crate::processos::*;
use crate::servicos::{self, Servico};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::*;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NOVIDADE: u32 = WM_APP + 1;
/// CPU e memoria em porcentagem, para o icone perto do relogio.
pub const RESUMO: u32 = WM_APP + 5;
pub static RITMO: AtomicU32 = AtomicU32::new(1000);
pub static ESCONDIDA: AtomicBool = AtomicBool::new(false);
pub static PAGINA: AtomicUsize = AtomicUsize::new(0);

pub enum Pedido { Agora, Inicio }
#[derive(Clone, Default)]
pub struct Foto { pub procs: Vec<Proc>, pub recursos: Vec<Recurso>, pub gerais: Gerais, pub servicos: Option<Vec<Servico>>, pub inicio: Option<Arc<Vec<Item>>>, pub sessoes: Vec<Sessao> }

pub struct Coletor { l: Leitor, m: Option<Medidor>, v: Option<Vram>, tot: Totais, grupos: HashMap<String, String>, inicio: Option<Arc<Vec<Item>>>, foto: Foto }
impl Coletor {
    pub fn novo(elevado: bool) -> Coletor {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
        Coletor { l: Leitor::novo(elevado), m: None, v: None, tot: Totais { processos: 0, threads: 0, handles: 0, comprimida: 0 }, grupos: HashMap::new(), inicio: None, foto: Foto::default() }
    }
    pub fn abrir_medidor(&mut self) { let mut m = Medidor::novo(); m.abrir_gpu(); self.m = Some(m); self.v = Vram::nova(); }
    pub fn medir(&mut self, so_desempenho: bool) {
        let gpu = self.m.as_mut().map(|m| m.gpu_por_processo()).unwrap_or_default();
        if !so_desempenho { self.tot = self.l.medir(&gpu); if let Some(v) = &mut self.v { let v = v.ler(); for p in &mut self.l.lista { p.vram = v.get(&p.pid).copied().unwrap_or(0); } } self.foto.procs.clone_from(&self.l.lista); }
        if let Some(m) = &mut self.m { self.foto.recursos = m.medir(&self.tot); self.foto.gerais = m.gerais; }
        if so_desempenho { return; }
        let pagina = PAGINA.load(Relaxed);
        self.foto.servicos = (pagina == 5).then(|| servicos::listar(&mut self.grupos));
        if pagina == 2 && self.inicio.is_none() { self.inicio = Some(Arc::new(inicio::listar())); }
        self.foto.inicio = self.inicio.clone();
        if pagina == 3 { self.foto.sessoes = sessoes(); }
    }
    /// Um pouco mais de nomes e icones. Falso quando nao falta nada.
    pub fn completar(&mut self) -> bool { let r = self.l.completar(Duration::from_millis(80)); if r { self.foto.procs.clone_from(&self.l.lista); } r }
    pub fn foto(&self) -> Foto { self.foto.clone() }
}

fn mandar(alvo: isize, f: Foto) -> bool {
    let p = Box::into_raw(Box::new(f));
    unsafe { if PostMessageW(Some(HWND(alvo as *mut _)), NOVIDADE, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); return false; } }
    true
}

pub fn rodar(alvo: isize, pedidos: Receiver<Pedido>, elevado: bool) {
    let mut c = Coletor::novo(elevado);
    let mut volta = 0u32;
    let mut ultima = Instant::now();
    loop {
        let escondida = ESCONDIDA.load(Relaxed);
        c.medir(escondida);
        ultima = ultima.max(Instant::now());
        let g = c.foto.gerais;
        if volta > 1 && unsafe { PostMessageW(Some(HWND(alvo as *mut _)), RESUMO, WPARAM(g.cpu.round() as usize), LPARAM(g.mem.round() as isize)) }.is_err() { return; }
        if !escondida {
            if !mandar(alvo, c.foto()) { return; }
            while c.completar() { if !mandar(alvo, c.foto()) { return; } }
        }
        if volta == 0 { c.abrir_medidor(); }
        volta = volta.saturating_add(1);
        // As duas primeiras vem depressa: uso so existe entre duas leituras.
        let espera = if volta < 3 { 300 } else { RITMO.load(Relaxed) as u64 };
        let r = if espera == 0 { pedidos.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { pedidos.recv_timeout(Duration::from_millis(espera).saturating_sub(ultima.elapsed())) };
        match r {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(_) => {}
            Ok(p) => {
                for p in std::iter::once(p).chain(pedidos.try_iter()) { if let Pedido::Inicio = p { c.inicio = None; } }
                // Duas leituras coladas dariam um uso sem sentido.
                std::thread::sleep(Duration::from_millis(150).saturating_sub(ultima.elapsed()));
            }
        }
    }
}
