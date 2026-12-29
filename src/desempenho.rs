//! Processador, memoria, discos, rede e placa de video, com o ultimo minuto de cada um.
use crate::comum::*;
use crate::processos::{NtQuerySystemInformation, Totais};
use std::collections::HashMap;
use std::time::Instant;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::core::{PCWSTR, w};

pub const PONTOS: usize = 60;
pub type Serie = Vec<f32>;
fn anotar(s: &mut Serie, v: f32) { s.push(v); if s.len() > PONTOS { s.remove(0); } }

/// Um grafico: a segunda serie (envio, gravacao) aparece mais clara.
#[derive(Clone, Default)]
pub struct Grafico { pub titulo: String, pub topo: String, pub max: f32, pub series: Vec<Serie> }
#[derive(Clone, Default)]
pub struct Recurso { pub id: String, pub nome: String, pub modelo: String, pub resumo: String, pub cor: u32, pub graficos: Vec<Grafico>, pub nucleos: Vec<Serie>, pub dados: Vec<(&'static str, String)>, pub fixos: Vec<(&'static str, String)> }

#[derive(Clone, Copy, Default)]
pub struct Gerais { pub cpu: f32, pub mem: f32, pub disco: f32, pub rede: f32, pub gpu: f32, pub vram: f32 }

struct Disco { n: u32, h: HANDLE, antes: Option<[u64; 7]>, uso: Serie, le: Serie, grava: Serie, modelo: String, letras: String, fixos: Vec<(&'static str, String)> }
impl Drop for Disco { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.h); } } }
struct Placa { luid: LUID, h: u32, nome: String, tipos: Vec<i32>, segmentos: u32, antes: Vec<i64>, series: [Serie; 4], mem: Serie, dedicada: u64, partilhada: u64, versao: String }
struct Rede { antes: (u64, u64), recebe: Serie, envia: Serie }

pub struct Medidor {
    pdh: PDH_HQUERY, ritmo: PDH_HCOUNTER, base: PDH_HCOUNTER, gpu: PDH_HCOUNTER, b_gpu: Vec<u64>,
    nucleos: Vec<(i64, i64)>, cpu: Serie, por_nucleo: Vec<Serie>, cpu_nome: String, cpu_fixos: Vec<(&'static str, String)>,
    mem: Serie, mem_fixos: Vec<(&'static str, String)>, mem_modelo: String,
    discos: Vec<Disco>, redes: HashMap<u64, Rede>, ips: HashMap<u32, (String, String)>, placas: Vec<Placa>, antes: Instant, volta: u64, pub gerais: Gerais,
}

fn ler<T: Copy>(b: &[u8], o: usize) -> T { assert!(o + size_of::<T>() <= b.len()); unsafe { (b.as_ptr().add(o) as *const T).read_unaligned() } }
fn perguntar(h: HANDLE, codigo: u32, entra: &[u8], sai: &mut [u8]) -> Option<usize> {
    let mut n = 0;
    unsafe { DeviceIoControl(h, codigo, (!entra.is_empty()).then_some(entra.as_ptr() as *const _), entra.len() as u32, Some(sai.as_mut_ptr() as *mut _), sai.len() as u32, Some(&mut n), None).ok()?; }
    Some(n as usize)
}
/// Sem pedir leitura nem escrita, qualquer pessoa pode perguntar sobre o disco.
fn aparelho(c: &str) -> Option<HANDLE> { unsafe { CreateFileW(PCWSTR(largo(c).as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok() } }

fn letras() -> HashMap<u32, Vec<String>> {
    let mut m: HashMap<u32, Vec<String>> = HashMap::new();
    let ha = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if ha >> i & 1 == 0 { continue; }
        let l = format!("{}:", (b'A' + i as u8) as char);
        // 2 e 3: removivel e fixo. Os de rede fariam a pergunta demorar.
        if ![2, 3].contains(&unsafe { GetDriveTypeW(PCWSTR(largo(&format!("{l}\\")).as_ptr())) }) { continue; }
        let Some(h) = aparelho(&format!(r"\\.\{l}")) else { continue };
        let mut b = [0u8; 12];
        if perguntar(h, 0x2D1080, &[], &mut b).is_some() { m.entry(ler(&b, 4)).or_default().push(l); }
        unsafe { let _ = CloseHandle(h); }
    }
    m
}

fn abrir_disco(n: u32, letras: &HashMap<u32, Vec<String>>) -> Option<Disco> {
    let h = aparelho(&format!(r"\\.\PhysicalDrive{n}"))?;
    let mut d = Disco { n, h, antes: None, uso: vec![], le: vec![], grava: vec![], modelo: String::new(), letras: letras.get(&n).map_or(String::new(), |l| l.join(" ")), fixos: vec![] };
    let mut b = [0u8; 2048];
    let mut bus = 0u32;
    if perguntar(h, 0x2D1400, &[0; 12], &mut b).is_some() {
        let o: u32 = ler(&b, 16);
        if o > 0 && (o as usize) < b.len() { d.modelo = String::from_utf8_lossy(&b[o as usize..]).split('\0').next().unwrap_or("").trim().to_string(); }
        bus = ler(&b, 28);
    }
    let mut p = [0u8; 12];
    p[0] = 7;
    let gira = perguntar(h, 0x2D1400, &p, &mut b).is_some() && b[8] != 0;
    let tipo = match (bus, gira) { (17, _) => "SSD (NVMe)", (7, _) => "USB", (_, true) => "HDD", _ => "SSD" };
    d.fixos.push(("Tipo", tipo.into()));
    if perguntar(h, 0x700A0, &[], &mut b).is_some() { let t: u64 = ler(&b, 24); if t > 0 { d.fixos.push(("Capacidade", tamanho(t))); } }
    let sistema = std::env::var("SystemDrive").unwrap_or_default();
    d.fixos.push(("Disco do sistema", if !sistema.is_empty() && d.letras.contains(&sistema) { "Sim" } else { "Não" }.into()));
    Some(d)
}

unsafe fn da_placa<T>(h: u32, tipo: KMTQUERYADAPTERINFOTYPE, v: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: h, Type: tipo, pPrivateDriverData: v as *mut _ as *mut _, PrivateDriverDataSize: size_of::<T>() as u32 };
    unsafe { D3DKMTQueryAdapterInfo(&mut q).is_ok() }
}
unsafe fn estatistica(luid: LUID, tipo: D3DKMT_QUERYSTATISTICS_TYPE, n: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    unsafe {
        let mut q: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
        (q.Type, q.AdapterLuid, q.Anonymous.QueryNode.NodeId) = (tipo, luid, n);
        // O Windows escreve a resposta aqui dentro, embora a assinatura diga que so le.
        let p = &raw mut q;
        D3DKMTQueryStatistics(p).is_ok().then(|| (&raw const (*p).QueryResult).read_volatile())
    }
}
fn placas() -> Vec<Placa> {
    let mut v = vec![];
    unsafe {
        let mut a = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: a.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut e).is_err() { return v; }
        for x in &a[..e.NumAdapters as usize] {
            let mut r: Box<D3DKMT_ADAPTERREGISTRYINFO> = Box::new(std::mem::zeroed());
            let nome = if da_placa(x.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut *r) { let t = r.AdapterString; de_largo(&t) } else { String::new() };
            let mut t: D3DKMT_SEGMENTSIZEINFO = std::mem::zeroed();
            da_placa(x.hAdapter, KMTQAITYPE_GETSEGMENTSIZE, &mut t);
            // Placas virtuais e a de emergencia do Windows ficam de fora.
            if nome.is_empty() || nome.contains("Basic Render") || v.iter().any(|p: &Placa| p.luid.LowPart == x.AdapterLuid.LowPart) { continue; }
            let Some(s) = estatistica(x.AdapterLuid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else { continue };
            let (nos, segmentos) = (s.AdapterInformation.NodeCount, s.AdapterInformation.NbSegments);
            let tipos = (0..nos).map(|k| { let mut m: D3DKMT_NODEMETADATA = std::mem::zeroed(); m.NodeOrdinalAndAdapterIndex = k; if da_placa(x.hAdapter, KMTQAITYPE_NODEMETADATA, &mut m) { m.NodeData.EngineType.0 } else { 0 } }).collect();
            let mut d = 0i64;
            let versao = if da_placa(x.hAdapter, KMTQAITYPE_UMD_DRIVER_VERSION, &mut d) { format!("{}.{}.{}.{}", d >> 48 & 0xFFFF, d >> 32 & 0xFFFF, d >> 16 & 0xFFFF, d & 0xFFFF) } else { String::new() };
            v.push(Placa { luid: x.AdapterLuid, h: x.hAdapter, nome, tipos, segmentos, antes: vec![], series: Default::default(), mem: vec![], dedicada: t.DedicatedVideoMemorySize, partilhada: t.SharedSystemMemorySize, versao });
        }
    }
    v
}

fn fatos_cpu() -> Vec<(&'static str, String)> {
    let mut v = vec![];
    unsafe {
        let mut n = 0;
        let _ = GetLogicalProcessorInformation(None, &mut n);
        let mut b = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); n as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>() + 1];
        n = (b.len() * size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()) as u32;
        if GetLogicalProcessorInformation(Some(b.as_mut_ptr()), &mut n).is_ok() {
            let b = &b[..n as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()];
            let conta = |r| b.iter().filter(|x| x.Relationship == r).count();
            let mhz = reg_dword(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0);
            v.push(("Velocidade base", format!("{} GHz", num(mhz as f64 / 1000.0, 2))));
            v.push(("Soquetes", conta(RelationProcessorPackage).to_string()));
            v.push(("Núcleos", conta(RelationProcessorCore).to_string()));
            v.push(("Processadores lógicos", b.iter().filter(|x| x.Relationship == RelationProcessorCore).map(|x| x.ProcessorMask.count_ones()).sum::<u32>().to_string()));
            v.push(("Virtualização", if IsProcessorFeaturePresent(PROCESSOR_FEATURE_ID(21)).as_bool() || IsProcessorFeaturePresent(PROCESSOR_FEATURE_ID(20)).as_bool() { "Habilitada" } else { "Desabilitada" }.into()));
            for (i, r) in ["Cache L1", "Cache L2", "Cache L3"].into_iter().enumerate() {
                let t: u64 = b.iter().filter(|x| x.Relationship == RelationCache && x.Anonymous.Cache.Level == i as u8 + 1).map(|x| x.Anonymous.Cache.Size as u64).sum();
                if t > 0 { v.push((r, tamanho(t))); }
            }
        }
    }
    v
}
/// Os pentes de memoria, como a placa-mae os descreve.
fn fatos_mem() -> (String, Vec<(&'static str, String)>) {
    let mut v = vec![];
    let (mut tipo, mut vel, mut usados, mut total, mut forma) = ("", 0u16, 0, 0, "");
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        let mut b = vec![0u8; n as usize];
        if n > 8 && GetSystemFirmwareTable(RSMB, 0, Some(&mut b)) == n {
            let mut i = 8;
            while i + 4 <= b.len() {
                let (t, l) = (b[i], b[i + 1] as usize);
                if l < 4 || i + l > b.len() { break; }
                if t == 17 && l >= 0x17 {
                    total += 1;
                    if ler::<u16>(&b, i + 0x0C) != 0 {
                        usados += 1;
                        vel = if l >= 0x22 { ler(&b, i + 0x20) } else { ler(&b, i + 0x15) };
                        tipo = match b[i + 0x12] { 0x18 => "DDR3", 0x1A => "DDR4", 0x1E => "LPDDR4", 0x22 => "DDR5", 0x23 => "LPDDR5", _ => "" };
                        forma = match b[i + 0x0E] { 9 => "DIMM", 0x0D => "SODIMM", _ => "" };
                    }
                }
                i += l;
                while i + 1 < b.len() && (b[i] != 0 || b[i + 1] != 0) { i += 1; }
                i += 2;
            }
        }
        if vel > 0 { v.push(("Velocidade", format!("{} MT/s", num(vel as f64, 0)))); }
        if total > 0 { v.push(("Slots usados", format!("{usados} de {total}"))); }
        if !forma.is_empty() { v.push(("Formato", forma.into())); }
        let (mut kb, mut m) = (0, MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() });
        if GetPhysicallyInstalledSystemMemory(&mut kb).is_ok() && GlobalMemoryStatusEx(&mut m).is_ok() {
            v.push(("Reservada p/ hardware", format!("{} MB", num((kb * 1024).saturating_sub(m.ullTotalPhys) as f64 / 1048576.0, 0))));
            return (format!("{} {}", tamanho(kb * 1024).replace(",0", ""), tipo).trim().to_string(), v);
        }
    }
    (tipo.into(), v)
}

impl Medidor {
    pub fn novo() -> Medidor {
        let nome = reg_texto(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
        let (mem_modelo, mem_fixos) = fatos_mem();
        let mut m = Medidor { pdh: Default::default(), ritmo: Default::default(), base: Default::default(), gpu: Default::default(), b_gpu: vec![], nucleos: vec![], cpu: vec![], por_nucleo: vec![],
            cpu_nome: nome.replace("(R)", "").replace("(TM)", ""), cpu_fixos: fatos_cpu(), mem: vec![], mem_fixos, mem_modelo, discos: vec![], redes: HashMap::new(), ips: HashMap::new(), placas: placas(), antes: Instant::now(), volta: 0, gerais: Gerais::default() };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut m.pdh) == 0 {
                PdhAddEnglishCounterW(m.pdh, w!(r"\Processor Information(_Total)\% Processor Performance"), 0, &mut m.ritmo);
                PdhAddEnglishCounterW(m.pdh, w!(r"\Processor Information(_Total)\Processor Frequency"), 0, &mut m.base);
            }
        }
        m
    }
    /// Abrir os contadores de video leva uns 200 ms: fica para depois da primeira lista na tela.
    pub fn abrir_gpu(&mut self) { unsafe { PdhAddEnglishCounterW(self.pdh, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut self.gpu); } }

    /// Uso da placa de video por processo: o motor mais ocupado de cada um.
    pub fn gpu_por_processo(&mut self) -> HashMap<u32, f32> {
        let mut m = HashMap::new();
        unsafe {
            PdhCollectQueryData(self.pdh);
            if self.gpu.is_invalid() { return m; }
            let (mut t, mut n) = ((self.b_gpu.len() * 8) as u32, 0);
            for _ in 0..3 {
                let p = (t > 0).then_some(self.b_gpu.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W);
                let r = PdhGetFormattedCounterArrayW(self.gpu, PDH_FMT_DOUBLE, &mut t, &mut n, p);
                if r == 0 && p.is_some() {
                    let mut motores: HashMap<(u32, String), f32> = HashMap::new();
                    for i in std::slice::from_raw_parts(self.b_gpu.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize) {
                        let v = i.FmtValue.Anonymous.doubleValue as f32;
                        if i.FmtValue.CStatus != 0 || v <= 0.0 { continue; }
                        let nome = i.szName.to_string().unwrap_or_default();
                        let Some((pid, motor)) = nome.strip_prefix("pid_").and_then(|r| r.split_once('_')) else { continue };
                        if let Ok(pid) = pid.parse() { *motores.entry((pid, motor.into())).or_default() += v; }
                    }
                    for ((pid, _), v) in motores { let e = m.entry(pid).or_insert(0.0f32); *e = e.max(v); }
                    break;
                }
                if r != PDH_MORE_DATA { break; }
                t += 4096;
                self.b_gpu = vec![0; t as usize / 8 + 1];
                t = (self.b_gpu.len() * 8) as u32;
            }
        }
        m
    }

    pub fn medir(&mut self, tot: &Totais) -> Vec<Recurso> {
        let passou = self.antes.elapsed().as_secs_f64().max(0.001);
        self.antes = Instant::now();
        let mut v = vec![self.cpu(tot), self.memoria(tot)];
        self.disco(&mut v);
        self.rede(&mut v, passou);
        self.video(&mut v, passou);
        self.volta += 1;
        v
    }

    fn cpu(&mut self, tot: &Totais) -> Recurso {
        let mut b = vec![0u8; 48 * 256];
        let mut n = 0;
        if unsafe { NtQuerySystemInformation(8, b.as_mut_ptr(), b.len() as u32, &mut n) } == 0 {
            // O tempo do nucleo ja inclui o tempo parado.
            let agora: Vec<(i64, i64)> = b[..n as usize].chunks_exact(48).map(|c| (ler::<i64>(c, 0), ler::<i64>(c, 8) + ler::<i64>(c, 16))).collect();
            if self.nucleos.len() == agora.len() {
                self.por_nucleo.resize(agora.len(), vec![]);
                let (mut parado, mut todo) = (0, 0);
                for (i, (a, b)) in agora.iter().zip(&self.nucleos).enumerate() {
                    let (p, t) = (a.0 - b.0, a.1 - b.1);
                    (parado, todo) = (parado + p, todo + t);
                    anotar(&mut self.por_nucleo[i], if t > 0 { (100.0 - p as f32 * 100.0 / t as f32).clamp(0.0, 100.0) } else { 0.0 });
                }
                self.gerais.cpu = if todo > 0 { (100.0 - parado as f32 * 100.0 / todo as f32).clamp(0.0, 100.0) } else { 0.0 };
                anotar(&mut self.cpu, self.gerais.cpu);
            }
            self.nucleos = agora;
        }
        let ler_pdh = |c| unsafe { let mut v = PDH_FMT_COUNTERVALUE::default(); (PdhGetFormattedCounterValue(c, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), None, &mut v) == 0 && v.CStatus == 0).then(|| v.Anonymous.doubleValue) };
        let ghz = ler_pdh(self.ritmo).zip(ler_pdh(self.base)).map(|(r, b)| r * b / 1e5).filter(|v| *v > 0.0);
        let vel = ghz.map_or("—".into(), |g| format!("{} GHz", num(g, 2)));
        Recurso { id: "cpu".into(), nome: "Processador".into(), modelo: self.cpu_nome.clone(), resumo: format!("{}%  {}", num(self.gerais.cpu as f64, 0), ghz.map_or(String::new(), |_| vel.clone())), cor: 0xFF0A84FF,
            graficos: vec![Grafico { titulo: "Utilização".into(), topo: "100%".into(), max: 100.0, series: vec![self.cpu.clone()] }], nucleos: self.por_nucleo.clone(),
            dados: vec![("Utilização", format!("{}%", num(self.gerais.cpu as f64, 0))), ("Velocidade", vel), ("Processos", tot.processos.to_string()), ("Threads", num(tot.threads as f64, 0)), ("Identificadores", num(tot.handles as f64, 0)), ("Tempo ligado", duracao(unsafe { GetTickCount64() } / 1000))], fixos: self.cpu_fixos.clone() }
    }

    fn memoria(&mut self, tot: &Totais) -> Recurso {
        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        unsafe { let _ = GetPerformanceInfo(&mut p, p.cb); }
        let b = |v: usize| (v * p.PageSize) as u64;
        let (total, livre) = (b(p.PhysicalTotal), b(p.PhysicalAvailable));
        let uso = total.saturating_sub(livre);
        self.gerais.mem = if total > 0 { uso as f32 * 100.0 / total as f32 } else { 0.0 };
        anotar(&mut self.mem, uso as f32 / 1073741824.0);
        let gb = |v: u64| num(v as f64 / 1073741824.0, 1);
        Recurso { id: "mem".into(), nome: "Memória".into(), modelo: self.mem_modelo.clone(), resumo: format!("{}/{} GB  ({}%)", gb(uso), gb(total), num(self.gerais.mem as f64, 0)), cor: 0xFFBF5AF2,
            graficos: vec![Grafico { titulo: "Uso de memória".into(), topo: format!("{} GB", gb(total)), max: (total as f32 / 1073741824.0).max(0.1), series: vec![self.mem.clone()] }], nucleos: vec![],
            dados: vec![("Em uso", format!("{} GB", gb(uso))), ("Comprimida", tamanho(tot.comprimida)), ("Disponível", format!("{} GB", gb(livre))), ("Confirmada", format!("{}/{} GB", gb(b(p.CommitTotal)), gb(b(p.CommitLimit)))), ("Em cache", format!("{} GB", gb(b(p.SystemCache)))), ("Pool paginável", tamanho(b(p.KernelPaged))), ("Pool não paginável", tamanho(b(p.KernelNonpaged)))], fixos: self.mem_fixos.clone() }
    }

    fn disco(&mut self, v: &mut Vec<Recurso>) {
        // De tempos em tempos confere se um disco entrou ou saiu.
        if self.volta % 15 == 0 {
            let l = letras();
            for n in 0..32 {
                match self.discos.iter().position(|d| d.n == n) {
                    Some(i) => { let novas = l.get(&n).map_or(String::new(), |l| l.join(" ")); self.discos[i].letras = novas; }
                    None => if let Some(d) = abrir_disco(n, &l) { self.discos.push(d); }
                }
            }
            self.discos.sort_by_key(|d| d.n);
        }
        self.gerais.disco = 0.0;
        self.discos.retain_mut(|d| {
            let mut b = [0u8; 88];
            if perguntar(d.h, 0x70020, &[], &mut b).is_none() { return false; }
            let a: [u64; 7] = [ler(&b, 0), ler(&b, 8), ler(&b, 16), ler(&b, 24), ler(&b, 32), ler::<u32>(&b, 40) as u64 + ler::<u32>(&b, 44) as u64, ler(&b, 56)];
            let (mut ocupado, mut le, mut grava, mut resposta) = (0.0, 0.0, 0.0, 0.0);
            if let Some(x) = d.antes {
                let dif = |i: usize| a[i].saturating_sub(x[i]) as f64;
                let t = dif(6).max(1.0);
                ocupado = (100.0 - dif(4) * 100.0 / t).clamp(0.0, 100.0) as f32;
                (le, grava) = (dif(0) / (t / 1e7), dif(1) / (t / 1e7));
                if dif(5) > 0.0 { resposta = (dif(2) + dif(3)) / dif(5) / 1e4; }
                anotar(&mut d.uso, ocupado); anotar(&mut d.le, le as f32 / 1048576.0); anotar(&mut d.grava, grava as f32 / 1048576.0);
            }
            d.antes = Some(a);
            self.gerais.disco = self.gerais.disco.max(ocupado);
            let topo = escala(d.le.iter().chain(&d.grava));
            v.push(Recurso { id: format!("disco{}", d.n), nome: if d.letras.is_empty() { format!("Disco {}", d.n) } else { format!("Disco {} ({})", d.n, d.letras) }, modelo: d.modelo.clone(), resumo: format!("{}%", num(ocupado as f64, 0)), cor: 0xFF30D158,
                graficos: vec![Grafico { titulo: "Tempo ativo".into(), topo: "100%".into(), max: 100.0, series: vec![d.uso.clone()] }, Grafico { titulo: "Leitura e gravação".into(), topo: format!("{} MB/s", num(topo as f64, if topo < 1.0 { 1 } else { 0 })), max: topo, series: vec![d.le.clone(), d.grava.clone()] }], nucleos: vec![],
                dados: vec![("Tempo ativo", format!("{}%", num(ocupado as f64, 0))), ("Resposta média", format!("{} ms", num(resposta, 1))), ("Leitura", por_segundo(le)), ("Gravação", por_segundo(grava))], fixos: d.fixos.clone() });
            true
        });
    }

    fn rede(&mut self, v: &mut Vec<Recurso>, passou: f64) {
        if self.volta % 15 == 0 { self.ips = enderecos(); }
        self.gerais.rede = 0.0;
        unsafe {
            let mut t = std::ptr::null_mut();
            if GetIfTable2(&mut t).is_err() { return; }
            let l = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            let mut vivas = vec![];
            for i in l {
                if i.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || i.OperStatus != IfOperStatusUp || i.Type == 24 { continue; }
                let id = i.InterfaceLuid.Value;
                vivas.push(id);
                let agora = (i.InOctets, i.OutOctets);
                let r = self.redes.entry(id).or_insert(Rede { antes: agora, recebe: vec![], envia: vec![] });
                let (rec, env) = (agora.0.saturating_sub(r.antes.0) as f64 / passou, agora.1.saturating_sub(r.antes.1) as f64 / passou);
                r.antes = agora;
                anotar(&mut r.recebe, (rec * 8.0 / 1e6) as f32); anotar(&mut r.envia, (env * 8.0 / 1e6) as f32);
                let vel = i.ReceiveLinkSpeed as f64;
                if vel > 0.0 { self.gerais.rede = self.gerais.rede.max(((rec.max(env) * 800.0 / vel) as f32).min(100.0)); }
                let topo = escala(r.recebe.iter().chain(&r.envia));
                let ip = self.ips.get(&i.InterfaceIndex).cloned().unwrap_or_default();
                let mut fixos = vec![("Conexão", if i.PhysicalMediumType == NdisPhysicalMediumNative802_11 { "Wi-Fi" } else if i.Type == 6 { "Ethernet" } else { "Outra" }.to_string()), ("Velocidade do link", rede(vel / 8.0))];
                if !ip.0.is_empty() { fixos.push(("IPv4", ip.0)); }
                if !ip.1.is_empty() { fixos.push(("IPv6", ip.1)); }
                v.push(Recurso { id: format!("rede{id}"), nome: de_largo(&i.Alias), modelo: de_largo(&i.Description), resumo: format!("↓ {}  ↑ {}", curta(rec), curta(env)), cor: 0xFFFF9F0A,
                    graficos: vec![Grafico { titulo: "Taxa de transferência".into(), topo: format!("{} Mbps", num(topo as f64, if topo < 1.0 { 1 } else { 0 })), max: topo, series: vec![r.recebe.clone(), r.envia.clone()] }], nucleos: vec![], dados: vec![("Recebendo", rede(rec)), ("Enviando", rede(env))], fixos });
            }
            FreeMibTable(t as *const _);
            self.redes.retain(|k, _| vivas.contains(k));
        }
    }

    fn video(&mut self, v: &mut Vec<Recurso>, passou: f64) {
        (self.gerais.gpu, self.gerais.vram) = (0.0, 0.0);
        for (n, p) in self.placas.iter_mut().enumerate() {
            unsafe {
                let agora: Vec<i64> = (0..p.tipos.len() as u32).map(|k| estatistica(p.luid, D3DKMT_QUERYSTATISTICS_NODE, k).map_or(0, |r| r.NodeInformation.GlobalInformation.RunningTime)).collect();
                let (mut maior, mut quatro) = (0.0f32, [0.0f32; 4]);
                if p.antes.len() == agora.len() {
                    for (i, (a, b)) in agora.iter().zip(&p.antes).enumerate() {
                        let u = ((a - b).max(0) as f64 / 1e7 / passou * 100.0).min(100.0) as f32;
                        maior = maior.max(u);
                        // 3D, copia, decodificacao e codificacao de video.
                        if let Some(q) = [1, 6, 2, 3].iter().position(|t| *t == p.tipos[i]) { quatro[q] = quatro[q].max(u); }
                    }
                    for (s, u) in p.series.iter_mut().zip(quatro) { anotar(s, u); }
                }
                p.antes = agora;
                self.gerais.gpu = self.gerais.gpu.max(maior);
                let (mut dedicada, mut partilhada) = (0u64, 0u64);
                for s in 0..p.segmentos { if let Some(r) = estatistica(p.luid, D3DKMT_QUERYSTATISTICS_SEGMENT, s) { let g = r.SegmentInformation; if g.Aperture == 0 { dedicada += g.BytesResident; } else { partilhada += g.BytesResident; } } }
                // Placa integrada usa a memoria do computador.
                let (uso, total, qual) = if p.dedicada > 512 << 20 { (dedicada, p.dedicada, "Memória dedicada") } else { (partilhada + dedicada, p.partilhada.max(1), "Memória compartilhada") };
                self.gerais.vram = self.gerais.vram.max((uso as f64 / total as f64 * 100.0).min(100.0) as f32);
                anotar(&mut p.mem, uso as f32 / 1073741824.0);
                let mut e: D3DKMT_ADAPTER_PERFDATA = std::mem::zeroed();
                let graus = if da_placa(p.h, KMTQAITYPE_ADAPTERPERFDATA, &mut e) { e.Temperature } else { 0 };
                let gb = |b: u64| num(b as f64 / 1073741824.0, 1);
                let mut graficos: Vec<Grafico> = ["3D", "Cópia", "Decodificação de vídeo", "Codificação de vídeo"].iter().zip(&p.series).map(|(t, s)| Grafico { titulo: t.to_string(), topo: "100%".into(), max: 100.0, series: vec![s.clone()] }).collect();
                graficos.push(Grafico { titulo: qual.into(), topo: format!("{} GB", gb(total)), max: total as f32 / 1073741824.0, series: vec![p.mem.clone()] });
                let mut dados = vec![("Utilização", format!("{}%", num(maior as f64, 0)))];
                if graus > 0 { dados.push(("Temperatura", format!("{} °C", num(graus as f64 / 10.0, 0)))); }
                if p.dedicada > 512 << 20 { dados.push(("Memória dedicada", format!("{}/{} GB", gb(dedicada), gb(p.dedicada)))); }
                dados.push(("Compartilhada", format!("{}/{} GB", gb(partilhada), gb(p.partilhada))));
                let fixos = if p.versao.is_empty() { vec![] } else { vec![("Versão do driver", p.versao.clone())] };
                v.push(Recurso { id: format!("gpu{n}"), nome: if n == 0 { "Placa de vídeo".into() } else { format!("Placa de vídeo {}", n + 1) }, modelo: p.nome.clone(), resumo: format!("{}%{}", num(maior as f64, 0), if graus > 0 { format!("  {} °C", num(graus as f64 / 10.0, 0)) } else { String::new() }), cor: 0xFFFF375F, graficos, nucleos: vec![], dados, fixos });
            }
        }
    }
}

/// Memoria de video de cada processo. Conta a parte: escondido, ninguem a le.
pub struct Vram { q: PDH_HQUERY, c: PDH_HCOUNTER, b: Vec<u64> }
impl Drop for Vram { fn drop(&mut self) { unsafe { PdhCloseQuery(self.q); } } }
impl Vram {
    pub fn nova() -> Option<Vram> {
        let mut v = Vram { q: Default::default(), c: Default::default(), b: vec![] };
        unsafe { (PdhOpenQueryW(None, 0, &mut v.q) == 0 && PdhAddEnglishCounterW(v.q, w!(r"\GPU Process Memory(*)\Dedicated Usage"), 0, &mut v.c) == 0).then_some(v) }
    }
    pub fn ler(&mut self) -> HashMap<u32, u64> {
        let mut m = HashMap::new();
        unsafe {
            if PdhCollectQueryData(self.q) != 0 { return m; }
            let (mut t, mut n) = ((self.b.len() * 8) as u32, 0);
            for _ in 0..3 {
                let p = (t > 0).then_some(self.b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W);
                let r = PdhGetFormattedCounterArrayW(self.c, PDH_FMT_LARGE, &mut t, &mut n, p);
                if r == 0 && p.is_some() {
                    for i in std::slice::from_raw_parts(self.b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize) {
                        let nome = i.szName.to_string().unwrap_or_default();
                        if let Some(pid) = nome.strip_prefix("pid_").and_then(|r| r.split('_').next()).and_then(|p| p.parse::<u32>().ok()).filter(|_| i.FmtValue.CStatus == 0) { *m.entry(pid).or_insert(0) += i.FmtValue.Anonymous.largeValue.max(0) as u64; }
                    }
                    break;
                }
                if r != PDH_MORE_DATA { break; }
                self.b = vec![0; (t as usize + 4096) / 8 + 1];
                t = (self.b.len() * 8) as u32;
            }
        }
        m
    }
}
pub fn vram_por_processo() -> HashMap<u32, u64> { Vram::nova().map(|mut v| v.ler()).unwrap_or_default() }

fn curta(v: f64) -> String { let b = v * 8.0; if b >= 1e6 { format!("{} Mbps", num(b / 1e6, 0)) } else { format!("{} Kbps", num(b / 1e3, 0)) } }
/// O topo do grafico anda em degraus redondos, para a escala nao tremer.
fn escala<'a>(v: impl Iterator<Item = &'a f32>) -> f32 {
    let m = v.fold(0.0f32, |a, b| a.max(*b));
    let mut t = 0.1f32;
    for i in 0.. { if t >= m || i > 40 { break; } t *= if i % 3 == 1 { 2.5 } else { 2.0 }; }
    t
}
fn enderecos() -> HashMap<u32, (String, String)> {
    let mut m = HashMap::new();
    unsafe {
        let mut n = 32u32 << 10;
        let mut b = vec![0u64; n as usize / 8];
        let mut r = GetAdaptersAddresses(0, GAA_FLAG_SKIP_DNS_SERVER, None, Some(b.as_mut_ptr() as *mut _), &mut n);
        if r == ERROR_BUFFER_OVERFLOW.0 { b = vec![0; n as usize / 8 + 1]; r = GetAdaptersAddresses(0, GAA_FLAG_SKIP_DNS_SERVER, None, Some(b.as_mut_ptr() as *mut _), &mut n); }
        if r != 0 { return m; }
        let mut p = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p;
            let (mut v4, mut v6) = (String::new(), String::new());
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let s = (*u).Address.lpSockaddr;
                if (*s).sa_family == AF_INET && v4.is_empty() { v4 = std::net::Ipv4Addr::from(u32::from_be((*(s as *const SOCKADDR_IN)).sin_addr.S_un.S_addr)).to_string(); }
                if (*s).sa_family == AF_INET6 && v6.is_empty() { v6 = std::net::Ipv6Addr::from((*(s as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string(); }
                u = (*u).Next;
            }
            m.insert(a.Anonymous1.Anonymous.IfIndex, (v4, v6));
            p = a.Next;
        }
    }
    m
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn escala_cobre_o_maior() { for m in [0.0f32, 0.05, 0.3, 7.0, 99.0, 101.0, 940.0, 9400.0] { let t = escala([m].iter()); assert!(t >= m && (m < 0.2 || t <= m * 2.6), "{m} {t}"); } }
}
