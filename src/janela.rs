//! A janela: o que esta na tela, o que cada clique e tecla faz, e as mensagens do Windows.
use crate::acoes::{self, *};
use crate::coleta::{self, *};
use crate::comum::*;
use crate::icones::Icone;
use crate::inicio;
use crate::processos::*;
use crate::servicos::{self, Ordem};
use crate::tela::*;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::*;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const PAGINAS: [&str; 7] = ["Processos", "Desempenho", "Inicialização", "Usuários", "Detalhes", "Serviços", "Ajustes"];
pub const PROCESSOS: usize = 0; pub const DESEMPENHO: usize = 1; pub const INICIO: usize = 2; pub const USUARIOS: usize = 3; pub const DETALHES: usize = 4; pub const SERVICOS: usize = 5; pub const AJUSTES: usize = 6;
pub const FAIXA: f32 = 52.0;
const RECADO: u32 = WM_APP + 2;
const BANDEJA: u32 = WM_APP + 3;
/// Fechar de verdade: o X so esconde.
pub const SAIR: u32 = WM_APP + 4;
const VRAM: u32 = WM_APP + 6;
const NC_SAIU: u32 = 0x02A2;
const SAIU: u32 = 0x02A3;

/// De quem e uma linha. Sobrevive a uma atualizacao, ao contrario da posicao dela.
#[derive(Clone, PartialEq, Debug)]
pub enum Quem { Titulo(&'static str), Grupo(u32), Proc(u32, i64), Inicio(inicio::Chave), Sessao(u32), Servico(String) }
#[derive(Clone, PartialEq, Debug)]
pub enum Cmd {
    Encerrar(Quem), Matar(Vec<(u32, i64)>), Arvore(Quem), Eficiencia(Quem, bool), Prioridade(Quem, u32), Afinidade(Quem), AplicarAfinidade((u32, i64)), Frente(isize),
    Detalhes(u32), IrServicos(u32), Local(String), Propriedades(String), Pesquisar(String), Copiar(String), Abrir(u32),
    Inicio(inicio::Chave, bool), Servico(String, Ordem), AppServicos, Desconectar(u32), Sair(u32), Confirmar(&'static str, Box<Cmd>),
    NovaTarefa, Admin, Ritmo(u32), Pagina(usize), Topo, Esconder, Agrupar, Sub(Vec<ItemMenu>), PorNucleo(bool), MenuPagina,
    LiberarRam, VerVram, LiberarVram, Junto, Fundo,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao { Pagina(usize), Coluna(usize), Linha(usize), Seta(usize), Chave(usize), Recurso(usize), Botao(usize), Busca, Limpar, Rolagem, Menu(usize), Fundo, Caixa(usize), Ocupante(usize), Sim, Nao }

#[derive(Clone, PartialEq, Debug)]
pub struct ItemMenu { pub texto: String, pub cmd: Option<Cmd>, pub marcado: bool, pub separa: bool }
pub struct Menu { pub x: f32, pub y: f32, pub itens: Vec<ItemMenu>, pub escolhido: Option<usize> }
pub struct Dialogo { pub titulo: String, pub texto: String, pub sim: &'static str, pub perigo: bool, pub cmd: Cmd, pub caixas: Option<(usize, usize)>, pub vram: Vec<Ocupante> }
#[derive(Clone, Default)]
pub struct Celula { pub texto: String, pub calor: f32 }
pub struct Linha { pub quem: Quem, pub nivel: u8, pub aberta: Option<bool>, pub icone: Option<Arc<Icone>>, pub celulas: Vec<Celula>, pub chave: Option<bool>, pub fraca: bool }
#[derive(Clone, Default)]
pub struct Lista { pub coluna: usize, pub desce: bool, pub rolagem: f32, pub escolhido: Option<Quem> }
/// O que mexe na janela so acontece depois de largar o estado: o Windows chama de volta no meio.
enum Depois { Executar, Propriedades(String), Minimizar, Maximizar, Fechar, Frente(isize), Topo(bool), Admin, Balao(String), MenuBandeja, Esconder, Mostrar, Dica(String), Sair }

pub struct Estado {
    pub tela: Rc<Tela>, pub tema: Tema, pub escala: f32, pub larg: f32, pub alt: f32, pub teste: bool, pub admin: bool, pub cheia: bool, pub ativa: bool,
    pub aj: Ajustes, pub pagina: usize, pub foto: Option<Foto>, pub listas: Vec<Lista>, pub abertos: HashSet<u32>, pub busca: String, pub na_busca: bool,
    pub linhas: Vec<Linha>, pub alvos: Vec<(Area, Acao)>, pub botoes: Vec<Cmd>, pub sobre: Option<Acao>, pub foco: Option<Acao>, pub teclado: bool,
    pub menu: Option<Menu>, pub dialogo: Option<Dialogo>, pub aviso: Option<(String, Instant)>, pub recurso: String, pub por_nucleo: bool, pub moldura: Option<u32>, pub area_lista: Area,
    pub junto: bool, dica: String, arrasto: Option<f32>, depois: Vec<Depois>, pedidos: Sender<Pedido>, h: isize,
}

pub fn item(texto: impl Into<String>, cmd: Cmd) -> ItemMenu { ItemMenu { texto: texto.into(), cmd: Some(cmd), marcado: false, separa: false } }

impl Estado {
    fn novo(pedidos: Sender<Pedido>, teste: bool, claro: bool, pagina: Option<usize>) -> windows::core::Result<Estado> {
        let aj = Ajustes::abrir(teste);
        let mut listas = vec![Lista::default(); 7];
        (listas[PROCESSOS].coluna, listas[PROCESSOS].desce) = (3, true);
        let pagina = pagina.filter(|p| *p < 7).unwrap_or(aj.pagina);
        Ok(Estado { tela: Rc::new(Tela::nova()?), tema: tema(claro), escala: 1.0, larg: 1100.0, alt: 720.0, teste, admin: elevado(), cheia: false, ativa: true, aj, pagina, foto: None, listas, abertos: HashSet::new(), busca: String::new(), na_busca: false,
            linhas: vec![], alvos: vec![], botoes: vec![], sobre: None, foco: None, teclado: false, menu: None, dialogo: None, aviso: None, recurso: "cpu".into(), por_nucleo: false, moldura: None, area_lista: Area::default(), junto: inicio::abre_junto(inicio::EU), dica: String::new(), arrasto: None, depois: vec![], pedidos, h: 0 })
    }
    fn hwnd(&self) -> HWND { HWND(self.h as *mut _) }
    pub fn lista(&self) -> &Lista { &self.listas[self.pagina] }
    pub fn escolhido(&self) -> Option<&Quem> { self.lista().escolhido.as_ref() }
    pub fn proc(&self, pid: u32) -> Option<&Proc> { self.foto.as_ref()?.procs.iter().find(|p| p.pid == pid) }
    pub fn avisar(&mut self, t: impl Into<String>) {
        let t: String = t.into();
        // Com a janela escondida, o recado sai perto do relogio.
        if self.h != 0 && ESCONDIDA.load(Relaxed) { self.depois.push(Depois::Balao(t)); return; }
        self.aviso = Some((t.into(), Instant::now())); if self.h != 0 { unsafe { SetTimer(Some(self.hwnd()), 1, 6000, None); } } }
    fn resultado(&mut self, r: Result<(), String>) { if let Err(e) = r { self.avisar(e); } let _ = self.pedidos.send(Pedido::Agora); }

    /// Trabalho demorado fora da janela; o resultado volta como recado.
    fn la_fora(&self, f: impl FnOnce() -> String + Send + 'static) {
        let (h, p) = (self.h, self.pedidos.clone());
        std::thread::spawn(move || {
            let b = Box::into_raw(Box::new(f()));
            unsafe { if PostMessageW(Some(HWND(h as *mut _)), RECADO, WPARAM(0), LPARAM(b as isize)).is_err() { drop(Box::from_raw(b)); } }
            let _ = p.send(Pedido::Agora);
        });
    }

    /// Os processos por tras de uma linha; o principal por ultimo.
    pub fn processos(&self, q: &Quem) -> Vec<(u32, i64)> {
        let Some(f) = &self.foto else { return vec![] };
        match q {
            Quem::Proc(p, c) => vec![(*p, *c)],
            Quem::Grupo(g) => { let mut v: Vec<_> = f.procs.iter().filter(|p| p.grupo == *g).map(|p| (p.pid, p.criado)).collect(); v.sort_by_key(|p| p.0 == *g); v }
            _ => vec![],
        }
    }
    pub fn principal(&self, q: &Quem) -> Option<&Proc> { match q { Quem::Proc(p, c) => self.proc(*p).filter(|x| x.criado == *c), Quem::Grupo(p) => self.proc(*p), _ => None } }
    fn arvore(&self, q: &Quem) -> Vec<(u32, i64)> {
        let Some(f) = &self.foto else { return vec![] };
        let mut v = self.processos(q);
        let mut i = 0;
        while i < v.len() { let (pid, criado) = v[i]; for p in &f.procs { if p.pai == pid && p.criado >= criado && p.pid > 4 && !v.contains(&(p.pid, p.criado)) { v.push((p.pid, p.criado)); } } i += 1; }
        v
    }

    pub fn ir(&mut self, p: usize) {
        if p != self.pagina { self.busca.clear(); self.na_busca = false; }
        self.pagina = p;
        PAGINA.store(p, Relaxed);
        self.montar();
        let _ = self.pedidos.send(Pedido::Agora);
    }
    fn mostrar(&mut self, q: Quem) {
        if let Some(i) = self.linhas.iter().position(|l| l.quem == q) {
            let (y, alto) = (i as f32 * self.altura_linha(), self.area_lista.h.max(200.0));
            let r = &mut self.listas[self.pagina].rolagem;
            if y < *r || y + 34.0 > *r + alto { *r = (y - alto / 2.0).max(0.0); }
        }
        self.listas[self.pagina].escolhido = Some(q);
    }
    fn guardar(&mut self) { self.aj.guardar(self.teste); }

    pub fn mandar(&mut self, c: Cmd) {
        self.menu = None;
        match c {
            Cmd::Encerrar(q) => {
                let ps = self.processos(&q);
                if ps.is_empty() { return; }
                let nome = self.principal(&q).map_or(String::new(), |p| p.descricao.clone());
                if ps.iter().any(|p| critico(*p)) {
                    self.dialogo = Some(Dialogo { titulo: format!("Encerrar {nome}?"), texto: "O Windows depende deste processo. Encerrar vai derrubar o sistema na hora, e o que não foi salvo se perde.".into(), sim: "Encerrar mesmo assim", perigo: true, cmd: Cmd::Matar(ps), caixas: None, vram: vec![] });
                } else { self.mandar(Cmd::Matar(ps)); }
            }
            Cmd::Matar(ps) => {
                let area_de_trabalho = ps.iter().any(|p| self.proc(p.0).is_some_and(|p| p.nome.eq_ignore_ascii_case("explorer.exe")));
                let r = encerrar(&ps);
                if area_de_trabalho && r.is_ok() {
                    // O Windows costuma reabrir sozinho; se nao, abrimos nos.
                    std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(2500)); if unsafe { GetShellWindow() }.is_invalid() { executar("explorer.exe", "", false); } });
                }
                self.resultado(r);
            }
            Cmd::Arvore(q) => {
                let ps = self.arvore(&q);
                let nome = self.principal(&q).map_or(String::new(), |p| p.descricao.clone());
                let perigo = ps.iter().any(|p| critico(*p));
                self.dialogo = Some(Dialogo { titulo: format!("Encerrar {nome} e o que ele abriu?"), texto: if perigo { "Há processos dos quais o Windows depende: o sistema vai cair na hora.".into() } else { format!("São {} processos. O que não foi salvo neles se perde.", ps.len()) }, sim: "Encerrar todos", perigo: true, cmd: Cmd::Matar(ps), caixas: None, vram: vec![] });
            }
            Cmd::Eficiencia(q, ligar) => { let r = eficiencia(&self.processos(&q), ligar); self.resultado(r); }
            Cmd::Prioridade(q, v) => { let r = self.processos(&q).iter().try_for_each(|p| mudar_prioridade(*p, v)); self.resultado(r); }
            Cmd::Afinidade(q) => if let Some(p) = self.principal(&q).map(|p| (p.pid, p.criado, p.descricao.clone())) {
                match afinidade((p.0, p.1)) {
                    Ok(m) => self.dialogo = Some(Dialogo { titulo: "Afinidade do processador".into(), texto: format!("Em quais núcleos {} pode rodar?", p.2), sim: "Aplicar", perigo: false, cmd: Cmd::AplicarAfinidade((p.0, p.1)), caixas: Some(m), vram: vec![] }),
                    Err(e) => self.avisar(e),
                }
            },
            Cmd::AplicarAfinidade(p) => if let Some((m, _)) = self.dialogo.as_ref().and_then(|d| d.caixas) { let r = mudar_afinidade(p, m); self.resultado(r); },
            Cmd::Frente(j) => self.depois.push(Depois::Frente(j)),
            Cmd::Detalhes(pid) => { self.ir(DETALHES); if let Some(c) = self.proc(pid).map(|p| p.criado) { self.mostrar(Quem::Proc(pid, c)); } }
            Cmd::IrServicos(pid) => { self.ir(SERVICOS); self.busca = pid.to_string(); self.montar(); }
            Cmd::Local(c) => abrir_local(&c),
            Cmd::Propriedades(c) => self.depois.push(Depois::Propriedades(c)),
            Cmd::Pesquisar(t) => pesquisar(&t),
            Cmd::Copiar(t) => copiar(self.hwnd(), &t),
            Cmd::Abrir(g) => { if !self.abertos.remove(&g) { self.abertos.insert(g); } self.montar(); }
            Cmd::Inicio(c, ligar) => { let r = inicio::mudar(&c, ligar); if let Err(e) = r { self.avisar(e); } let _ = self.pedidos.send(Pedido::Inicio); }
            Cmd::Servico(n, o) => {
                self.avisar(match o { Ordem::Iniciar => "Iniciando o serviço…", Ordem::Parar => "Parando o serviço…", Ordem::Reiniciar => "Reiniciando o serviço…" });
                self.la_fora(move || match servicos::mandar(&n, o) { Ok(()) => "Pronto.".to_string(), Err(e) => e });
            }
            Cmd::AppServicos => { executar("services.msc", "", false); }
            Cmd::Desconectar(id) => { let r = desconectar(id); self.resultado(r); }
            Cmd::Sair(id) => { let r = acoes::sair(id); self.resultado(r); }
            Cmd::Confirmar(t, c) => self.dialogo = Some(Dialogo { titulo: t.into(), texto: "Os programas dessa pessoa serão fechados, e o que não foi salvo se perde.".into(), sim: "Encerrar sessão", perigo: true, cmd: *c, caixas: None, vram: vec![] }),
            Cmd::NovaTarefa => self.depois.push(Depois::Executar),
            Cmd::Admin => self.depois.push(Depois::Admin),
            Cmd::Ritmo(r) => { self.aj.ritmo = r; RITMO.store(r, Relaxed); self.guardar(); let _ = self.pedidos.send(Pedido::Agora); }
            Cmd::Pagina(p) => { self.aj.pagina = p; self.guardar(); }
            Cmd::Topo => { self.aj.topo = !self.aj.topo; self.depois.push(Depois::Topo(self.aj.topo)); self.guardar(); }
            Cmd::Esconder => { self.aj.esconder = !self.aj.esconder; self.guardar(); }
            Cmd::Agrupar => { self.aj.agrupar = !self.aj.agrupar; self.guardar(); }
            Cmd::LiberarRam => {
                // Escondido, a lista guardada e antiga: pede uma nova, barata.
                let admin = self.admin;
                if !ESCONDIDA.load(Relaxed) { self.avisar("Liberando RAM…"); }
                self.la_fora(move || {
                    let mut l = Leitor::novo(admin);
                    l.medir(&Default::default());
                    let frente = da_frente();
                    let dono = l.lista.iter().find(|p| p.pid == frente).map_or(0, |p| p.grupo);
                    // Quem a pessoa esta usando agora fica em paz: tirar a memoria dele daria um engasgo.
                    liberar_ram(&l.lista.iter().filter(|p| p.pid > 4 && p.grupo != dono).map(|p| (p.pid, p.criado)).collect::<Vec<_>>(), admin)
                });
            }
            Cmd::VerVram => {
                let (h, admin) = (self.h, self.admin);
                self.depois.push(Depois::Mostrar);
                std::thread::spawn(move || {
                    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
                    let mut l = Leitor::novo(admin);
                    l.medir(&Default::default());
                    while l.completar(Duration::from_millis(400)) {}
                    let b = Box::into_raw(Box::new(quem_ocupa_vram(&l.lista)));
                    unsafe { if PostMessageW(Some(HWND(h as *mut _)), VRAM, WPARAM(0), LPARAM(b as isize)).is_err() { drop(Box::from_raw(b)); } }
                });
            }
            Cmd::LiberarVram => {
                let alvos: Vec<_> = self.dialogo.iter().flat_map(|d| &d.vram).filter(|o| o.marcado).flat_map(|o| o.alvos.clone()).collect();
                if !alvos.is_empty() { self.avisar("Liberando VRAM…"); self.la_fora(move || liberar_vram(&alvos)); }
            }
            Cmd::Junto => { let r = inicio::abrir_junto(inicio::EU, !self.junto); if let Err(e) = r { self.avisar(e); } self.junto = inicio::abre_junto(inicio::EU); let _ = self.pedidos.send(Pedido::Inicio); }
            Cmd::Fundo => { self.aj.fundo = !self.aj.fundo; self.guardar(); }
            Cmd::PorNucleo(s) => self.por_nucleo = s,
            Cmd::Sub(_) | Cmd::MenuPagina => {}
        }
    }

    pub fn fazer(&mut self, a: Acao, x: f32, y: f32) {
        if a != Acao::Busca && a != Acao::Limpar { self.na_busca = false; }
        match a {
            Acao::Pagina(p) => self.ir(p),
            Acao::Coluna(c) => { let numero = self.colunas()[c].numero; let l = &mut self.listas[self.pagina]; if l.coluna == c { l.desce = !l.desce; } else { l.coluna = c; l.desce = numero; } self.montar(); }
            Acao::Linha(i) => if let Some(q) = self.linhas.get(i).map(|l| l.quem.clone()) { if !matches!(q, Quem::Titulo(_)) { self.listas[self.pagina].escolhido = Some(q); } },
            Acao::Seta(i) => match self.linhas.get(i).map(|l| l.quem.clone()) { Some(Quem::Grupo(g)) => self.mandar(Cmd::Abrir(g)), Some(Quem::Sessao(s)) => self.mandar(Cmd::Abrir(sessao(s))), _ => {} },
            Acao::Chave(i) => if let Some(Linha { quem: Quem::Inicio(c), chave: Some(l), .. }) = self.linhas.get(i) { self.mandar(Cmd::Inicio(c.clone(), !l)); },
            Acao::Recurso(i) => if let Some(r) = self.foto.as_ref().and_then(|f| f.recursos.get(i)) { self.recurso = r.id.clone(); },
            Acao::Botao(i) => if let Some(c) = self.botoes.get(i).cloned() {
                if c == Cmd::MenuPagina { let itens = (0..6).map(|p| ItemMenu { marcado: self.aj.pagina == p, ..item(PAGINAS[p], Cmd::Pagina(p)) }).collect(); self.menu = Some(Menu { x, y, itens, escolhido: None }); } else { self.mandar(c); }
            },
            Acao::Busca => self.na_busca = true,
            Acao::Limpar => { self.busca.clear(); self.montar(); }
            Acao::Menu(i) => if let Some(c) = self.menu.as_ref().and_then(|m| m.itens.get(i)).and_then(|i| i.cmd.clone()) {
                if let Cmd::Sub(itens) = c { if let Some(m) = &mut self.menu { m.itens = itens; m.escolhido = None; } } else { self.mandar(c); }
            },
            Acao::Fundo => self.menu = None,
            Acao::Caixa(i) => if let Some((m, _)) = self.dialogo.as_mut().and_then(|d| d.caixas.as_mut()) { if *m ^ 1 << i != 0 { *m ^= 1 << i; } },
            Acao::Ocupante(i) => if let Some(o) = self.dialogo.as_mut().and_then(|d| d.vram.get_mut(i)) { o.marcado = !o.marcado; },
            Acao::Sim => if let Some(c) = self.dialogo.as_ref().map(|d| d.cmd.clone()) { self.mandar(c); self.dialogo = None; },
            Acao::Nao => self.dialogo = None,
            Acao::Rolagem => {}
        }
    }

    /// O menu do botao direito para a linha escolhida.
    pub fn menu_da_linha(&self) -> Vec<ItemMenu> {
        let Some(q) = self.escolhido().cloned() else { return vec![] };
        let mut v = vec![];
        let sep = |v: &mut Vec<ItemMenu>| if let Some(u) = v.last_mut() { u.separa = true; };
        match &q {
            Quem::Proc(..) | Quem::Grupo(_) => {
                let Some(p) = self.principal(&q) else { return v };
                let varios = self.processos(&q).len() > 1;
                if let (Quem::Grupo(g), true) = (&q, varios) { v.push(item(if self.abertos.contains(g) { "Recolher" } else { "Expandir" }, Cmd::Abrir(*g))); }
                if let Some(j) = p.janela { v.push(item("Trazer para a frente", Cmd::Frente(j))); }
                sep(&mut v);
                let protegido = p.pid <= 4;
                if !protegido {
                    v.push(item(if p.nome.eq_ignore_ascii_case("explorer.exe") { "Reiniciar" } else { "Encerrar tarefa" }, Cmd::Encerrar(q.clone())));
                    if matches!(q, Quem::Proc(..)) { v.push(item("Encerrar árvore de processos", Cmd::Arvore(q.clone()))); }
                    v.push(ItemMenu { marcado: p.eficiente, ..item("Modo de eficiência", Cmd::Eficiencia(q.clone(), !p.eficiente)) });
                    if matches!(q, Quem::Proc(..)) || !varios {
                        let atual = prioridade((p.pid, p.criado));
                        let mut sub: Vec<_> = PRIORIDADES.iter().map(|(n, x)| ItemMenu { marcado: *x == atual, ..item(*n, Cmd::Prioridade(q.clone(), *x)) }).collect();
                        sub.insert(0, ItemMenu { texto: "Prioridade".into(), cmd: None, marcado: false, separa: true });
                        v.push(item("Prioridade", Cmd::Sub(sub)));
                        v.push(item("Afinidade…", Cmd::Afinidade(q.clone())));
                    }
                    sep(&mut v);
                }
                if self.pagina != DETALHES { v.push(item("Ir para detalhes", Cmd::Detalhes(p.pid))); }
                if p.nome.eq_ignore_ascii_case("svchost.exe") { v.push(item("Ir para serviços", Cmd::IrServicos(p.pid))); }
                if !p.caminho.is_empty() { v.push(item("Abrir local do arquivo", Cmd::Local(p.caminho.to_string()))); v.push(item("Copiar caminho", Cmd::Copiar(p.caminho.to_string()))); }
                v.push(item("Pesquisar na internet", Cmd::Pesquisar(format!("{} {}", p.nome, p.descricao))));
                if !p.caminho.is_empty() { v.push(item("Propriedades", Cmd::Propriedades(p.caminho.to_string()))); }
            }
            Quem::Inicio(c) => if let Some(i) = self.foto.as_ref().and_then(|f| f.inicio.as_ref()).and_then(|v| v.iter().find(|i| i.chave == *c)) {
                v.push(item(if i.ligado { "Desativar" } else { "Ativar" }, Cmd::Inicio(c.clone(), !i.ligado)));
                sep(&mut v);
                if !i.caminho.is_empty() { v.push(item("Abrir local do arquivo", Cmd::Local(i.caminho.clone()))); }
                v.push(item("Pesquisar na internet", Cmd::Pesquisar(format!("{} {}", i.nome, i.empresa))));
                if !i.caminho.is_empty() { v.push(item("Propriedades", Cmd::Propriedades(i.caminho.clone()))); }
            },
            Quem::Sessao(s) => {
                v.push(item(if self.abertos.contains(&sessao(*s)) { "Recolher" } else { "Expandir" }, Cmd::Abrir(sessao(*s))));
                v.push(item("Desconectar", Cmd::Desconectar(*s)));
                v.push(item("Encerrar sessão…", Cmd::Confirmar("Encerrar esta sessão?", Box::new(Cmd::Sair(*s)))));
            }
            Quem::Servico(n) => if let Some(s) = self.foto.as_ref().and_then(|f| f.servicos.as_ref()).and_then(|v| v.iter().find(|s| s.nome == *n)) {
                if s.estado == 1 { v.push(item("Iniciar", Cmd::Servico(n.clone(), Ordem::Iniciar))); }
                if s.estado == 4 { v.push(item("Parar", Cmd::Servico(n.clone(), Ordem::Parar))); v.push(item("Reiniciar", Cmd::Servico(n.clone(), Ordem::Reiniciar))); }
                sep(&mut v);
                if s.pid != 0 { v.push(item("Ir para detalhes", Cmd::Detalhes(s.pid))); }
                v.push(item("Abrir Serviços do Windows", Cmd::AppServicos));
                v.push(item("Pesquisar na internet", Cmd::Pesquisar(format!("{} {}", s.nome, s.titulo))));
            },
            Quem::Titulo(_) => {}
        }
        v
    }

    /// Refaz os alvos em uma folha de um ponto: depois de fechar um menu, para saber o que ha embaixo dele.
    fn desenhar_alvos(&mut self) {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let b = CreateBitmap(1, 1, 1, 32, None);
            let antes = SelectObject(dc, b.into());
            pintar(self, dc, 1, 1);
            SelectObject(dc, antes);
            let _ = DeleteObject(b.into());
            let _ = DeleteDC(dc);
        }
    }
    fn achar(&self, x: f32, y: f32) -> Option<Acao> { self.alvos.iter().rev().find(|a| a.0.tem(x, y)).map(|a| a.1) }

    fn rolar(&mut self, d: f32) {
        let max = (self.linhas.len() as f32 * self.altura_linha() - self.area_lista.h).max(0.0);
        let r = &mut self.listas[self.pagina].rolagem;
        *r = (*r + d).clamp(0.0, max);
    }
    fn arrastar(&mut self, y: f32) {
        let Some(pega) = self.arrasto else { return };
        let (a, todo) = (self.area_lista, self.linhas.len() as f32 * self.altura_linha());
        let polegar = (a.h * a.h / todo.max(1.0)).max(28.0);
        self.listas[self.pagina].rolagem = 0.0;
        self.rolar((y - pega - a.y) / (a.h - polegar).max(1.0) * (todo - a.h).max(0.0));
    }

    fn andar(&mut self, passo: i32) {
        let n = self.linhas.len() as i32;
        let Some(mut i) = (match self.escolhido().and_then(|q| self.linhas.iter().position(|l| l.quem == *q)) { Some(i) => Some(i as i32 + passo), None => Some(0) }) else { return };
        i = i.clamp(0, (n - 1).max(0));
        let d = if passo < 0 { -1 } else { 1 };
        while i >= 0 && i < n && matches!(self.linhas[i as usize].quem, Quem::Titulo(_)) { i += d; }
        if i < 0 || i >= n { return; }
        self.listas[self.pagina].escolhido = Some(self.linhas[i as usize].quem.clone());
        let (y, alto) = (i as f32 * self.altura_linha(), self.altura_linha());
        let r = self.lista().rolagem;
        if y < r { self.rolar(y - r); } else if y + alto > r + self.area_lista.h { self.rolar(y + alto - r - self.area_lista.h); }
    }

    /// Tab passa pelos botoes, setas andam na lista, Delete encerra.
    fn tecla(&mut self, k: VIRTUAL_KEY, shift: bool, ctrl: bool) -> bool {
        self.teclado = true;
        if self.dialogo.is_some() { match k { VK_ESCAPE => self.dialogo = None, VK_RETURN if self.dialogo.as_ref().is_some_and(|d| !d.perigo) => self.fazer(Acao::Sim, 0.0, 0.0), VK_TAB => self.tab(shift), VK_SPACE | VK_RETURN => if let Some(f) = self.foco { self.fazer(f, 0.0, 0.0) }, _ => return false } return true; }
        if let Some(m) = &mut self.menu {
            let n = m.itens.len();
            match k {
                VK_ESCAPE | VK_LEFT => self.menu = None,
                VK_UP | VK_DOWN if n > 0 => for _ in 0..n { m.escolhido = Some(match (m.escolhido, k == VK_DOWN) { (None, true) => 0, (None, false) => n - 1, (Some(i), true) => (i + 1) % n, (Some(i), false) => (i + n - 1) % n }); if m.itens[m.escolhido.unwrap()].cmd.is_some() { break; } },
                VK_RETURN | VK_SPACE | VK_RIGHT => if let Some(i) = m.escolhido { self.fazer(Acao::Menu(i), 0.0, 0.0); },
                _ => return false,
            }
            return true;
        }
        if ctrl {
            match k {
                VK_F if self.tem_busca() => self.na_busca = true,
                VK_V if self.na_busca => { self.busca += &colar(self.hwnd()); self.montar(); }
                VK_TAB => self.ir((self.pagina + if shift { 6 } else { 1 }) % 7),
                VK_N => self.mandar(Cmd::NovaTarefa),
                k if (VK_1.0..=VK_7.0).contains(&k.0) => self.ir((k.0 - VK_1.0) as usize),
                _ => return false,
            }
            return true;
        }
        match k {
            VK_ESCAPE => { if self.busca.is_empty() { self.na_busca = false; } self.busca.clear(); self.montar(); }
            VK_F5 => { let _ = self.pedidos.send(Pedido::Agora); }
            VK_TAB => self.tab(shift),
            VK_UP | VK_DOWN if self.pagina == DESEMPENHO => { let Some(f) = &self.foto else { return false }; let i = f.recursos.iter().position(|r| r.id == self.recurso).unwrap_or(0) as i32 + if k == VK_UP { -1 } else { 1 }; if let Some(r) = usize::try_from(i).ok().and_then(|i| f.recursos.get(i)) { self.recurso = r.id.clone(); } }
            VK_UP => self.andar(-1), VK_DOWN => self.andar(1), VK_PRIOR => self.andar(-12), VK_NEXT => self.andar(12), VK_HOME if !self.na_busca => self.andar(-100000), VK_END if !self.na_busca => self.andar(100000),
            VK_DELETE if !self.na_busca && [PROCESSOS, USUARIOS, DETALHES].contains(&self.pagina) => { let Some(q) = self.escolhido().cloned() else { return false }; self.mandar(Cmd::Encerrar(q)); }
            VK_LEFT | VK_RIGHT if !self.na_busca => { let g = match self.escolhido() { Some(Quem::Grupo(g)) => *g, Some(Quem::Sessao(s)) => sessao(*s), _ => return false }; if self.abertos.contains(&g) == (k == VK_LEFT) { self.mandar(Cmd::Abrir(g)); } }
            VK_APPS => { let Some(i) = self.escolhido().and_then(|q| self.linhas.iter().position(|l| l.quem == *q)) else { return false }; let (a, r) = (self.area_lista, self.lista().rolagem); let itens = self.menu_da_linha(); self.menu = Some(Menu { x: a.x + 60.0, y: a.y + (i + 1) as f32 * self.altura_linha() - r, itens, escolhido: None }); }
            VK_SPACE | VK_RETURN if !self.na_busca => { let Some(f) = self.foco else { return false }; let a = self.alvos.iter().find(|a| a.1 == f).map(|a| a.0).unwrap_or_default(); self.fazer(f, a.x, a.y + a.h); }
            _ => return false,
        }
        true
    }
    fn tab(&mut self, volta: bool) {
        let v: Vec<Acao> = self.alvos.iter().map(|a| a.1).filter(|a| if self.dialogo.is_some() { matches!(a, Acao::Sim | Acao::Nao | Acao::Caixa(_) | Acao::Ocupante(_)) } else { matches!(a, Acao::Pagina(_) | Acao::Botao(_) | Acao::Busca | Acao::Coluna(_) | Acao::Recurso(_)) }).collect();
        if v.is_empty() { return; }
        let n = v.len();
        let i = match (self.foco.and_then(|f| v.iter().position(|a| *a == f)), volta) { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n };
        self.foco = Some(v[i]);
        self.na_busca = v[i] == Acao::Busca;
    }
    fn letra(&mut self, c: char) {
        if self.menu.is_some() || self.dialogo.is_some() || !self.tem_busca() { return; }
        // Digitar com a lista na frente ja procura.
        if c == '\u{8}' { if self.na_busca { self.busca.pop(); } } else if !c.is_control() && (self.na_busca || (c != ' ' && self.foco.is_none())) { self.na_busca = true; self.busca.push(c); } else { return; }
        self.montar();
    }

    /// Minimizar, maximizar e fechar, na ordem do Windows.
    pub fn botao_moldura(&self, x: f32, y: f32) -> Option<u32> {
        if !(0.0..32.0).contains(&y) || x < self.larg - 138.0 || x >= self.larg { return None; }
        Some([HTMINBUTTON, HTMAXBUTTON, HTCLOSE][((x - self.larg + 138.0) / 46.0) as usize % 3])
    }
}
/// Sessoes e grupos dividem o mesmo conjunto de abertos; numeros de processo nunca chegam aqui.
pub fn sessao(s: u32) -> u32 { s | 0x8000_0000 }

pub fn abrir(teste: bool, fora: bool, pagina: Option<usize>, trocar: bool, fundo: bool) -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let classe = if teste { w!("MacTask.Teste") } else { w!("MacTask") };
        if let Ok(h) = FindWindowW(classe, None) {
            if fundo { return Ok(()); }
            let mut dono = 0;
            GetWindowThreadProcessId(h, Some(&mut dono));
            let _ = AllowSetForegroundWindow(dono);
            if !trocar { let _ = PostMessageW(Some(h), BANDEJA, WPARAM(0), LPARAM(WM_LBUTTONUP as isize)); let _ = SetForegroundWindow(h); return Ok(()); }
            let _ = PostMessageW(Some(h), SAIR, WPARAM(0), LPARAM(0));
            for _ in 0..30 { if !IsWindow(Some(h)).as_bool() { break; } std::thread::sleep(Duration::from_millis(50)); }
        }
        let admin = elevado();
        if admin { ver_tudo(); }
        let eu = GetModuleHandleW(None)?;
        let icone = LoadIconW(Some(eu.into()), PCWSTR(1 as *const u16)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icone, hIconSm: icone, lpszClassName: classe, ..Default::default() });
        let (manda, recebe) = channel();
        let mut j = Box::new(Estado::novo(manda, teste, tema_claro(), pagina)?);
        RITMO.store(j.aj.ritmo, Relaxed);
        PAGINA.store(j.pagina, Relaxed);
        // Na primeira vez entra na inicializacao; depois vale o que a pessoa escolher.
        if !teste {
            if !j.aj.estreou { j.aj.estreou = inicio::abrir_junto(inicio::EU, true).is_ok(); j.junto = j.aj.estreou; j.guardar(); }
            // O programa pode ter mudado de pasta.
            else if j.junto { let _ = inicio::abrir_junto(inicio::EU, true); }
        }
        let topo = j.aj.topo;
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), classe, w!("MacTask"), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(eu.into()), None)?;
        j.h = h.0 as isize;
        SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(j) as isize);
        vestir(h);
        centrar(h, fora);
        if topo { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        // Sem isto, aberto como administrador, nao ouviria o Explorer nem uma segunda copia.
        for m in [BANDEJA, SAIR, barra_nova()] { let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None); }
        menus_escuros();
        icone_da_bandeja(h, NIM_ADD, "MacTask", None);
        ESCONDIDA.store(fundo, Relaxed);
        if !fundo { let _ = ShowWindow(h, if fora { SW_SHOWNOACTIVATE } else { SW_SHOW }); }
        let alvo = h.0 as isize;
        std::thread::spawn(move || coleta::rodar(alvo, recebe, admin));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        Ok(())
    }
}

unsafe fn vestir(h: HWND) {
    unsafe {
        let c = tema_claro();
        if let Some(j) = da(h) { j.tema = tema(c); }
        let escuro = windows::core::BOOL::from(!c);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, 4);
    }
}
unsafe fn centrar(h: HWND, fora: bool) {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut i);
        let (e, t) = (GetDpiForWindow(h) as f32 / 96.0, i.rcWork);
        let (w, a) = (((1100.0 * e) as i32).min(t.right - t.left - 24), ((720.0 * e) as i32).min(t.bottom - t.top - 24));
        let (x, y) = if fora { (-20000, -20000) } else { (t.left + (t.right - t.left - w) / 2, t.top + (t.bottom - t.top - a) / 2) };
        let _ = SetWindowPos(h, None, x, y, w, a, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

unsafe fn da<'a>(h: HWND) -> Option<&'a mut Estado> { unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Estado).as_mut() } }

unsafe fn icone_da_bandeja(h: HWND, o_que: NOTIFY_ICON_MESSAGE, dica: &str, balao: Option<&str>) {
    unsafe {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: BANDEJA, ..Default::default() };
        if let Ok(eu) = GetModuleHandleW(None) { n.hIcon = LoadIconW(Some(eu.into()), PCWSTR(1 as *const u16)).unwrap_or_default(); }
        // Sempre sobra o zero do fim.
        let por = |d: &mut [u16], t: &str| for (d, c) in d.iter_mut().rev().skip(1).rev().zip(t.encode_utf16()) { *d = c; };
        por(&mut n.szTip, dica);
        if let Some(b) = balao { n.uFlags |= NIF_INFO; n.dwInfoFlags = NIIF_USER | NIIF_NOSOUND; por(&mut n.szInfoTitle, "MacTask"); por(&mut n.szInfo, b); }
        let _ = Shell_NotifyIconW(o_que, &n);
    }
}
/// O Explorer avisa quando a barra de tarefas renasce: os icones precisam ser postos de novo.
fn barra_nova() -> u32 { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }) }
/// Menus do Windows seguindo o tema. Sem nome oficial: se faltar, ficam claros.
fn menus_escuros() {
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        let Ok(d) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        if let Some(f) = GetProcAddress(d, windows::core::PCSTR(135 as *const u8)) { let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f); f(1); }
    }
}
/// O menu do icone perto do relogio.
unsafe fn menu_da_bandeja(h: HWND) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        for (i, t) in [w!("Abrir o MacTask"), PCWSTR::null(), w!("Liberar RAM"), w!("Liberar VRAM…"), PCWSTR::null(), w!("Sair")].into_iter().enumerate() { let _ = AppendMenuW(m, if t.is_null() { MF_SEPARATOR } else { MF_STRING }, i + 1, t); }
        let _ = SetMenuDefaultItem(m, 1, 0);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Sem a frente, o menu nao fecharia ao clicar fora.
        let _ = SetForegroundWindow(h);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
        let _ = DestroyMenu(m);
        match r.0 { 1 => mostrar(h), 3 | 4 => { if let Some(j) = da(h) { j.mandar(if r.0 == 3 { Cmd::LiberarRam } else { Cmd::VerVram }); } } 6 => { let _ = PostMessageW(Some(h), SAIR, WPARAM(0), LPARAM(0)); } _ => {} }
    }
}
unsafe fn mostrar(h: HWND) { unsafe { let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW }); let _ = SetForegroundWindow(h); } }

unsafe fn cumprir(h: HWND) {
    unsafe {
        while let Some(d) = da(h).and_then(|j| if j.depois.is_empty() { None } else { Some(j.depois.remove(0)) }) {
            match d {
                Depois::Executar => nova_tarefa(h),
                Depois::Propriedades(c) => propriedades(h, &c),
                Depois::Minimizar => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Depois::Maximizar => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Depois::Fechar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                Depois::Frente(j) => { let j = HWND(j as *mut _); if IsIconic(j).as_bool() { let _ = ShowWindowAsync(j, SW_RESTORE); } let _ = SetForegroundWindow(j); }
                Depois::Topo(t) => { let _ = SetWindowPos(h, Some(if t { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); }
                Depois::Balao(t) => { let d = da(h).map(|j| j.dica.clone()).unwrap_or_default(); icone_da_bandeja(h, NIM_MODIFY, &d, Some(&t)); }
                Depois::Dica(d) => icone_da_bandeja(h, NIM_MODIFY, &d, None),
                Depois::Sair => { let _ = DestroyWindow(h); return; }
                Depois::MenuBandeja => menu_da_bandeja(h),
                Depois::Esconder => { let _ = ShowWindow(h, SW_HIDE); }
                Depois::Mostrar => mostrar(h),
                Depois::Admin => { let p = da(h).map_or(0, |j| j.pagina); executar(&std::env::current_exe().unwrap_or_default().to_string_lossy(), &format!("--trocar {p}"), true); }
            }
        }
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        // A janela toda e nossa: some a barra de titulo, ficam a sombra, os cantos e as bordas.
        if m == WM_NCCALCSIZE && w.0 != 0 {
            let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
            let topo = p.rgrc[0].top;
            let r = DefWindowProcW(h, m, w, l);
            let dpi = GetDpiForWindow(h);
            p.rgrc[0].top = topo + if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) } else { 0 };
            return r;
        }
        let r = tratar(h, m, w, l);
        cumprir(h);
        r.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
    }
}

/// None deixa a mensagem para o Windows, ja sem o estado emprestado.
unsafe fn tratar(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    unsafe {
        let j = da(h)?;
        let (px, py) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
        let (x, y) = (px as f32 / j.escala, py as f32 / j.escala);
        let na_tela = || { let mut p = POINT { x: px, y: py }; let _ = ScreenToClient(h, &mut p); (p.x as f32 / j.escala, p.y as f32 / j.escala) };
        let redesenhar = || { let _ = InvalidateRect(Some(h), None, false); };
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                if r.right > 0 { pintar(j, dc, r.right, r.bottom); }
                let _ = EndPaint(h, &p);
            }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            NOVIDADE => {
                j.foto = Some(*Box::from_raw(l.0 as *mut Foto));
                if j.aviso.as_ref().is_some_and(|a| a.1.elapsed() > Duration::from_secs(6)) { j.aviso = None; }
                j.montar();
                redesenhar();
            }
            VRAM => {
                let v = *Box::from_raw(l.0 as *mut Vec<Ocupante>);
                if v.is_empty() { j.avisar("Nada a liberar: só o Windows está usando a placa, ou os programas acabaram de reiniciar o vídeo."); }
                else { j.menu = None; j.dialogo = Some(Dialogo { titulo: "Liberar VRAM".into(), texto: "Marque de quem tirar. Navegadores reabrem só o vídeo e as abas ficam: a tela deles pisca. Os outros são fechados, então salve antes.".into(), sim: "Liberar", perigo: false, cmd: Cmd::LiberarVram, caixas: None, vram: v }); }
                redesenhar();
            }
            RESUMO => { let d = format!("MacTask\nCPU {}%  ·  RAM {}%", w.0, l.0); if d != j.dica { j.dica = d.clone(); j.depois.push(Depois::Dica(d)); } }
            WM_CLOSE if j.aj.fundo => {
                j.menu = None;
                j.dialogo = None;
                if !j.aj.avisado { j.aj.avisado = true; j.guardar(); j.depois.push(Depois::Balao("Continuo aqui, perto do relógio. Para fechar de vez: botão direito, Sair.".into())); }
                j.depois.insert(0, Depois::Esconder);
            }
            SAIR => j.depois.push(Depois::Sair),
            // l zero: foi alguem que pediu, e nao a janela de cima minimizando.
            WM_SHOWWINDOW => { if l.0 == 0 { ESCONDIDA.store(w.0 == 0, Relaxed); if w.0 != 0 { let _ = j.pedidos.send(Pedido::Agora); } } return None; }
            RECADO => { let t = *Box::from_raw(l.0 as *mut String); j.avisar(t); redesenhar(); }
            WM_TIMER => { let _ = KillTimer(Some(h), 1); j.aviso = None; redesenhar(); }
            WM_NCHITTEST => {
                let r = DefWindowProcW(h, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let (x, y) = na_tela();
                if j.dialogo.is_none() && j.menu.is_none() { if let Some(b) = j.botao_moldura(x, y) { return Some(LRESULT(b as isize)); } }
                if !IsZoomed(h).as_bool() && y < 5.0 { return Some(LRESULT(HTTOP as isize)); }
                return Some(LRESULT(if y < FAIXA && j.achar(x, y).is_none() { HTCAPTION } else { HTCLIENT } as isize));
            }
            WM_NCMOUSEMOVE => {
                let b = Some(w.0 as u32).filter(|b| [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].contains(b));
                if b != j.moldura || j.sobre.is_some() { j.moldura = b; j.sobre = None; redesenhar(); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                return None;
            }
            NC_SAIU => { j.moldura = None; redesenhar(); }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].contains(&(w.0 as u32)) => {}
            WM_NCLBUTTONUP => match w.0 as u32 { HTMINBUTTON => j.depois.push(Depois::Minimizar), HTMAXBUTTON => j.depois.push(Depois::Maximizar), HTCLOSE => j.depois.push(Depois::Fechar), _ => return None },
            WM_MOUSEMOVE => {
                if j.arrasto.is_some() { j.arrastar(y); redesenhar(); return Some(LRESULT(0)); }
                let s = j.achar(x, y);
                if let (Some(Acao::Menu(i)), Some(m)) = (s, &mut j.menu) { m.escolhido = Some(i); }
                if s != j.sobre || j.moldura.is_some() { j.sobre = s; j.moldura = None; redesenhar(); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            SAIU => { j.sobre = None; redesenhar(); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN => {
                j.teclado = false;
                j.foco = None;
                let a = j.achar(x, y);
                if m == WM_RBUTTONDOWN {
                    let i = match a { Some(Acao::Linha(i) | Acao::Seta(i) | Acao::Chave(i)) => i, Some(Acao::Fundo) => { j.menu = None; j.desenhar_alvos(); match j.achar(x, y) { Some(Acao::Linha(i) | Acao::Seta(i)) => i, _ => { redesenhar(); return Some(LRESULT(0)); } } } _ => return Some(LRESULT(0)) };
                    j.fazer(Acao::Linha(i), x, y);
                    if matches!(j.linhas.get(i), Some(l) if !matches!(l.quem, Quem::Titulo(_))) { let itens = j.menu_da_linha(); if !itens.is_empty() { j.menu = Some(Menu { x, y, itens, escolhido: None }); } }
                } else if a == Some(Acao::Rolagem) {
                    let a = j.polegar();
                    j.arrasto = Some(if a.tem(a.x + 1.0, y) { y - a.y } else { a.h / 2.0 });
                    SetCapture(h);
                    j.arrastar(y);
                } else if let (Some(Acao::Linha(i)), true) = (a, m == WM_LBUTTONDBLCLK) { j.fazer(Acao::Seta(i), x, y); }
                else if let Some(a) = a { j.fazer(a, x, y); } else { j.na_busca = false; }
                redesenhar();
            }
            WM_LBUTTONUP if j.arrasto.is_some() => { j.arrasto = None; let _ = ReleaseCapture(); redesenhar(); }
            WM_CAPTURECHANGED => j.arrasto = None,
            WM_MOUSEWHEEL => if j.menu.is_none() && j.dialogo.is_none() { j.rolar(-((w.0 >> 16 & 0xFFFF) as i16 as f32) / 120.0 * 96.0); j.sobre = None; redesenhar(); },
            WM_KEYDOWN => { if !j.tecla(VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_CONTROL.0 as i32) < 0) { return None; } redesenhar(); }
            WM_CHAR => { if let Some(c) = char::from_u32(w.0 as u32).filter(|_| GetKeyState(VK_CONTROL.0 as i32) >= 0 || GetKeyState(VK_MENU.0 as i32) < 0) { j.letra(c); redesenhar(); } }
            WM_ACTIVATE => { j.ativa = w.0 & 0xFFFF != 0; if !j.ativa { j.menu = None; } redesenhar(); return None; }
            WM_GETMINMAXINFO => { let i = &mut *(l.0 as *mut MINMAXINFO); let e = GetDpiForWindow(h) as f32 / 96.0; i.ptMinTrackSize = POINT { x: (900.0 * e) as i32, y: (560.0 * e) as i32 }; }
            WM_SIZE => {
                let mini = w.0 == SIZE_MINIMIZED as usize;
                if IsWindowVisible(h).as_bool() && ESCONDIDA.swap(mini, Relaxed) && !mini { let _ = j.pedidos.send(Pedido::Agora); }
                j.cheia = w.0 == SIZE_MAXIMIZED as usize;
                if mini { if j.aj.esconder { j.depois.push(Depois::Esconder); } } else { j.escala = GetDpiForWindow(h) as f32 / 96.0; (j.larg, j.alt) = (x_de(px, j.escala), x_de(py, j.escala)); j.menu = None; j.rolar(0.0); }
                redesenhar();
            }
            // Clique no icone da bandeja, ou o app aberto de novo.
            BANDEJA => match l.0 as u32 { WM_LBUTTONUP => j.depois.push(Depois::Mostrar), WM_RBUTTONUP => j.depois.push(Depois::MenuBandeja), _ => {} },
            m if m == barra_nova() => { let d = j.dica.clone(); icone_da_bandeja(h, NIM_ADD, &d, None); }
            WM_SETTINGCHANGE => { vestir(h); redesenhar(); return None; }
            WM_DPICHANGED => { let r = *(l.0 as *const RECT); j.escala = (w.0 & 0xFFFF) as f32 / 96.0; let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
            WM_DESTROY => { icone_da_bandeja(h, NIM_DELETE, "", None); let p = j as *mut Estado; SetWindowLongPtrW(h, GWLP_USERDATA, 0); drop(Box::from_raw(p)); PostQuitMessage(0); }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
fn x_de(p: i32, e: f32) -> f32 { p as u16 as f32 / e }

unsafe fn pintar(j: &mut Estado, dc: HDC, w: i32, h: i32) {
    let (t, fundo, escala) = (j.tela.clone(), j.tema.fundo, j.escala);
    let _ = t.pintar(dc, w, h, escala, fundo, || j.desenhar());
}

/// Fotos das paginas para conferir o desenho sem abrir nada na tela: --foto pasta tema [pagina[+menu|+busca|+nucleos|+dialogo]]...
pub fn foto(pasta: &str, claro: bool, paginas: &[&str]) -> windows::core::Result<()> {
    unsafe {
        let mut c = Coletor::novo(false);
        c.medir(false);
        c.abrir_medidor();
        let n = if paginas.iter().any(|p| p.starts_with('1')) { 20 } else { 3 };
        for i in 0..n { std::thread::sleep(Duration::from_millis(250)); if i == n - 1 { PAGINA.store(2, Relaxed); c.medir(false); while c.completar() {} PAGINA.store(3, Relaxed); std::thread::sleep(Duration::from_millis(300)); c.medir(false); PAGINA.store(5, Relaxed); std::thread::sleep(Duration::from_millis(300)); } c.medir(false); }
        let dados = c.foto();
        for nome in paginas {
            let (p, extra) = nome.split_once('+').unwrap_or((nome, ""));
            let (manda, _recebe) = channel();
            let mut j = Estado::novo(manda, true, claro, p.parse().ok())?;
            j.escala = 1.25;
            j.foto = Some(dados.clone());
            if let Some(id) = extra.strip_prefix("r=") { j.recurso = id.into(); }
            j.por_nucleo = extra == "nucleos";
            if extra == "estreita" { (j.larg, j.alt) = (900.0, 560.0); }
            if extra == "busca" { j.busca = "chrome".into(); j.na_busca = true; }
            j.montar();
            j.desenhar_alvos();
            if extra != "vazio" { let q = j.linhas.iter().find(|l| !matches!(l.quem, Quem::Titulo(_))).map(|l| l.quem.clone()); if let Some(Quem::Grupo(g)) = q { j.abertos.insert(g); } if let Some(Quem::Sessao(s)) = q { j.abertos.insert(sessao(s)); } j.listas[j.pagina].escolhido = q; j.montar(); }
            if extra == "menu" { let itens = j.menu_da_linha(); j.menu = Some(Menu { x: 420.0, y: 170.0, itens, escolhido: Some(2) }); }
            if extra == "dialogo" { j.dialogo = Some(Dialogo { titulo: "Afinidade do processador".into(), texto: "Em quais núcleos o programa pode rodar?".into(), sim: "Aplicar", perigo: false, cmd: Cmd::Topo, caixas: Some((0xFF0F, 0xFFFF)), vram: vec![] }); }
            if extra == "vram" { let v = vec![Ocupante { nome: "Jogo de exemplo".into(), bytes: 3 << 30, alvos: vec![], renasce: false, marcado: false }, Ocupante { nome: "Google Chrome".into(), bytes: 620 << 20, alvos: vec![], renasce: true, marcado: true }, Ocupante { nome: "Claude".into(), bytes: 210 << 20, alvos: vec![], renasce: true, marcado: true }]; j.dialogo = Some(Dialogo { titulo: "Liberar VRAM".into(), texto: "Marque de quem tirar. Navegadores reabrem só o vídeo e as abas ficam: a tela deles pisca. Os outros são fechados, então salve antes.".into(), sim: "Liberar", perigo: false, cmd: Cmd::LiberarVram, caixas: None, vram: v }); }
            if extra == "aviso" { j.avisar(SEM_ACESSO); }
            let (w, h) = ((j.larg * j.escala) as i32, (j.alt * j.escala) as i32);
            foto_bmp(&format!("{pasta}/{}{}.bmp", nome.replace(['+', '='], "-"), if claro { "-claro" } else { "" }), w, h, |dc, w, h| {
                pintar(&mut j, dc, w, h);
                let t = Instant::now();
                for _ in 0..10 { pintar(&mut j, dc, w, h); }
                println!("{nome}: {:?} por desenho", t.elapsed() / 10);
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Do clique ao fim do processo, com dados de verdade e uma copia inofensiva do ping.
    #[test] fn encerra_pela_lista() {
        let exe = std::env::temp_dir().join(format!("mactask-prova-{}.exe", std::process::id()));
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut filho = std::process::Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (manda, _r) = channel();
        let mut j = Estado::novo(manda, true, false, Some(PROCESSOS)).unwrap();
        let mut c = Coletor::novo(false);
        c.medir(false);
        j.foto = Some(c.foto());
        j.montar();
        assert!(j.linhas.len() > 10);
        j.na_busca = true;
        for l in "mactask-prova".chars() { j.letra(l); }
        let meu = j.linhas.iter().position(|l| matches!(l.quem, Quem::Grupo(g) if g == filho.id())).expect("a busca acha o processo");
        j.fazer(Acao::Linha(meu), 0.0, 0.0);
        // Seguranca do teste: so segue se o alvo for exatamente o nosso.
        let alvo = j.processos(j.escolhido().unwrap());
        assert!(alvo.iter().all(|p| p.0 == filho.id() || j.proc(p.0).is_some_and(|x| x.pai == filho.id())));
        let menu: Vec<String> = j.menu_da_linha().into_iter().map(|i| i.texto).collect();
        assert!(menu.contains(&"Encerrar tarefa".to_string()), "{menu:?}");
        assert!(filho.try_wait().unwrap().is_none());
        assert!(j.tecla(VK_DELETE, false, false));
        assert_eq!(filho.wait().unwrap().code(), Some(1));
        c.medir(false);
        j.foto = Some(c.foto());
        j.montar();
        let sobra: Vec<_> = j.linhas.iter().map(|l| (l.quem.clone(), l.celulas[0].texto.clone())).collect();
        assert!(sobra.is_empty() && j.escolhido().is_none(), "{} {sobra:?} {:?}", filho.id(), j.escolhido());
        let _ = std::fs::remove_file(exe);
    }
    #[test] fn teclado_anda_so_pelas_linhas() {
        let (manda, _r) = channel();
        let mut j = Estado::novo(manda, true, false, Some(PROCESSOS)).unwrap();
        let mut c = Coletor::novo(false);
        c.medir(false);
        j.foto = Some(c.foto());
        j.montar();
        for k in [VK_DOWN, VK_END, VK_DOWN, VK_HOME, VK_UP, VK_DOWN, VK_NEXT] { j.tecla(k, false, false); assert!(j.escolhido().is_none_or(|q| !matches!(q, Quem::Titulo(_)))); }
        assert!(j.escolhido().is_some());
        for p in 0..7 { j.ir(p); j.desenhar_alvos(); assert!(j.alvos.iter().any(|a| a.1 == Acao::Pagina(6))); }
    }
}
