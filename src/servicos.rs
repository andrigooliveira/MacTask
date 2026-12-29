//! Os servicos do Windows.
use crate::comum::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Services::*;
use windows::core::PCWSTR;

#[derive(Clone, PartialEq)]
pub struct Servico { pub nome: String, pub titulo: String, pub pid: u32, pub estado: u32, pub grupo: String }
impl Servico {
    pub fn como(&self) -> &'static str { match self.estado { 1 => "Parado", 2 => "Iniciando", 3 => "Parando", 4 => "Em execução", 5 => "Retomando", 6 => "Pausando", 7 => "Pausado", _ => "" } }
}

struct Sc(SC_HANDLE);
impl Drop for Sc { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }

pub fn listar(grupos: &mut HashMap<String, String>) -> Vec<Servico> {
    let mut v = vec![];
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE).map(Sc) else { return v };
        let (mut falta, mut n, mut segue) = (0, 0, 0);
        let mut b = vec![0u64; 24 << 10];
        loop {
            let s = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
            let r = EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(s), &mut falta, &mut n, Some(&mut segue), None);
            for e in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) {
                let nome = e.lpServiceName.to_string().unwrap_or_default();
                let grupo = grupos.entry(nome.clone()).or_insert_with(|| grupo(m.0, &nome)).clone();
                v.push(Servico { titulo: e.lpDisplayName.to_string().unwrap_or_default(), pid: e.ServiceStatusProcess.dwProcessId, estado: e.ServiceStatusProcess.dwCurrentState.0, nome, grupo });
            }
            if r.is_ok() || GetLastError() != ERROR_MORE_DATA { return v; }
        }
    }
}

/// Em qual svchost ele mora: "svchost.exe -k netsvcs -p" vira "netsvcs".
unsafe fn grupo(m: SC_HANDLE, nome: &str) -> String {
    unsafe {
        let Ok(s) = OpenServiceW(m, PCWSTR(largo(nome).as_ptr()), SERVICE_QUERY_CONFIG).map(Sc) else { return String::new() };
        let (mut b, mut n) = (vec![0u64; 1024], 0);
        if QueryServiceConfigW(s.0, Some(b.as_mut_ptr() as *mut _), 8192, &mut n).is_err() { return String::new(); }
        let c = (*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW)).lpBinaryPathName.to_string().unwrap_or_default();
        c.split_once(" -k ").map(|(_, r)| r.split(' ').next().unwrap_or("").to_string()).unwrap_or_default()
    }
}

pub fn por_processo() -> HashMap<u32, Vec<String>> {
    let mut m: HashMap<u32, Vec<String>> = HashMap::new();
    // Sem o grupo: aqui so interessa o nome, e a consulta de cada um custa caro.
    unsafe {
        let Ok(sc) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE).map(Sc) else { return m };
        let (mut falta, mut n, mut segue) = (0, 0, 0);
        let mut b = vec![0u64; 24 << 10];
        loop {
            let s = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
            let r = EnumServicesStatusExW(sc.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(s), &mut falta, &mut n, Some(&mut segue), None);
            for e in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) { m.entry(e.ServiceStatusProcess.dwProcessId).or_default().push(e.lpDisplayName.to_string().unwrap_or_default()); }
            if r.is_ok() || GetLastError() != ERROR_MORE_DATA { return m; }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ordem { Iniciar, Parar, Reiniciar }

pub fn mandar(nome: &str, o: Ordem) -> Result<(), String> {
    unsafe {
        let m = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map(Sc).map_err(crate::acoes::explicar)?;
        let direitos = SERVICE_QUERY_STATUS | match o { Ordem::Iniciar => SERVICE_START, Ordem::Parar => SERVICE_STOP, Ordem::Reiniciar => SERVICE_START | SERVICE_STOP };
        let s = OpenServiceW(m.0, PCWSTR(largo(nome).as_ptr()), direitos).map(Sc).map_err(crate::acoes::explicar)?;
        let esperar = |alvo: SERVICE_STATUS_CURRENT_STATE| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(20) {
                let mut e = SERVICE_STATUS::default();
                if QueryServiceStatus(s.0, &mut e).is_ok() && e.dwCurrentState == alvo { return Ok(()); }
                std::thread::sleep(Duration::from_millis(150));
            }
            Err("O serviço demorou demais para responder.".to_string())
        };
        if o != Ordem::Iniciar {
            let mut e = SERVICE_STATUS::default();
            ControlService(s.0, SERVICE_CONTROL_STOP, &mut e).map_err(crate::acoes::explicar)?;
            esperar(SERVICE_STOPPED)?;
        }
        if o != Ordem::Parar { StartServiceW(s.0, None).map_err(crate::acoes::explicar)?; esperar(SERVICE_RUNNING)?; }
        Ok(())
    }
}
