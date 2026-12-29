//! O desenho de cada pagina e as linhas das listas.
use crate::comum::*;
use crate::desempenho::*;
use crate::janela::*;
use crate::processos::*;
use crate::tela::*;
use std::collections::HashMap;
use windows::Win32::UI::WindowsAndMessaging::{HTCLOSE, HTMAXBUTTON, HTMINBUTTON};

const LATERAL: f32 = 192.0;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
/// Simbolo e cores do azulejo de cada pagina.
const AZULEJOS: [(&str, (u32, u32)); 7] = [("\u{ECAA}", (0xFF4FD8EB, 0xFF0079B8)), ("\u{E9D9}", (0xFF4FE07F, 0xFF06A35A)), ("\u{E945}", (0xFFFFD04A, 0xFFFF9500)), ("\u{E716}", (0xFFA78BFF, 0xFF5A35F0)), ("\u{EA37}", (0xFF3FB2FF, 0xFF0A5CFF)), ("\u{E90F}", (0xFFFF7AB8, 0xFFF0246E)), ("\u{E713}", (0xFFA6A6AD, 0xFF6C6C73))];

// Icones coloridos dos ajustes, copiados do Icons.cs do MacBar.
const ENERGIA: &str = "R~2.9|M7.2,5.6A8.3,8.3 0 1 0 16.8,5.6;O~2.9|M12,2.8V11";
const BANDEJAS: &str = "D|M4.5,6H19.5A2.5,2.5 0 0 1 22,8.5V15.5A2.5,2.5 0 0 1 19.5,18H4.5A2.5,2.5 0 0 1 2,15.5V8.5A2.5,2.5 0 0 1 4.5,6Z;Y|M7,10.2A1.8,1.8 0 1 1 6.99,10.2Z;G|M12,10.2A1.8,1.8 0 1 1 11.99,10.2Z;K|M17,10.2A1.8,1.8 0 1 1 16.99,10.2Z";
const MINIMIZAR: &str = "Y|M12,2A10,10 0 1 1 11.99,2Z;M~2.4|M7.5,12H16.5";
const ALFINETE: &str = "M~2|M9,15L3,21;R|M14.3,2.6L21.4,9.7C21.9,10.4 21.2,11.2 20.4,11L18.6,10.8L14.6,14.8C15,16.6 14.5,18.2 13.4,19.3L4.7,10.6C5.8,9.5 7.4,9 9.2,9.4L13.2,5.4L13,3.6C12.9,2.8 13.6,2.1 14.3,2.6Z";
const JANELA: &str = "S|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V18.5A2.5,2.5 0 0 1 19.5,21H4.5A2.5,2.5 0 0 1 2,18.5V5.5A2.5,2.5 0 0 1 4.5,3Z;D|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V8.5H2V5.5A2.5,2.5 0 0 1 4.5,3Z";
const RELOGIO: &str = "B|M12,2A10,10 0 1 1 11.99,2Z;W~2.1|M12,6.2V12.3L16,14.6";
const CAMADAS: &str = "D|M12,11.5L22,16.5L12,21.5L2,16.5Z;B|M12,7L22,12L12,17L2,12Z;S|M12,2.5L22,7.5L12,12.5L2,7.5Z";
const CADEADO: &str = "M~2.3|M7.5,11V7.5A4.5,4.5 0 0 1 16.5,7.5V11;Y|M6.5,10H17.5A2.5,2.5 0 0 1 20,12.5V19.5A2.5,2.5 0 0 1 17.5,22H6.5A2.5,2.5 0 0 1 4,19.5V12.5A2.5,2.5 0 0 1 6.5,10Z;M|M12,14A1.7,1.7 0 1 1 11.99,14Z;M~1.6|M12,16.5V18.6";
const SOBRE: &str = "B|M12,2A10,10 0 1 1 11.99,2Z;W|M12,6A1.5,1.5 0 1 1 11.99,6Z;W~2.4|M12,11.5V17";
/// O que fica a direita de uma linha dos ajustes.
enum Ajuste { Chave(Cmd, bool), Opcoes(Vec<(&'static str, Cmd, bool)>), Botao(&'static str, String, Cmd), Nota(&'static str) }

/// `cabe`: a coluna some quando a lista for mais estreita que isso.
pub struct Coluna { pub nome: &'static str, pub largura: f32, pub numero: bool, cabe: f32 }
const fn col(nome: &'static str, largura: f32, numero: bool, cabe: f32) -> Coluna { Coluna { nome, largura, numero, cabe } }
static COLUNAS: [&[Coluna]; 7] = [
    &[col("Nome", 0.0, false, 0.0), col("Status", 104.0, false, 800.0), col("CPU", 70.0, true, 0.0), col("Memória", 94.0, true, 0.0), col("Disco", 86.0, true, 0.0), col("Rede", 86.0, true, 0.0), col("GPU", 70.0, true, 0.0), col("VRAM", 94.0, true, 0.0)],
    &[],
    &[col("Nome", 0.0, false, 0.0), col("Editor", 210.0, false, 0.0), col("Origem", 130.0, false, 0.0), col("Abre com o Windows", 150.0, true, 0.0)],
    &[col("Usuário", 0.0, false, 0.0), col("Status", 104.0, false, 800.0), col("CPU", 70.0, true, 0.0), col("Memória", 94.0, true, 0.0), col("Disco", 86.0, true, 0.0), col("Rede", 86.0, true, 0.0), col("GPU", 70.0, true, 0.0), col("VRAM", 94.0, true, 0.0)],
    &[col("Nome", 0.0, false, 0.0), col("PID", 62.0, true, 0.0), col("Status", 92.0, false, 0.0), col("Usuário", 92.0, false, 0.0), col("CPU", 58.0, true, 0.0), col("Memória", 92.0, true, 0.0), col("Threads", 66.0, true, 780.0), col("Identif.", 66.0, true, 780.0), col("Tempo CPU", 92.0, true, 860.0), col("Arq.", 50.0, false, 860.0), col("Descrição", 220.0, false, 1060.0)],
    &[col("Descrição", 0.0, false, 0.0), col("Nome", 190.0, false, 0.0), col("PID", 70.0, true, 0.0), col("Status", 110.0, false, 0.0), col("Grupo", 170.0, false, 760.0)],
    &[],
];

#[derive(Default, Clone, Copy)]
struct Soma { cpu: f32, mem: u64, disco: f64, rede: f64, gpu: f32, vram: u64 }
impl Soma {
    fn de<'a>(v: impl Iterator<Item = &'a Proc>) -> Soma { let mut s = Soma::default(); for p in v { if p.pid == 0 { continue; } s.cpu += p.cpu; s.mem += p.mem; s.disco += p.disco; s.rede += p.rede; s.gpu += p.gpu; s.vram += p.vram; } s.gpu = s.gpu.min(100.0); s }
    fn celulas(&self) -> Vec<Celula> {
        // A cor cresce depressa no comeco: o que gasta pouco ja se distingue do que nao gasta.
        let c = |texto, v: f64, cheio: f64| Celula { texto, calor: (v / cheio).clamp(0.0, 1.0).sqrt() as f32 };
        vec![c(pct(self.cpu), self.cpu as f64, 60.0), c(mb(self.mem), self.mem as f64, 3e9), c(por_segundo(if self.disco < 1024.0 { 0.0 } else { self.disco }), if self.disco < 1024.0 { 0.0 } else { self.disco }, 2e8), c(rede(if self.rede < 128.0 { 0.0 } else { self.rede }), if self.rede < 128.0 { 0.0 } else { self.rede }, 4e7), c(pct(self.gpu), self.gpu as f64, 80.0), c(mb(self.vram), self.vram as f64, 3e9)]
    }
    fn ordem(&self, c: usize) -> f64 { match c { 2 => self.cpu as f64, 3 => self.mem as f64, 4 => self.disco, 5 => self.rede, 6 => self.gpu as f64, _ => self.vram as f64 } }
}
fn status(p: &Proc) -> &'static str { if p.travado { "Não responde" } else if p.suspenso { "Suspenso" } else if p.eficiente { "Eficiência" } else { "" } }

/// Uma linha e as filhas dela andam juntas na ordenacao.
struct Bloco { texto: String, valor: f64, desempate: String, linhas: Vec<Linha> }
fn ordenar(v: &mut [Bloco], desce: bool) {
    v.sort_by(|a, b| { let o = a.valor.total_cmp(&b.valor).then_with(|| a.texto.cmp(&b.texto)); (if desce { o.reverse() } else { o }).then_with(|| a.desempate.cmp(&b.desempate)) });
}

impl Estado {
    pub fn colunas(&self) -> &'static [Coluna] { COLUNAS[self.pagina] }
    /// Sem administrador o Windows so conta leitura e escrita de todo tipo, nao so as do disco.
    fn nome_coluna(&self, i: usize) -> &'static str { let n = self.colunas()[i].nome; if n == "Disco" && !self.admin { "E/S" } else { n } }
    pub fn tem_busca(&self) -> bool { !self.colunas().is_empty() }
    pub fn altura_linha(&self) -> f32 { if [DETALHES, SERVICOS].contains(&self.pagina) { 28.0 } else { 32.0 } }

    /// Refaz as linhas da pagina com o que chegou por ultimo.
    pub fn montar(&mut self) {
        self.linhas.clear();
        let Some(f) = self.foto.take() else { return };
        let busca = self.busca.trim().to_lowercase();
        let acha = |v: &[&str]| busca.is_empty() || v.iter().any(|t| t.to_lowercase().contains(&busca));
        let (c, desce) = (self.lista().coluna, self.lista().desce);
        let txt = |t: &str| Celula { texto: t.into(), calor: 0.0 };
        let filha = |p: &Proc, nivel| { let mut cel = vec![txt(&p.descricao), txt(status(p))]; cel.extend(Soma::de(std::iter::once(p)).celulas()); Linha { quem: Quem::Proc(p.pid, p.criado), nivel, aberta: None, icone: p.icone.clone(), celulas: cel, chave: None, fraca: p.suspenso } };
        let bloco_de = |p: &Proc, nivel| { let s = Soma::de(std::iter::once(p)); Bloco { texto: if c == 0 { p.descricao.to_lowercase() } else if c == 1 { status(p).into() } else { String::new() }, valor: if c < 2 { 0.0 } else { s.ordem(c) }, desempate: format!("{:010}", p.pid), linhas: vec![filha(p, nivel)] } };
        match self.pagina {
            PROCESSOS => {
                let mut grupos: HashMap<u32, Vec<&Proc>> = HashMap::new();
                for p in f.procs.iter().filter(|p| p.pid != 0) { grupos.entry(p.grupo).or_default().push(p); }
                let mut tipos: [Vec<Bloco>; 3] = Default::default();
                for (g, ps) in &grupos {
                    if !ps.iter().any(|p| acha(&[&p.descricao, &p.nome, &p.pid.to_string()])) { continue; }
                    let Some(raiz) = ps.iter().find(|p| p.pid == *g) else { continue };
                    let s = Soma::de(ps.iter().copied());
                    let aberta = (ps.len() > 1).then(|| self.abertos.contains(g));
                    let st = if ps.iter().any(|p| p.travado) { "Não responde" } else if ps.iter().all(|p| p.suspenso) { "Suspenso" } else if raiz.eficiente { "Eficiência" } else { "" };
                    let mut cel = vec![txt(&if ps.len() > 1 { format!("{} ({})", raiz.descricao, ps.len()) } else { raiz.descricao.clone() }), txt(st)];
                    cel.extend(s.celulas());
                    let mut linhas = vec![Linha { quem: Quem::Grupo(*g), nivel: 0, aberta, icone: raiz.icone.clone(), celulas: cel, chave: None, fraca: st == "Suspenso" }];
                    if aberta == Some(true) { let mut fs: Vec<Bloco> = ps.iter().map(|p| bloco_de(p, 1)).collect(); ordenar(&mut fs, desce); linhas.extend(fs.into_iter().flat_map(|b| b.linhas)); }
                    tipos[if self.aj.agrupar { raiz.tipo as usize } else { 0 }].push(Bloco { texto: if c == 0 { raiz.descricao.to_lowercase() } else if c == 1 { st.into() } else { String::new() }, valor: if c < 2 { 0.0 } else { s.ordem(c) }, desempate: format!("{}{:010}", raiz.descricao.to_lowercase(), g), linhas });
                }
                for (mut b, nome) in tipos.into_iter().zip(["Aplicativos", "Em segundo plano", "Windows"]) {
                    if b.is_empty() { continue; }
                    ordenar(&mut b, desce);
                    if self.aj.agrupar { self.linhas.push(Linha { quem: Quem::Titulo(nome), nivel: 0, aberta: None, icone: None, celulas: vec![txt(&format!("{nome} ({})", b.len()))], chave: None, fraca: false }); }
                    self.linhas.extend(b.into_iter().flat_map(|b| b.linhas));
                }
            }
            INICIO => {
                let mut v: Vec<Bloco> = f.inicio.iter().flat_map(|v| v.iter()).filter(|i| acha(&[&i.nome, &i.empresa])).map(|i| Bloco { texto: match c { 0 => i.nome.to_lowercase(), 1 => i.empresa.to_lowercase(), 2 => i.origem.into(), _ => String::new() }, valor: if c == 3 { i.ligado as u8 as f64 } else { 0.0 }, desempate: i.nome.to_lowercase(),
                    linhas: vec![Linha { quem: Quem::Inicio(i.chave.clone()), nivel: 0, aberta: None, icone: i.icone.clone(), celulas: vec![txt(&i.nome), txt(&i.empresa), txt(i.origem), txt("")], chave: Some(i.ligado), fraca: false }] }).collect();
                ordenar(&mut v, desce);
                self.linhas = v.into_iter().flat_map(|b| b.linhas).collect();
            }
            USUARIOS => {
                let mut v: Vec<Bloco> = f.sessoes.iter().filter(|s| acha(&[&s.nome])).map(|s| {
                    let ps: Vec<&Proc> = f.procs.iter().filter(|p| p.sessao == s.id && p.pid != 0).collect();
                    let soma = Soma::de(ps.iter().copied());
                    let aberta = self.abertos.contains(&sessao(s.id));
                    let mut cel = vec![txt(&format!("{} ({})", s.nome, ps.len())), txt(if s.ativa { "" } else { "Desconectado" })];
                    cel.extend(soma.celulas());
                    let mut linhas = vec![Linha { quem: Quem::Sessao(s.id), nivel: 0, aberta: Some(aberta), icone: None, celulas: cel, chave: None, fraca: !s.ativa }];
                    if aberta { let mut fs: Vec<Bloco> = ps.iter().map(|p| bloco_de(p, 1)).collect(); ordenar(&mut fs, desce); linhas.extend(fs.into_iter().flat_map(|b| b.linhas)); }
                    Bloco { texto: if c == 0 { s.nome.to_lowercase() } else { String::new() }, valor: if c < 2 { 0.0 } else { soma.ordem(c) }, desempate: s.nome.clone(), linhas }
                }).collect();
                ordenar(&mut v, desce);
                self.linhas = v.into_iter().flat_map(|b| b.linhas).collect();
            }
            DETALHES => {
                let mut v: Vec<Bloco> = f.procs.iter().filter(|p| acha(&[&p.nome, &p.descricao, &p.pid.to_string(), &p.usuario])).map(|p| {
                    let st = if p.travado { "Não responde" } else if p.suspenso { "Suspenso" } else { "Em execução" };
                    let seg = (p.tempo / 10_000_000) as u64;
                    let nums = [0.0, p.pid as f64, 0.0, 0.0, p.cpu as f64, p.mem as f64, p.threads as f64, p.handles as f64, p.tempo as f64, 0.0, 0.0];
                    let cel = vec![txt(&p.nome), txt(&p.pid.to_string()), txt(st), txt(&p.usuario), txt(&num(p.cpu as f64, 1)), txt(&mb(p.mem)), txt(&p.threads.to_string()), txt(&num(p.handles as f64, 0)), txt(&format!("{}:{:02}:{:02}", seg / 3600, seg / 60 % 60, seg % 60)), txt(p.arq), txt(&p.descricao)];
                    Bloco { texto: if [0, 2, 3, 9, 10].contains(&c) { cel[c].texto.to_lowercase() } else { String::new() }, valor: nums[c], desempate: format!("{:010}", p.pid), linhas: vec![Linha { quem: Quem::Proc(p.pid, p.criado), nivel: 0, aberta: None, icone: p.icone.clone(), celulas: cel, chave: None, fraca: p.suspenso }] }
                }).collect();
                ordenar(&mut v, desce);
                self.linhas = v.into_iter().flat_map(|b| b.linhas).collect();
            }
            SERVICOS => {
                let mut v: Vec<Bloco> = f.servicos.iter().flatten().filter(|s| acha(&[&s.nome, &s.titulo, &s.grupo]) || s.pid.to_string() == busca).map(|s| {
                    let cel = vec![txt(&s.titulo), txt(&s.nome), txt(&if s.pid == 0 { String::new() } else { s.pid.to_string() }), txt(s.como()), txt(&s.grupo)];
                    Bloco { texto: if c == 2 { String::new() } else { cel[c].texto.to_lowercase() }, valor: if c == 2 { s.pid as f64 } else { 0.0 }, desempate: s.nome.clone(), linhas: vec![Linha { quem: Quem::Servico(s.nome.clone()), nivel: 0, aberta: None, icone: None, celulas: cel, chave: None, fraca: s.estado == 1 }] }
                }).collect();
                ordenar(&mut v, desce);
                self.linhas = v.into_iter().flat_map(|b| b.linhas).collect();
            }
            _ => {}
        }
        let espera = match self.pagina { INICIO => f.inicio.is_none(), SERVICOS => f.servicos.is_none(), USUARIOS => f.sessoes.is_empty(), _ => f.procs.is_empty() };
        self.foto = Some(f);
        // Quem saiu da lista deixa de estar escolhido. Sem dados ainda, espera.
        if !espera && self.escolhido().is_some_and(|q| !self.linhas.iter().any(|l| l.quem == *q)) { self.listas[self.pagina].escolhido = None; }
        let max = (self.linhas.len() as f32 * self.altura_linha() - self.area_lista.h).max(0.0);
        let r = &mut self.listas[self.pagina].rolagem;
        *r = r.min(max);
    }

    fn alvo(&mut self, a: Area, acao: Acao) -> bool { self.alvos.push((a, acao)); self.sobre == Some(acao) }

    pub fn desenhar(&mut self) {
        self.alvos.clear();
        self.botoes.clear();
        let (l, t) = (self.tela.clone(), self.tema);
        self.lateral(&l, &t);
        let a = area(LATERAL, 0.0, self.larg - LATERAL, self.alt);
        l.texto(PAGINAS[self.pagina], area(a.x + 20.0, 0.0, 180.0, FAIXA), 20.0, true, Lado::Esq, t.texto);
        self.ferramentas(&l, &t);
        let corpo = area(a.x, FAIXA, a.w, a.h - FAIXA);
        match self.pagina { DESEMPENHO => self.desempenho(&l, &t, corpo), AJUSTES => self.ajustes(&l, &t, corpo), _ => self.tabela(&l, &t, corpo) }
        for (i, (b, s)) in [(HTMINBUTTON, "\u{E921}"), (HTMAXBUTTON, if self.cheia { "\u{E923}" } else { "\u{E922}" }), (HTCLOSE, "\u{E8BB}")].into_iter().enumerate() {
            let r = area(self.larg - 138.0 + i as f32 * 46.0, 0.0, 46.0, 32.0);
            let em = self.moldura == Some(b);
            if em { l.cheio(r, 0.0, if b == HTCLOSE { tinta(0xFFC42B1C) } else { t.sobre }); }
            l.simbolo(s, r, 10.0, if em && b == HTCLOSE { BRANCO } else if self.ativa { t.texto } else { t.fraco });
        }
        if let Some((x, _)) = &self.aviso {
            let w = (l.medida(x, 13.0, false) + 36.0).min(a.w - 40.0);
            let r = area(a.x + (a.w - w) / 2.0, self.alt - 58.0, w, 38.0);
            l.flutuante(r, 19.0, &t);
            l.texto(x, area(r.x + 18.0, r.y, r.w - 34.0, r.h), 13.0, false, Lado::Esq, t.texto);
        }
        if self.teclado && self.menu.is_none() && let Some(a) = self.foco.and_then(|f| self.alvos.iter().find(|a| a.1 == f)).map(|a| a.0) { l.contorno(area(a.x - 2.0, a.y - 2.0, a.w + 4.0, a.h + 4.0), 10.0, t.destaque, 2.0); }
        self.menu(&l, &t);
        self.dialogo(&l, &t);
    }

    fn lateral(&mut self, l: &Tela, t: &Tema) {
        l.cheio(area(0.0, 0.0, LATERAL, self.alt), 0.0, t.lado);
        l.texto("MacTask", area(20.0, 0.0, 150.0, FAIXA), 13.0, true, Lado::Esq, t.fraco);
        for i in 0..7 {
            let y = if i == AJUSTES { self.alt - 46.0 } else { FAIXA + i as f32 * 36.0 };
            let r = area(10.0, y, LATERAL - 20.0, 34.0);
            let s = self.alvo(r, Acao::Pagina(i));
            if self.pagina == i { l.cheio(r, 8.0, t.aberto); } else if s { l.cheio(r, 8.0, t.sobre); }
            l.azulejo(area(r.x + 9.0, y + 7.0, 20.0, 20.0), AZULEJOS[i].1, AZULEJOS[i].0);
            l.texto(PAGINAS[i], area(r.x + 39.0, y, r.w - 44.0, 34.0), 13.0, self.pagina == i, Lado::Esq, t.texto);
        }
        if !self.admin {
            let r = area(10.0, self.alt - 82.0, LATERAL - 20.0, 34.0);
            self.botoes.push(Cmd::Admin);
            if self.alvo(r, Acao::Botao(0)) { l.cheio(r, 8.0, t.sobre); }
            l.simbolo("\u{EA18}", area(r.x + 9.0, r.y + 7.0, 20.0, 20.0), 15.0, t.fraco);
            l.texto("Abrir como admin", area(r.x + 39.0, r.y, r.w - 44.0, 34.0), 13.0, false, Lado::Esq, t.fraco);
        }
    }

    fn botao(&mut self, l: &Tela, t: &Tema, r: Area, nome: &str, c: Option<Cmd>, forte: bool) {
        let ativo = c.is_some();
        let s = c.is_some_and(|c| { self.botoes.push(c); let n = self.botoes.len() - 1; self.alvo(r, Acao::Botao(n)) });
        let azul = forte && ativo;
        l.cheio(r, r.h / 2.0, if azul { Tinta { a: if s { 0.85 } else { 1.0 }, ..t.destaque } } else if s { t.aberto } else { t.cartao });
        if !azul { l.contorno(r, r.h / 2.0, t.borda, 1.0); }
        l.texto(nome, r, 12.5, azul, Lado::Meio, if azul { BRANCO } else if ativo { t.texto } else { Tinta { a: 0.35, ..t.texto } });
    }

    /// Os botoes e a busca, na faixa de cima.
    fn ferramentas(&mut self, l: &Tela, t: &Tema) {
        if self.pagina == DESEMPENHO {
            let mut x = self.larg - 138.0 - 14.0;
            for (n, c) in [("Liberar VRAM", Cmd::VerVram), ("Liberar RAM", Cmd::LiberarRam)] { let w = l.medida(n, 12.5, true) + 28.0; x -= w + 8.0; self.botao(l, t, area(x + 8.0, 11.0, w, 30.0), n, Some(c), false); }
        }
        if !self.tem_busca() { return; }
        let mut x = self.larg - 138.0 - 14.0;
        let w = if self.larg < 1000.0 { 140.0 } else { 190.0 };
        x -= w;
        let r = area(x, 11.0, w, 30.0);
        self.alvo(r, Acao::Busca);
        l.cheio(r, 8.0, t.sobre);
        if self.na_busca { l.contorno(r, 8.0, t.destaque, 1.5); }
        l.simbolo("\u{E721}", area(r.x + 6.0, r.y, 22.0, 30.0), 12.0, t.fraco);
        let dentro = area(r.x + 32.0, r.y, r.w - 60.0, 30.0);
        if self.busca.is_empty() { l.texto("Buscar", dentro, 13.0, false, Lado::Esq, t.fraco); }
        else {
            let larg = l.medida(&self.busca, 13.0, false);
            l.recorte(dentro, || l.texto(&self.busca, area(dentro.x - (larg - dentro.w + 2.0).max(0.0), r.y, larg + 4.0, 30.0), 13.0, false, Lado::Esq, t.texto));
            let k = area(r.x + r.w - 27.0, r.y + 3.0, 24.0, 24.0);
            if self.alvo(k, Acao::Limpar) { l.cheio(k, 12.0, t.aberto); }
            l.simbolo("\u{E711}", k, 9.0, t.fraco);
        }
        if self.na_busca { l.cheio(area(dentro.x + if self.busca.is_empty() { -2.0 } else { l.medida(&self.busca, 13.0, false).min(dentro.w - 2.0) + 1.0 }, r.y + 7.0, 1.0, 16.0), 0.0, t.texto); }

        let q = self.escolhido().cloned();
        let v: Vec<(&str, Option<Cmd>, bool)> = match self.pagina {
            PROCESSOS | DETALHES | USUARIOS => {
                let explorer = q.as_ref().and_then(|q| self.principal(q)).is_some_and(|p| p.nome.eq_ignore_ascii_case("explorer.exe"));
                vec![(if explorer { "Reiniciar" } else { "Encerrar tarefa" }, q.filter(|q| self.principal(q).is_some_and(|p| p.pid > 4)).map(Cmd::Encerrar), true), ("Nova tarefa", Some(Cmd::NovaTarefa), false)]
            }
            INICIO => { let l = self.linhas.iter().find(|l| Some(&l.quem) == q.as_ref()).and_then(|l| l.chave); vec![(if l == Some(true) { "Desativar" } else { "Ativar" }, match (q, l) { (Some(Quem::Inicio(c)), Some(l)) => Some(Cmd::Inicio(c, !l)), _ => None }, true)] }
            SERVICOS => {
                let s = match &q { Some(Quem::Servico(n)) => self.foto.as_ref().and_then(|f| f.servicos.as_ref()).and_then(|v| v.iter().find(|s| s.nome == *n)).map(|s| (s.nome.clone(), s.estado)), _ => None };
                use crate::servicos::Ordem::*;
                vec![(if matches!(s, Some((_, 4))) { "Parar" } else { "Iniciar" }, s.clone().and_then(|(n, e)| match e { 4 => Some(Cmd::Servico(n, Parar)), 1 => Some(Cmd::Servico(n, Iniciar)), _ => None }), true), ("Reiniciar", s.filter(|s| s.1 == 4).map(|s| Cmd::Servico(s.0, Reiniciar)), false)]
            }
            _ => vec![],
        };
        for (n, c, forte) in v { let w = l.medida(n, 12.5, true) + 28.0; x -= w + 8.0; self.botao(l, t, area(x, 11.0, w, 30.0), n, c, forte); }
    }

    /// Onde fica a alca da barra de rolagem.
    pub fn polegar(&self) -> Area {
        let (a, todo) = (self.area_lista, self.linhas.len() as f32 * self.altura_linha());
        if todo <= a.h || a.h <= 0.0 { return Area::default(); }
        let h = (a.h * a.h / todo).max(28.0);
        area(a.x + a.w - 9.0, a.y + self.lista().rolagem / (todo - a.h) * (a.h - h), 6.0, h)
    }

    fn tabela(&mut self, l: &Tela, t: &Tema, a: Area) {
        let larga = [PROCESSOS, USUARIOS].contains(&self.pagina);
        let (topo, alto) = (if larga { 46.0 } else { 30.0 }, self.altura_linha());
        let cols = self.colunas();
        let ha: Vec<usize> = (0..cols.len()).filter(|&i| a.w >= cols[i].cabe).collect();
        let livre = a.w - 20.0 - 14.0 - ha.iter().map(|&i| cols[i].largura).sum::<f32>();
        let mut x = a.x + 10.0;
        let onde: Vec<(usize, f32, f32)> = ha.iter().map(|&i| { let w = if i == 0 { livre } else { cols[i].largura }; x += w; (i, x - w, w) }).collect();
        let g = self.foto.as_ref().map(|f| f.gerais).unwrap_or_default();
        let (ord, desce) = (self.lista().coluna, self.lista().desce);
        for &(i, x, w) in &onde {
            let r = area(x, a.y, w, topo);
            if self.alvo(r, Acao::Coluna(i)) { l.cheio(r, 6.0, t.sobre); }
            let lado = if cols[i].numero { Lado::Dir } else { Lado::Esq };
            let y = if larga { a.y + 22.0 } else { a.y };
            let dentro = area(x + 10.0, y, w - 20.0, if larga { 20.0 } else { topo });
            l.texto(self.nome_coluna(i), dentro, 12.0, false, lado, if ord == i { t.texto } else { t.fraco });
            if ord == i {
                let m = l.medida(self.nome_coluna(i), 12.0, false);
                let sx = if cols[i].numero { dentro.x + dentro.w - m - 14.0 } else { dentro.x + m + 4.0 };
                l.simbolo(if desce { "\u{E70D}" } else { "\u{E70E}" }, area(sx, y, 10.0, dentro.h), 8.0, t.fraco);
            }
            if larga && i >= 2 && (i != 4 || self.admin) { l.texto(&format!("{}%", num([g.cpu, g.mem, g.disco, g.rede, g.gpu, g.vram][i - 2] as f64, 0)), area(x + 10.0, a.y + 2.0, w - 20.0, 22.0), 15.0, true, Lado::Dir, t.texto); }
        }
        l.linha(a.x + 10.0, a.y + topo + 1.0, a.w - 20.0, t.borda);
        let b = area(a.x, a.y + topo + 3.0, a.w, a.h - topo - 3.0);
        self.area_lista = b;
        let rol = self.lista().rolagem;
        let escolhido = self.escolhido().cloned();
        let linhas = std::mem::take(&mut self.linhas);
        l.recorte(b, || {
            for i in (rol / alto) as usize..(((rol + b.h) / alto).ceil() as usize).min(linhas.len()) {
                let (n, y) = (&linhas[i], b.y + i as f32 * alto - rol);
                let r = area(a.x + 10.0, y, a.w - 34.0, alto);
                // O alvo nao pode passar por cima do cabecalho.
                let visivel = area(r.x, y.max(b.y), r.w, (y + alto).min(b.y + b.h) - y.max(b.y));
                if let Quem::Titulo(_) = n.quem { l.texto(&n.celulas[0].texto, area(r.x + 10.0, y + 4.0, 300.0, alto - 4.0), 12.0, true, Lado::Esq, t.fraco); continue; }
                let sobre = self.alvo(visivel, Acao::Linha(i)) || self.sobre == Some(Acao::Seta(i));
                for &(k, x, w) in &onde { if let Some(c) = n.celulas.get(k).filter(|c| c.calor > 0.02) { l.cheio(area(x + 2.0, y + 1.0, w - 4.0, alto - 2.0), 5.0, Tinta { a: 0.04 + c.calor * 0.42, ..t.destaque }); } }
                if escolhido.as_ref() == Some(&n.quem) { l.cheio(area(r.x, y + 1.0, r.w, alto - 2.0), 7.0, t.aberto); } else if sobre { l.cheio(area(r.x, y + 1.0, r.w, alto - 2.0), 7.0, t.sobre); }
                let tinta_texto = if n.fraca { t.fraco } else { t.texto };
                for &(k, x, w) in &onde {
                    let Some(c) = n.celulas.get(k) else { continue };
                    if k == 0 {
                        let mut x0 = x + 8.0 + n.nivel as f32 * 22.0;
                        let com_seta = [PROCESSOS, USUARIOS].contains(&self.pagina);
                        if com_seta {
                            if let Some(ab) = n.aberta { let s = area(x0 - 4.0, visivel.y, 22.0, visivel.h); self.alvo(s, Acao::Seta(i)); l.simbolo(if ab { "\u{E70D}" } else { "\u{E76C}" }, area(x0, y, 14.0, alto), 9.0, t.fraco); }
                            x0 += 20.0;
                        }
                        if self.pagina == SERVICOS { l.bola(x0 + 6.0, y + alto / 2.0, 3.5, if n.fraca { t.trilho } else { tinta(0xFF30D158) }); x0 += 20.0; }
                        else {
                            let k = area(x0, y + (alto - 18.0) / 2.0, 18.0, 18.0);
                            if let Quem::Sessao(_) = n.quem { l.azulejo(k, AZULEJOS[USUARIOS].1, "\u{E77B}"); } else if let Some(ic) = &n.icone { l.imagem(ic, k); } else { l.simbolo("\u{ECAA}", k, 15.0, t.fraco); }
                            x0 += 27.0;
                        }
                        l.texto(&c.texto, area(x0, y, x + w - x0 - 8.0, alto), 13.0, false, Lado::Esq, tinta_texto);
                    } else {
                        let cor = if c.texto == "Não responde" { t.alerta } else if cols[k].numero && larga && c.calor > 0.02 { t.texto } else { t.fraco };
                        l.texto(&c.texto, area(x + 10.0, y, w - 20.0, alto), 12.5, false, if cols[k].numero { Lado::Dir } else { Lado::Esq }, cor);
                    }
                }
                if let (Some(on), Some(&(_, x, w))) = (n.chave, onde.last()) { let k = area(x + w - 48.0, y + (alto - 22.0) / 2.0, 38.0, 22.0); self.alvo(k, Acao::Chave(i)); interruptor(l, t, k, on); }
            }
        });
        self.linhas = linhas;
        if self.linhas.is_empty() {
            let espera = match (&self.foto, self.pagina) { (None, _) => true, (Some(f), INICIO) => f.inicio.is_none(), (Some(f), SERVICOS) => f.servicos.is_none(), (Some(f), USUARIOS) => f.sessoes.is_empty(), _ => false };
            l.texto(if espera { "Lendo…" } else { "Nada encontrado" }, area(b.x, b.y + 40.0, b.w, 30.0), 13.0, false, Lado::Meio, t.fraco);
        }
        let p = self.polegar();
        if p.h > 0.0 { let s = self.alvo(area(p.x - 4.0, b.y, 14.0, b.h), Acao::Rolagem); l.cheio(if s { area(p.x - 1.0, p.y, 8.0, p.h) } else { p }, 4.0, t.trilho); }
    }

    fn desempenho(&mut self, l: &Tela, t: &Tema, a: Area) {
        let Some(f) = self.foto.take() else { l.texto("Lendo…", area(a.x, a.y + 60.0, a.w, 30.0), 13.0, false, Lado::Meio, t.fraco); return };
        if f.recursos.is_empty() { l.texto("Lendo…", area(a.x, a.y + 60.0, a.w, 30.0), 13.0, false, Lado::Meio, t.fraco); }
        let eu = f.recursos.iter().position(|r| r.id == self.recurso).unwrap_or(0);
        let largo = 232.0;
        // Com muitos discos e redes, os cartoes encolhem para todos caberem.
        let alto = ((a.h - 12.0) / f.recursos.len().max(1) as f32).clamp(34.0, 64.0);
        for (i, r) in f.recursos.iter().enumerate() {
            let c = area(a.x + 10.0, a.y + i as f32 * alto, largo, alto - 4.0);
            let s = self.alvo(c, Acao::Recurso(i));
            if i == eu { l.cheio(c, 10.0, t.aberto); } else if s { l.cheio(c, 10.0, t.sobre); }
            let k = area(c.x + 9.0, c.y + 8.0, 58.0, c.h - 16.0);
            l.cheio(k, 5.0, t.sobre);
            if let Some(g) = r.graficos.first() { l.recorte(k, || for (n, s) in g.series.iter().enumerate() { l.historico(k, s, g.max, clarear(r.cor, n), n == 0); }); }
            let meio = c.y + c.h / 2.0;
            l.texto(&r.nome, area(c.x + 78.0, meio - 20.0, c.w - 84.0, 20.0), 13.0, true, Lado::Esq, t.texto);
            l.texto(&r.resumo, area(c.x + 78.0, meio, c.w - 84.0, 18.0), 11.5, false, Lado::Esq, t.fraco);
        }
        if let Some(r) = f.recursos.get(eu) {
            let d = area(a.x + largo + 26.0, a.y, a.w - largo - 46.0, a.h - 14.0);
            let cpu = r.id == "cpu";
            l.texto(&r.nome, area(d.x, d.y, d.w * 0.5, 28.0), 20.0, true, Lado::Esq, t.texto);
            let fim = if cpu { 178.0 } else { 0.0 };
            l.texto(&r.modelo, area(d.x + 150.0, d.y + 2.0, d.w - 150.0 - fim, 26.0), 12.5, false, Lado::Dir, t.fraco);
            if cpu { self.segmento(l, t, d.x + d.w, d.y, &[("Total", Cmd::PorNucleo(false), !self.por_nucleo), ("Núcleos", Cmd::PorNucleo(true), self.por_nucleo)]); }
            let n = r.dados.len() + r.fixos.len();
            let por = ((d.w / 142.0) as usize).max(2);
            let base = n.div_ceil(por) as f32 * 46.0 + 12.0;
            let g = area(d.x, d.y + 38.0, d.w, d.h - 38.0 - base);
            if cpu && self.por_nucleo && !r.nucleos.is_empty() {
                let k = r.nucleos.len();
                // A grade mais proxima do quadrado que nao deixe buracos.
                let quadrado = (k as f32).sqrt().ceil() as usize;
                let cs = (quadrado..=quadrado * 2).min_by_key(|c| (k.div_ceil(*c) * c - k, *c)).unwrap_or(1).max(1);
                let (w, h) = ((g.w + 6.0) / cs as f32, (g.h + 6.0) / k.div_ceil(cs) as f32);
                for (i, s) in r.nucleos.iter().enumerate() {
                    let q = area(g.x + (i % cs) as f32 * w, g.y + (i / cs) as f32 * h, w - 6.0, h - 6.0);
                    l.cheio(q, 8.0, t.cartao);
                    l.recorte(q, || l.historico(q, s, 100.0, tinta(r.cor), true));
                    l.contorno(q, 8.0, t.borda, 1.0);
                    l.texto(&format!("{}%", num(s.last().copied().unwrap_or(0.0) as f64, 0)), area(q.x + 8.0, q.y + 4.0, 60.0, 16.0), 11.0, false, Lado::Esq, t.fraco);
                }
            } else {
                // Dois por linha; o que sobra ocupa a linha toda.
                let k = r.graficos.len();
                let linhas = if k <= 2 { k } else { k.div_ceil(2) };
                let h = (g.h + 8.0) / linhas.max(1) as f32;
                for (i, x) in r.graficos.iter().enumerate() {
                    let (lin, q) = if k <= 2 { (i, (0.0, 1.0)) } else { (i / 2, if i + 1 == k && k % 2 == 1 { (0.0, 1.0) } else { ((i % 2) as f32 * 0.5, 0.5) }) };
                    self.grafico(l, t, area(g.x + q.0 * (g.w + 10.0), g.y + lin as f32 * h, q.1 * (g.w + 10.0) - 10.0, h - 8.0), x, r.cor, lin + 1 == linhas);
                }
            }
            for (i, (nome, v)) in r.dados.iter().chain(&r.fixos).enumerate() {
                let w = d.w / por as f32;
                let (x, y) = (d.x + (i % por) as f32 * w, d.y + d.h - base + 12.0 + (i / por) as f32 * 46.0);
                l.texto(nome, area(x, y, w - 8.0, 16.0), 11.5, false, Lado::Esq, t.fraco);
                // Endereco de rede longo nao cabe em letra grande.
                let grande = l.medida(v, 16.0, true) <= w - 8.0;
                l.texto(v, area(x, y + 16.0, w - 8.0, 24.0), if grande { 16.0 } else { 11.5 }, grande, Lado::Esq, t.texto);
            }
        }
        self.foto = Some(f);
    }

    fn grafico(&self, l: &Tela, t: &Tema, a: Area, g: &Grafico, cor: u32, tempo: bool) {
        l.texto(&g.titulo, area(a.x + 2.0, a.y, a.w - 90.0, 18.0), 11.5, false, Lado::Esq, t.fraco);
        l.texto(&g.topo, area(a.x + a.w - 120.0, a.y, 118.0, 18.0), 11.5, false, Lado::Dir, t.fraco);
        let q = area(a.x, a.y + 20.0, a.w, a.h - 20.0 - if tempo { 16.0 } else { 0.0 });
        l.cheio(q, 10.0, t.cartao);
        l.recorte(area(q.x + 1.0, q.y + 1.0, q.w - 2.0, q.h - 2.0), || {
            for i in 1..4 { l.linha(q.x, q.y + q.h * i as f32 / 4.0, q.w, t.sobre); }
            for i in 1..6 { l.cheio(area(q.x + q.w * i as f32 / 6.0, q.y, 1.0, q.h), 0.0, t.sobre); }
            for (n, s) in g.series.iter().enumerate() { l.historico(q, s, g.max, clarear(cor, n), n == 0); }
        });
        l.contorno(q, 10.0, t.borda, 1.0);
        if tempo {
            let s = PONTOS as u32 * self.aj.ritmo / 1000;
            if s > 0 { l.texto(&if s >= 120 { format!("{} minutos", s / 60) } else { format!("{s} segundos") }, area(q.x + 2.0, q.y + q.h, 120.0, 16.0), 11.0, false, Lado::Esq, t.fraco); }
            l.texto("agora", area(q.x + q.w - 82.0, q.y + q.h, 80.0, 16.0), 11.0, false, Lado::Dir, t.fraco);
        }
        if g.series.len() == 2 {
            let nomes = if g.titulo.starts_with("Leitura") { ["Leitura", "Gravação"] } else { ["Recebendo", "Enviando"] };
            let mut x = a.x + 10.0;
            for (i, n) in nomes.iter().enumerate() { l.bola(x + 4.0, q.y + 14.0, 4.0, clarear(cor, i)); l.texto(n, area(x + 13.0, q.y + 5.0, 90.0, 18.0), 11.0, false, Lado::Esq, t.fraco); x += 26.0 + l.medida(n, 11.0, false); }
        }
    }

    /// Opcoes lado a lado, encostadas em `direita`: cada uma com a largura do proprio nome.
    fn segmento(&mut self, l: &Tela, t: &Tema, direita: f32, y: f32, v: &[(&str, Cmd, bool)]) {
        let largura: Vec<f32> = v.iter().map(|o| l.medida(o.0, 12.0, false).ceil() + 22.0).collect();
        let w = largura.iter().sum::<f32>();
        l.cheio(area(direita - w - 4.0, y, w + 4.0, 27.0), 8.0, t.sobre);
        let mut x = direita - w - 2.0;
        for ((nome, c, eu), w) in v.iter().zip(largura) {
            let r = area(x, y + 2.0, w, 23.0);
            x += w;
            self.botoes.push(c.clone());
            let s = self.alvo(r, Acao::Botao(self.botoes.len() - 1));
            if *eu { l.cheio(r, 6.0, t.destaque); } else if s { l.cheio(r, 6.0, t.sobre); }
            l.texto(nome, r, 12.0, false, Lado::Meio, if *eu { BRANCO } else { t.texto });
        }
    }
    /// O botao dos ajustes do MacBar. Devolve onde comeca, para o que vier antes dele.
    fn capsula(&mut self, l: &Tela, t: &Tema, direita: f32, meio: f32, nome: &str, c: Cmd) -> f32 {
        let w = l.medida(nome, 12.0, false).ceil() + 24.0;
        let r = area(direita - w, meio - 11.5, w, 23.0);
        self.botoes.push(c);
        let s = self.alvo(r, Acao::Botao(self.botoes.len() - 1));
        l.cheio(r, 11.0, if s { t.trilho } else { t.aberto });
        l.texto(nome, r, 12.0, false, Lado::Meio, t.texto);
        r.x
    }

    /// Os mesmos grupos, linhas e icones dos ajustes do MacBar.
    fn ajustes(&mut self, l: &Tela, t: &Tema, a: Area) {
        const LINHA: f32 = 38.0;
        let r = self.aj.ritmo;
        let ritmos = vec![("Pausada", Cmd::Ritmo(0), r == 0), ("Baixa", Cmd::Ritmo(4000), r == 4000), ("Normal", Cmd::Ritmo(1000), r == 1000), ("Alta", Cmd::Ritmo(500), r == 500)];
        let grupos = [
            ("", vec![
                (ENERGIA, "Iniciar com o Windows", Ajuste::Chave(Cmd::Junto, self.junto)),
                (BANDEJAS, "Continuar perto do relógio ao fechar", Ajuste::Chave(Cmd::Fundo, self.aj.fundo)),
                (MINIMIZAR, "Esconder ao minimizar", Ajuste::Chave(Cmd::Esconder, self.aj.esconder)),
                (ALFINETE, "Sempre visível", Ajuste::Chave(Cmd::Topo, self.aj.topo)),
            ]),
            ("Conteúdo", vec![
                (JANELA, "Abrir mostrando", Ajuste::Botao("", format!("{}  ⌄", PAGINAS[self.aj.pagina]), Cmd::MenuPagina)),
                (RELOGIO, "Velocidade dos números", Ajuste::Opcoes(ritmos)),
                (CAMADAS, "Separar processos por tipo", Ajuste::Chave(Cmd::Agrupar, self.aj.agrupar)),
            ]),
            ("Sobre", vec![
                (CADEADO, "Administrador", if self.admin { Ajuste::Nota("Ligado") } else { Ajuste::Botao("Sem ele, o disco vira E/S", "Abrir como admin".into(), Cmd::Admin) }),
                (SOBRE, concat!("Versão ", env!("CARGO_PKG_VERSION")), Ajuste::Nota("")),
            ]),
        ];
        let (x, w) = (a.x + 20.0, (a.w - 40.0).min(880.0));
        let mut y = a.y + 2.0;
        for (titulo, linhas) in grupos {
            if !titulo.is_empty() { l.texto(titulo, area(x + 15.0, y, w - 30.0, 16.0), 12.0, true, Lado::Esq, t.fraco); y += 22.0; }
            let c = area(x, y, w, linhas.len() as f32 * (LINHA + 1.0) + 3.0);
            l.cartao(c, t);
            let (dir, mut ly) = (x + w - 15.0, y + 2.0);
            for (i, (icone, nome, o_que)) in linhas.into_iter().enumerate() {
                if i > 0 { l.linha(x + 47.0, ly - 1.0, w - 62.0, t.sobre); }
                let meio = ly + LINHA / 2.0;
                l.colorido(icone, area(x + 15.0, meio - 10.0, 20.0, 20.0));
                l.texto(nome, area(x + 47.0, ly, 260.0, LINHA), 13.0, false, Lado::Esq, t.texto);
                let nota = |n: &str, fim: f32| l.texto(n, area(x + 310.0, ly, fim - x - 310.0, LINHA), 12.0, false, Lado::Dir, t.fraco);
                match o_que {
                    Ajuste::Chave(cmd, on) => {
                        self.botoes.push(cmd);
                        let k = area(dir - 38.0, meio - 11.0, 38.0, 22.0);
                        self.alvo(k, Acao::Botao(self.botoes.len() - 1));
                        interruptor(l, t, k, on);
                    }
                    Ajuste::Opcoes(v) => self.segmento(l, t, dir, meio - 13.5, &v),
                    Ajuste::Botao(n, nome, cmd) => { let fim = self.capsula(l, t, dir, meio, &nome, cmd); nota(n, fim - 10.0); }
                    Ajuste::Nota(n) => nota(n, dir),
                }
                ly += LINHA + 1.0;
            }
            y += c.h + 16.0;
        }
    }

    fn menu(&mut self, l: &Tela, t: &Tema) {
        let Some(m) = self.menu.take() else { return };
        let w = m.itens.iter().map(|i| l.medida(&i.texto, 13.0, false)).fold(150.0, f32::max) + 66.0;
        let h = m.itens.iter().map(|i| 30.0 + if i.separa { 9.0 } else { 0.0 }).sum::<f32>() + 10.0;
        let (x, y) = (m.x.min(self.larg - w - 10.0).max(6.0), if m.y + h > self.alt - 8.0 { (m.y - h).max(6.0) } else { m.y });
        self.alvos.push((area(0.0, 0.0, self.larg, self.alt), Acao::Fundo));
        let a = area(x, y, w, h);
        l.flutuante(a, 12.0, t);
        let mut y = y + 5.0;
        for (i, k) in m.itens.iter().enumerate() {
            let r = area(x + 5.0, y, w - 10.0, 30.0);
            if k.cmd.is_some() { self.alvos.push((r, Acao::Menu(i))); if m.escolhido == Some(i) { l.cheio(r, 8.0, t.destaque); } }
            let c = if k.cmd.is_none() { t.fraco } else if m.escolhido == Some(i) { BRANCO } else { t.texto };
            if k.marcado { l.simbolo("\u{E73E}", area(r.x + 4.0, r.y, 20.0, 30.0), 11.0, c); }
            l.texto(&k.texto, area(r.x + 28.0, r.y, r.w - 48.0, 30.0), 13.0, k.cmd.is_none(), Lado::Esq, c);
            if let Some(Cmd::Sub(_)) = k.cmd { l.simbolo("\u{E76C}", area(r.x + r.w - 24.0, r.y, 16.0, 30.0), 9.0, c); }
            y += 30.0;
            if k.separa && i + 1 < m.itens.len() { l.linha(x + 14.0, y + 4.0, w - 28.0, t.borda); }
            if k.separa { y += 9.0; }
        }
        self.menu = Some(m);
    }

    fn dialogo(&mut self, l: &Tela, t: &Tema) {
        let Some(d) = self.dialogo.take() else { return };
        let todos = d.caixas.map_or(0, |c| c.1.count_ones());
        let lista = if d.vram.is_empty() { 0.0 } else { d.vram.len() as f32 * 34.0 + 10.0 };
        let (w, extra) = (440.0, if todos > 0 { todos.div_ceil(8) as f32 * 30.0 + 10.0 } else { 0.0 });
        // O texto quebra em ate tres linhas, a mao, para nao depender de outro formato.
        let mut partes: Vec<String> = vec![String::new()];
        for p in d.texto.split(' ') { let u = partes.last_mut().unwrap(); let novo = if u.is_empty() { p.to_string() } else { format!("{u} {p}") }; if l.medida(&novo, 13.0, false) > w - 48.0 { partes.push(p.into()); } else { *u = novo; } }
        let h = 118.0 + partes.len() as f32 * 20.0 + extra + lista;
        self.alvos.clear();
        l.cheio(area(0.0, 0.0, self.larg, self.alt), 0.0, tinta(0x70000000));
        let a = area((self.larg - w) / 2.0, (self.alt - h) / 2.0, w, h);
        l.flutuante(a, 16.0, t);
        l.texto(&d.titulo, area(a.x + 24.0, a.y + 18.0, w - 48.0, 26.0), 16.0, true, Lado::Esq, t.texto);
        for (i, p) in partes.iter().enumerate() { l.texto(p, area(a.x + 24.0, a.y + 48.0 + i as f32 * 20.0, w - 48.0, 20.0), 13.0, false, Lado::Esq, t.fraco); }
        if let Some((m, s)) = d.caixas {
            for (k, i) in (0..usize::BITS as usize).filter(|i| s >> i & 1 == 1).enumerate() {
                let r = area(a.x + 22.0 + (k % 8) as f32 * 50.0, a.y + 56.0 + partes.len() as f32 * 20.0 + (k / 8) as f32 * 30.0, 46.0, 26.0);
                let em = self.alvo(r, Acao::Caixa(i));
                let on = m >> i & 1 == 1;
                l.cheio(r, 7.0, if on { t.destaque } else if em { t.aberto } else { t.sobre });
                l.texto(&i.to_string(), r, 12.0, on, Lado::Meio, if on { BRANCO } else { t.texto });
            }
        }
        for (i, o) in d.vram.iter().enumerate() {
            let r = area(a.x + 16.0, a.y + 58.0 + partes.len() as f32 * 20.0 + i as f32 * 34.0, w - 32.0, 32.0);
            if self.alvo(r, Acao::Ocupante(i)) { l.cheio(r, 8.0, t.sobre); }
            let k = area(r.x + 8.0, r.y + 7.0, 18.0, 18.0);
            l.cheio(k, 5.0, if o.marcado { t.destaque } else { t.sobre });
            if o.marcado { l.simbolo("\u{E73E}", k, 11.0, BRANCO); } else { l.contorno(k, 5.0, t.trilho, 1.0); }
            l.texto(&o.nome, area(r.x + 36.0, r.y, 186.0, 32.0), 13.0, false, Lado::Esq, t.texto);
            l.texto(if o.renasce { "reabre o vídeo" } else { "fecha o programa" }, area(r.x + 226.0, r.y, 106.0, 32.0), 12.0, false, Lado::Esq, if o.renasce { t.fraco } else { t.alerta });
            l.texto(&tamanho(o.bytes), area(r.x + r.w - 78.0, r.y, 70.0, 32.0), 12.5, false, Lado::Dir, t.texto);
        }
        let larg = l.medida(d.sim, 13.0, true) + 36.0;
        let sim = area(a.x + w - 20.0 - larg, a.y + h - 50.0, larg, 32.0);
        let nao = area(sim.x - 102.0, sim.y, 94.0, 32.0);
        let (s1, s2) = (self.alvo(nao, Acao::Nao), self.alvo(sim, Acao::Sim));
        l.cheio(nao, 16.0, if s1 { t.aberto } else { t.sobre });
        l.texto("Cancelar", nao, 13.0, false, Lado::Meio, t.texto);
        let c = if d.perigo { tinta(0xFFE0352B) } else { t.destaque };
        l.cheio(sim, 16.0, Tinta { a: if s2 { 0.85 } else { 1.0 }, ..c });
        l.texto(d.sim, sim, 13.0, true, Lado::Meio, BRANCO);
        if self.teclado && let Some(a) = self.foco.and_then(|f| self.alvos.iter().find(|a| a.1 == f)).map(|a| a.0) { l.contorno(area(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), 18.0, t.texto, 2.0); }
        self.dialogo = Some(d);
    }
}

fn interruptor(l: &Tela, t: &Tema, k: Area, on: bool) {
    l.cheio(k, 11.0, if on { t.destaque } else { t.trilho });
    l.bola(k.x + if on { 27.0 } else { 11.0 }, k.y + 11.0, 9.0, BRANCO);
}
/// A segunda linha do grafico, na mesma cor, mais apagada.
fn clarear(c: u32, n: usize) -> Tinta { let t = tinta(c); if n == 0 { t } else { Tinta { a: 0.5, ..t } } }
