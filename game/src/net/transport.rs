//! TCP para uma sala IPv4 local de até quatro PCs. O PIN de convite evita
//! entradas acidentais na LAN; não há criptografia ou autenticação de internet.
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream},
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{
    ffi::CStr,
    fs::{self, File},
    os::fd::{AsRawFd, FromRawFd},
    ptr,
};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::{connect_ready, lan_ip, start_connect};

const PORT: u16 = 39721;
// Earlier peers silently discard player-specific outfits from the room and snapshots.
const PREFIX: &[u8] = concat!("SPROUTLESS-LAN/", env!("CARGO_PKG_VERSION"), "/party-5/").as_bytes();
const ACCEPTED: &[u8] = b"OK";
const WRONG_PIN: &[u8] = b"PIN";
const WRONG_VERSION: &[u8] = b"VERSAO";
const FULL: &[u8] = b"LOTADA";
const HANDSHAKE_LIMIT: usize = 128;
const CLIENT_LIMIT: usize = 8 * 1024;
const HOST_LIMIT: usize = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_CANDIDATES: usize = 4;
const MAX_FRAMES: usize = 64;
const IO_BYTES: usize = 256 * 1024;
const IO_CALLS: usize = 128;

fn local_ip(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local()
}

#[cfg(unix)]
fn default_interface() -> Option<String> {
    // A rota padrão ajuda a selecionar Wi-Fi/Ethernet quando há pontes virtuais.
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    routes
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 8 || fields[1] != "00000000" || fields[7] != "00000000" {
                return None;
            }
            let flags = u32::from_str_radix(fields[3], 16).ok()?;
            if flags & 1 == 0 {
                return None;
            }
            Some((fields[6].parse::<u32>().ok()?, fields[0]))
        })
        .min_by_key(|&(metric, _)| metric)
        .map(|(_, name)| name.to_owned())
}

#[cfg(unix)]
fn lan_ip() -> Ipv4Addr {
    let mut first = ptr::null_mut();
    // Safety: getifaddrs recebe um ponteiro de saída válido e, em caso de
    // sucesso, aloca a lista inteira até que seja chamada freeifaddrs.
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return Ipv4Addr::LOCALHOST;
    }
    struct Interfaces(*mut libc::ifaddrs);
    impl Drop for Interfaces {
        fn drop(&mut self) {
            // Safety: esta é a lista possuída, originada de getifaddrs.
            unsafe { libc::freeifaddrs(self.0) };
        }
    }
    let interfaces = Interfaces(first);
    let preferred = default_interface();
    let mut current = interfaces.0;
    let mut best = (0, Ipv4Addr::LOCALHOST);
    while !current.is_null() {
        // Safety: current aponta para um nó da lista mantida por interfaces.
        let interface = unsafe { &*current };
        current = interface.ifa_next;
        let active = (libc::IFF_UP | libc::IFF_RUNNING) as libc::c_uint;
        if interface.ifa_flags & active != active || interface.ifa_addr.is_null() {
            continue;
        }
        // Safety: ifa_addr pertence ao nó atual e não é nulo. AF_INET garante
        // o layout sockaddr_in. ifa_name é a string C do nome da interface.
        if unsafe { (*interface.ifa_addr).sa_family } as libc::c_int != libc::AF_INET {
            continue;
        }
        let address = unsafe { &*interface.ifa_addr.cast::<libc::sockaddr_in>() };
        let ip = Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes());
        if !local_ip(ip) || ip.is_loopback() {
            continue;
        }
        let name = if interface.ifa_name.is_null() {
            None
        } else {
            unsafe { CStr::from_ptr(interface.ifa_name) }.to_str().ok()
        };
        let mut score = if ip.is_private() { 2 } else { 1 };
        if name.is_some() && name == preferred.as_deref() {
            score += 2;
        }
        if score > best.0 {
            best = (score, ip);
        }
    }
    best.1
}

fn invite_code() -> Result<String, String> {
    let mut bytes = [0; 8];
    #[cfg(unix)]
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|e| format!("Não foi possível gerar o código de convite: {e}"))?;
    #[cfg(windows)]
    windows::random_bytes(&mut bytes)?;
    Ok(format!("{:06}", u64::from_ne_bytes(bytes) % 1_000_000))
}

fn handshake(payload: &[u8]) -> Vec<u8> {
    [PREFIX, payload].concat()
}

/// Listener ligado somente ao endereço exibido pelo anfitrião até a largada.
pub(crate) struct Room {
    listener: TcpListener,
    address: SocketAddrV4,
    code: String,
    candidates: VecDeque<Candidate>,
}

impl Room {
    pub(super) fn host() -> Result<Self, String> {
        Self::host_at(lan_ip(), PORT)
    }

    pub(super) fn host_at(ip: Ipv4Addr, port: u16) -> Result<Self, String> {
        if !local_ip(ip) {
            return Err("A sala precisa de um endereço IPv4 da rede local.".into());
        }
        let code = invite_code()?;
        let listener = TcpListener::bind(SocketAddrV4::new(ip, port))
            .map_err(|e| format!("Não foi possível abrir a sala em {ip}:{port}: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Não foi possível preparar a sala: {e}"))?;
        let address = match listener.local_addr() {
            Ok(SocketAddr::V4(address)) => address,
            _ => return Err("Não foi possível determinar o endereço da sala.".into()),
        };
        Ok(Self {
            listener,
            address,
            code,
            candidates: VecDeque::new(),
        })
    }

    pub(super) fn address(&self) -> SocketAddrV4 {
        self.address
    }

    pub(super) fn code(&self) -> String {
        self.code.clone()
    }

    /// Aceita até um cliente autenticado. Conexões incompletas, inválidas ou
    /// interrompidas são descartadas independentemente da sala.
    pub(super) fn poll(&mut self, full: bool) -> Result<Option<Peer>, String> {
        let now = Instant::now();
        self.candidates.retain(|candidate| now < candidate.deadline);
        for _ in 0..MAX_CANDIDATES {
            match self.listener.accept() {
                Ok((stream, SocketAddr::V4(address)))
                    if local_ip(*address.ip()) && self.candidates.len() < MAX_CANDIDATES =>
                {
                    if let Ok(peer) = Peer::new(stream, CLIENT_LIMIT, HOST_LIMIT) {
                        self.candidates.push_back(Candidate {
                            peer,
                            deadline: Instant::now() + HANDSHAKE_TIMEOUT,
                            rejecting: false,
                        });
                    }
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted
                            | io::ErrorKind::ConnectionAborted
                            | io::ErrorKind::ConnectionReset
                    ) => {}
                Err(e) => return Err(format!("Não foi possível aceitar um jogador: {e}")),
            }
        }
        for _ in 0..self.candidates.len() {
            let mut candidate = self.candidates.pop_front().unwrap();
            match candidate.poll(&self.code, full) {
                Ok(Handshake::Waiting) => self.candidates.push_back(candidate),
                Ok(Handshake::Accepted) => return Ok(Some(candidate.peer)),
                Ok(Handshake::Rejected) | Err(_) => {}
            }
        }
        Ok(None)
    }
}

struct Candidate {
    peer: Peer,
    deadline: Instant,
    rejecting: bool,
}

enum Handshake {
    Waiting,
    Accepted,
    Rejected,
}

impl Candidate {
    fn poll(&mut self, code: &str, full: bool) -> Result<Handshake, String> {
        if Instant::now() >= self.deadline {
            return Ok(Handshake::Rejected);
        }
        if self.rejecting {
            self.peer.flush()?;
        } else {
            let Some(message) = self.peer.receive(&mut ReadBudget::new(), HANDSHAKE_LIMIT)? else {
                return Ok(Handshake::Waiting);
            };
            let reason = match message.strip_prefix(PREFIX) {
                Some(pin) if pin == code.as_bytes() && full => FULL,
                Some(pin) if pin == code.as_bytes() => {
                    self.peer.send(&handshake(ACCEPTED))?;
                    return Ok(Handshake::Accepted);
                }
                Some(_) => WRONG_PIN,
                None => WRONG_VERSION,
            };
            self.peer.send(reason)?;
            self.rejecting = true;
        }
        Ok(if self.peer.pending() {
            Handshake::Waiting
        } else {
            Handshake::Rejected
        })
    }
}

fn parse_address(address: &str) -> Result<SocketAddrV4, String> {
    let address = address.trim();
    let result = address.parse::<SocketAddrV4>().or_else(|_| {
        address
            .parse::<Ipv4Addr>()
            .map(|ip| SocketAddrV4::new(ip, PORT))
    });
    let address =
        result.map_err(|_| "Digite o endereço IPv4 exibido pelo anfitrião.".to_owned())?;
    if !local_ip(*address.ip()) || address.port() == 0 {
        return Err("Use um endereço IPv4 da rede local e uma porta válida.".into());
    }
    Ok(address)
}

#[cfg(unix)]
fn start_connect(address: SocketAddrV4) -> io::Result<TcpStream> {
    // Safety: socket devolve um descritor novo e exclusivo. A criação do
    // TcpStream transfere sua posse, inclusive para fechá-lo em caso de erro.
    let fd = unsafe {
        libc::socket(
            libc::AF_INET,
            libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
            0,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let stream = unsafe { TcpStream::from_raw_fd(fd) };
    let destination = libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: address.port().to_be(),
        sin_addr: libc::in_addr {
            s_addr: u32::from_ne_bytes(address.ip().octets()),
        },
        sin_zero: [0; 8],
    };
    // Safety: destination é um sockaddr_in válido durante a chamada, e o
    // descritor pertence ao stream TCP não bloqueante criado acima.
    let result = unsafe {
        libc::connect(
            stream.as_raw_fd(),
            (&destination as *const libc::sockaddr_in).cast(),
            std::mem::size_of_val(&destination) as libc::socklen_t,
        )
    };
    if result < 0 {
        let error = io::Error::last_os_error();
        if !matches!(error.raw_os_error(), Some(libc::EINPROGRESS | libc::EINTR)) {
            return Err(error);
        }
    }
    Ok(stream)
}

#[cfg(unix)]
fn connect_ready(stream: &TcpStream) -> io::Result<bool> {
    let mut descriptor = libc::pollfd {
        fd: stream.as_raw_fd(),
        events: libc::POLLOUT,
        revents: 0,
    };
    // Safety: descriptor é uma região válida de um pollfd; timeout zero
    // consulta a conexão sem aguardar a rede.
    let ready = unsafe { libc::poll(&mut descriptor, 1, 0) };
    if ready < 0 {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::Interrupted {
            Ok(false)
        } else {
            Err(error)
        };
    }
    if ready == 0 {
        return Ok(false);
    }
    if let Some(error) = stream.take_error()? {
        return Err(error);
    }
    // POLLOUT indica a conclusão do connect; uma conexão recusada é entregue
    // acima por SO_ERROR.
    Ok(true)
}

/// Tentativa de conexão não bloqueante. Abandoná-la fecha o próprio socket,
/// inclusive antes do fim de connect ou da confirmação do convite.
pub(crate) struct Joining {
    peer: Option<Peer>,
    connecting: bool,
    deadline: Instant,
    code: String,
}

impl Joining {
    pub(super) fn new(address: &str, code: &str) -> Result<Self, String> {
        let address = parse_address(address)?;
        let code = code.trim();
        if code.len() != 6 || !code.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err("Digite os seis dígitos do código de convite.".into());
        }
        let stream = start_connect(address)
            .map_err(|e| format!("Não foi possível conectar ao anfitrião: {e}"))?;
        Ok(Self {
            peer: Some(Peer::new(stream, HOST_LIMIT, CLIENT_LIMIT)?),
            connecting: true,
            deadline: Instant::now() + CONNECT_TIMEOUT,
            code: code.to_owned(),
        })
    }

    /// Retorna o peer apenas depois que o anfitrião confirma a versão e o PIN.
    pub(super) fn poll(&mut self) -> Result<Option<Peer>, String> {
        let result = self.advance();
        if result.is_err() {
            self.peer = None;
        }
        result
    }

    fn advance(&mut self) -> Result<Option<Peer>, String> {
        let Some(peer) = &mut self.peer else {
            return Ok(None);
        };
        if Instant::now() >= self.deadline {
            return Err("O anfitrião não respondeu a tempo.".into());
        }
        if self.connecting {
            if !connect_ready(&peer.stream)
                .map_err(|e| format!("Não foi possível conectar ao anfitrião: {e}"))?
            {
                return Ok(None);
            }
            peer.send(&handshake(self.code.as_bytes()))?;
            self.deadline = Instant::now() + HANDSHAKE_TIMEOUT;
            self.connecting = false;
        }
        peer.flush()?;
        let Some(reply) = peer.receive(&mut ReadBudget::new(), HANDSHAKE_LIMIT)? else {
            return Ok(None);
        };
        if reply.strip_prefix(PREFIX) == Some(ACCEPTED) {
            return Ok(self.peer.take());
        }
        if reply.as_slice() == WRONG_PIN {
            return Err("O código de convite está incorreto.".into());
        }
        if reply.as_slice() == FULL {
            return Err("A sala está cheia.".into());
        }
        Err("A versão do anfitrião é incompatível com este jogo.".into())
    }
}

struct ReadBudget {
    bytes: usize,
    calls: usize,
}

impl ReadBudget {
    fn new() -> Self {
        Self {
            bytes: IO_BYTES,
            calls: IO_CALLS,
        }
    }

    fn read(&mut self, stream: &mut TcpStream, buffer: &mut [u8]) -> Result<usize, String> {
        let limit = buffer.len().min(self.bytes);
        if limit == 0 || self.calls == 0 {
            return Ok(0);
        }
        self.calls -= 1;
        match stream.read(&mut buffer[..limit]) {
            Ok(0) => Err("A conexão com o outro jogador foi encerrada.".into()),
            Ok(size) => {
                self.bytes -= size;
                Ok(size)
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(0)
            }
            Err(e) => Err(format!("Falha ao receber dados do outro jogador: {e}")),
        }
    }
}

/// Conexão TCP autenticada, com frames de tamanho u32 big-endian seguido do
/// corpo. Buffers, mensagens e quantidade de I/O por atualização são limitados.
pub(super) struct Peer {
    stream: TcpStream,
    receive_limit: usize,
    send_limit: usize,
    header: [u8; 4],
    header_read: usize,
    body: Vec<u8>,
    body_read: usize,
    outbound: Vec<u8>,
    outbound_written: usize,
    terminal_error: Option<String>,
}

impl Peer {
    fn new(stream: TcpStream, receive_limit: usize, send_limit: usize) -> Result<Self, String> {
        stream
            .set_nonblocking(true)
            .and_then(|_| stream.set_nodelay(true))
            .map_err(|e| format!("Não foi possível preparar a conexão: {e}"))?;
        Ok(Self {
            stream,
            receive_limit,
            send_limit,
            header: [0; 4],
            header_read: 0,
            body: Vec::new(),
            body_read: 0,
            outbound: Vec::new(),
            outbound_written: 0,
            terminal_error: None,
        })
    }

    /// Há bytes ainda pendentes na fila de escrita deste peer.
    pub(super) fn pending(&self) -> bool {
        self.outbound_written < self.outbound.len()
    }

    /// Enfileira uma mensagem e tenta escrever sem bloquear. O chamador deve
    /// evitar acumular snapshots quando `pending` for verdadeiro.
    pub(super) fn send(&mut self, body: &[u8]) -> Result<(), String> {
        if let Some(error) = &self.terminal_error {
            return Err(error.clone());
        }
        if body.len() > self.send_limit {
            return Err("A mensagem excede o limite de tamanho da conexão.".into());
        }
        let size = body.len() + 4;
        let limit = 2 * (self.send_limit + 4);
        let pending = self.outbound.len() - self.outbound_written;
        if pending + size > limit {
            return Err("O outro jogador não acompanha o envio de dados.".into());
        }
        if self.outbound.len() + size > limit {
            drop(self.outbound.drain(..self.outbound_written));
            self.outbound_written = 0;
        }
        self.outbound
            .extend_from_slice(&(body.len() as u32).to_be_bytes());
        self.outbound.extend_from_slice(body);
        self.flush()
    }

    fn flush(&mut self) -> Result<(), String> {
        let mut budget = IO_BYTES;
        for _ in 0..IO_CALLS {
            if !self.pending() || budget == 0 {
                break;
            }
            let size = (self.outbound.len() - self.outbound_written).min(budget);
            let end = self.outbound_written + size;
            match self
                .stream
                .write(&self.outbound[self.outbound_written..end])
            {
                Ok(0) => return Err("A conexão com o outro jogador foi encerrada.".into()),
                Ok(size) => {
                    self.outbound_written += size;
                    budget -= size;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    break
                }
                Err(e) => return Err(format!("Falha ao enviar dados ao outro jogador: {e}")),
            }
        }
        if !self.pending() {
            self.outbound.clear();
            self.outbound_written = 0;
        }
        Ok(())
    }

    fn receive(
        &mut self,
        budget: &mut ReadBudget,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, String> {
        loop {
            if self.header_read < self.header.len() {
                let size = budget.read(&mut self.stream, &mut self.header[self.header_read..])?;
                if size == 0 {
                    return Ok(None);
                }
                self.header_read += size;
                if self.header_read < self.header.len() {
                    continue;
                }
                let body_size = u32::from_be_bytes(self.header) as usize;
                if body_size > limit {
                    return Err("O outro jogador enviou uma mensagem grande demais.".into());
                }
                self.body.resize(body_size, 0);
            }
            if self.body_read == self.body.len() {
                self.header_read = 0;
                self.body_read = 0;
                return Ok(Some(std::mem::take(&mut self.body)));
            }
            let size = budget.read(&mut self.stream, &mut self.body[self.body_read..])?;
            if size == 0 {
                return Ok(None);
            }
            self.body_read += size;
        }
    }

    /// Esvazia a fila de escrita e entrega até 64 mensagens completas, na
    /// ordem de recebimento. Um erro após mensagens válidas é reportado na
    /// próxima chamada, para não descartar o que chegou antes do fechamento.
    pub(super) fn poll(&mut self) -> Result<Vec<Vec<u8>>, String> {
        if let Some(error) = &self.terminal_error {
            return Err(error.clone());
        }
        let mut frames = Vec::new();
        let mut budget = ReadBudget::new();
        for _ in 0..MAX_FRAMES {
            match self.receive(&mut budget, self.receive_limit) {
                Ok(Some(frame)) => frames.push(frame),
                Ok(None) => break,
                Err(error) => {
                    self.terminal_error = Some(error);
                    break;
                }
            }
        }
        if self.terminal_error.is_none() {
            if let Err(error) = self.flush() {
                self.terminal_error = Some(error);
            }
        }
        match &self.terminal_error {
            Some(error) if frames.is_empty() => Err(error.clone()),
            _ => Ok(frames),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn room() -> Room {
        Room::host_at(Ipv4Addr::LOCALHOST, 0).unwrap()
    }

    fn until<T>(mut poll: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(value) = poll() {
                return value;
            }
            assert!(
                Instant::now() < deadline,
                "A conexão local ficou sem resposta"
            );
            thread::yield_now();
        }
    }

    fn connect(room: &mut Room) -> (Peer, Peer) {
        let mut joining = Joining::new(&room.address().to_string(), &room.code()).unwrap();
        let mut host = None;
        let mut client = None;
        until(|| {
            if host.is_none() {
                host = room.poll(false).unwrap();
            }
            if client.is_none() {
                client = joining.poll().unwrap();
            }
            if host.is_some() && client.is_some() {
                Some((host.take().unwrap(), client.take().unwrap()))
            } else {
                None
            }
        })
    }

    #[test]
    fn addresses_and_pin_require_lan_and_six_digits() {
        let local = parse_address("192.168.1.2").unwrap();
        assert_eq!(local.port(), PORT);
        assert_eq!(*local.ip(), Ipv4Addr::new(192, 168, 1, 2));
        assert!(parse_address("169.254.1.12:40000").is_ok());
        for invalid in ["game.example", "8.8.8.8", "0.0.0.0", "127.0.0.1:0", "::1"] {
            assert!(parse_address(invalid).is_err());
        }
        let room = room();
        assert_eq!(room.code().len(), 6);
        assert!(room.code().bytes().all(|b| b.is_ascii_digit()));
        assert!(Joining::new(&room.address().to_string(), "abc123").is_err());
        assert!(Room::host_at(Ipv4Addr::UNSPECIFIED, 0).is_err());
    }

    #[test]
    fn wrong_pin_and_bad_handshakes_do_not_close_room() {
        let mut room = room();
        let wrong = if room.code() == "000000" {
            "000001"
        } else {
            "000000"
        };
        let mut joining = Joining::new(&room.address().to_string(), wrong).unwrap();
        let error = until(|| {
            assert!(room.poll(false).unwrap().is_none());
            match joining.poll() {
                Err(error) => Some(error),
                Ok(None) => None,
                Ok(Some(_)) => panic!("O PIN errado foi aceito"),
            }
        });
        assert!(error.contains("código"));
        let mut scanner = TcpStream::connect(room.address()).unwrap();
        scanner.write_all(&u32::MAX.to_be_bytes()).unwrap();
        assert!(room.poll(false).unwrap().is_none());
        drop(scanner);
        let (host, _client) = connect(&mut room);
        assert!(room.candidates.is_empty());
        let _second = connect(&mut room);
        let address = room.address();
        drop(room);
        assert!(TcpStream::connect_timeout(&address.into(), Duration::from_millis(100)).is_err());
        drop(host);
    }

    #[test]
    fn incompatible_version_is_rejected_before_accepting_player() {
        let mut room = room();
        let stream = TcpStream::connect(room.address()).unwrap();
        let mut old_client = Peer::new(stream, HOST_LIMIT, CLIENT_LIMIT).unwrap();
        let former = concat!("SPROUTLESS-LAN/", env!("CARGO_PKG_VERSION"), "/party-4/");
        old_client
            .send(format!("{former}{}", room.code()).as_bytes())
            .unwrap();
        let reply = until(|| {
            assert!(room.poll(false).unwrap().is_none());
            old_client.poll().unwrap().pop()
        });
        assert_eq!(reply.as_slice(), WRONG_VERSION);
        connect(&mut room);
    }

    #[test]
    fn incomplete_handshake_expires() {
        let mut room = room();
        let _scanner = TcpStream::connect(room.address()).unwrap();
        until(|| {
            assert!(room.poll(false).unwrap().is_none());
            (!room.candidates.is_empty()).then_some(())
        });
        room.candidates[0].deadline = Instant::now();
        assert!(room.poll(false).unwrap().is_none());
        assert!(room.candidates.is_empty());
        let mut joining = Joining::new(&room.address().to_string(), &room.code()).unwrap();
        joining.deadline = Instant::now();
        assert!(joining.poll().is_err());
        assert!(joining.peer.is_none());
        connect(&mut room);
    }

    #[test]
    fn framed_messages_travel_both_ways_and_preserve_order() {
        let (mut host, mut client) = connect(&mut room());
        let payload = vec![9; 40 * 1024];
        host.send(&payload).unwrap();
        host.send(b"segundo").unwrap();
        client.send(b"entrada").unwrap();
        let mut received = Vec::new();
        let mut client_messages = Vec::new();
        until(|| {
            received.extend(client.poll().unwrap());
            client_messages.extend(host.poll().unwrap());
            (received.len() >= 2 && !client_messages.is_empty()).then_some(())
        });
        assert_eq!(received, [payload, b"segundo".to_vec()]);
        assert_eq!(client_messages, [b"entrada".to_vec()]);
    }

    #[test]
    fn maximum_snapshot_is_transferred_across_multiple_updates() {
        let (mut host, mut client) = connect(&mut room());
        let payload = vec![7; HOST_LIMIT];
        host.send(&payload).unwrap();
        assert!(host.pending());
        assert!(client.poll().unwrap().is_empty());
        let received = until(|| {
            assert!(host.poll().unwrap().is_empty());
            client.poll().unwrap().pop()
        });
        assert_eq!(received, payload);
        assert!(!host.pending());
    }

    #[test]
    fn oversized_messages_are_rejected_before_allocation() {
        let (mut host, mut client) = connect(&mut room());
        assert!(host.send(&vec![0; HOST_LIMIT + 1]).is_err());
        assert!(client.send(&vec![0; CLIENT_LIMIT + 1]).is_err());
        // Ignore a proteção de Peer::send para imitar um cliente malformado.
        client
            .stream
            .write_all(&((CLIENT_LIMIT + 1) as u32).to_be_bytes())
            .unwrap();
        let error = until(|| host.poll().err());
        assert!(error.contains("grande demais"));
        assert!(host.body.is_empty());
    }

    #[test]
    fn close_delivers_the_last_frame_then_reports_disconnect() {
        let (mut host, mut client) = connect(&mut room());
        host.send(b"fim").unwrap();
        drop(host);
        let mut messages = Vec::new();
        let error = until(|| match client.poll() {
            Ok(frames) => {
                messages.extend(frames);
                None
            }
            Err(error) => Some(error),
        });
        assert_eq!(messages, [b"fim".to_vec()]);
        assert!(error.contains("encerrada"));
    }
}
